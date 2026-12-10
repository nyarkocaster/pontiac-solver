"""Trains the heads-up turn value network on a packed set (neural/dataset.py) and reports its error.

    python3 -m neural.train SET --out RUN [--size small|medium|large] [--baseline none|equity] [--zero-sum]
                                [--epochs 100] [--batch 256] [--lr 1e-3] [--limit N] [--seed 0] [--resume] [--threads N]

A run can be stopped and carried on: its state is saved to RUN/checkpoint.pt after every pass, and
`--resume` (with the same settings) carries on from the last finished pass. An empty file RUN/STOP
stops it cleanly at the end of the pass in hand.

Every example is shown under a random renaming of the suits each time it is used.
The loss is the squared error on each hand's value with large errors damped (Huber), over every hand
that has a label; hands in the range do not count for more.

Writes into RUN: log.jsonl (one line an epoch), report.json (the stage-1 measures of spec 2 on each
held-out group), model.pt, and weights.json + weights.bin (plain arrays for the solver).
"""
import argparse, json, time
from pathlib import Path
import numpy as np
import torch

try:
    from . import cards as C
    from .dataset import TurnSet
    from .model import TurnNet, facing, range_values
    from .export_weights import export
except ImportError:
    import cards as C
    from dataset import TurnSet
    from model import TurnNet, facing, range_values
    from export_weights import export


class Batches:
    """Hands out examples as tensors. A small set is held in memory; a large one is read from disk."""

    def __init__(self, data, device, in_memory_limit=60000):
        self.d, self.dev = data, device
        self.mem = len(data) <= in_memory_limit
        if self.mem:
            self.w = torch.tensor(np.asarray(data.weights, dtype=np.float32)); self.v = torch.tensor(np.asarray(data.values))
            self.e = torch.tensor(np.asarray(data.equity, dtype=np.float32))
        self.board = torch.tensor(data.board); self.pot = torch.tensor(data.pot); self.behind = torch.tensor(data.behind)
        self.src = torch.tensor(C.HAND_SOURCE, device=device); self.cmap = torch.tensor(C.CARD_MAP, device=device)

    def get(self, idx, swap_suits=False, generator=None):
        idx = np.sort(np.asarray(idx)); t = torch.tensor(idx)
        if self.mem:
            w, v, e = self.w[t], self.v[t], self.e[t]
        else:
            w = torch.tensor(np.asarray(self.d.weights[idx], dtype=np.float32)); v = torch.tensor(np.asarray(self.d.values[idx]))
            e = torch.tensor(np.asarray(self.d.equity[idx], dtype=np.float32))
        dev = self.dev
        w, v, e = w.to(dev), v.to(dev), e.to(dev)
        board, pot, behind = self.board[t].to(dev), self.pot[t].to(dev), self.behind[t].to(dev)
        if swap_suits:
            k = torch.randint(0, 24, (len(idx),), device=dev, generator=generator)
            g = self.src[k][:, None, :].expand(-1, 2, -1)
            w, v, e = w.gather(2, g), v.gather(2, g), e.gather(2, g)
            board = self.cmap[k[:, None], board]
        return board, pot, behind, w, v, e


def huber(err, delta):
    a = err.abs()
    return torch.where(a <= delta, 0.5 * err * err, delta * (a - 0.5 * delta))


@torch.no_grad()
def measure(model, batches, idx, batch=256):
    """Per-example errors, all in percent of the pot. Returns a dict of arrays, one entry an example."""
    model.eval()
    out = {k: [] for k in ("hand", "hand_equity_only", "range", "sum_gap", "off_range", "plain")}
    for i in range(0, len(idx), batch):
        board, pot, behind, w, v, e = batches.get(idx[i:i + batch])
        pred = model(board, pot, behind, w, e)
        has = torch.isfinite(v)
        f, mass = facing(w)
        k = w * f * has                                                    # a hand's share of its range, where it has a label
        ksum = k.sum(2).clamp_min(1e-30)
        err = torch.where(has, (pred - torch.nan_to_num(v)).abs(), torch.zeros_like(pred))
        out["hand"].append(((k * err).sum(2) / ksum).mean(1))
        erre = torch.where(has, (torch.nan_to_num(e, nan=0.5) - torch.nan_to_num(v)).abs(), torch.zeros_like(pred))
        out["hand_equity_only"].append(((k * erre).sum(2) / ksum).mean(1))
        labelled = torch.where(has, pred, torch.full_like(pred, float("nan")))
        out["range"].append((range_values(w, labelled, f, mass) - range_values(w, v, f, mass)).abs().amax(1))
        out["sum_gap"].append((range_values(w, pred, f, mass).sum(1) - 1).abs())
        off = has & (w <= 0)                                               # labelled hands outside the range as given
        n_off = off.sum((1, 2))
        out["off_range"].append(torch.where(n_off > 0, (err * off).sum((1, 2)) / n_off.clamp_min(1), torch.full_like(n_off, float("nan"), dtype=torch.float32)))
        out["plain"].append(err.sum((1, 2)) / has.sum((1, 2)).clamp_min(1))
    return {k: (torch.cat(v).cpu().numpy() * 100) for k, v in out.items()}


def summarise(m, rows, by):
    groups = {}
    for i, r in enumerate(rows):
        groups.setdefault(str(by(r)), []).append(i)
    out = {}
    for g, ii in sorted(groups.items()):
        out[g] = {"examples": len(ii), **{k: round(float(np.nanmean(v[ii])), 4) if np.isfinite(v[ii]).any() else None for k, v in m.items()},
                  "hand_worst_example": round(float(np.nanmax(m["hand"][ii])), 3)}
    return out


def report(model, data, batches):
    rep = {}
    for split in ("train", "held_solve", "held_flop", "held_depth"):
        idx = data.indices(split)
        if len(idx) == 0:
            continue
        idx = idx[:5000] if split == "train" else idx
        m = measure(model, batches, idx); rows = [data.rows[i] for i in idx]
        rep[split] = {"all": summarise(m, rows, lambda r: "all")["all"],
                      "by_kind": summarise(m, rows, lambda r: r["kind"] + ("" if r["step"] is None else f" {r['step']}")),
                      "by_depth": summarise(m, rows, lambda r: r["depth"]),
                      "by_stack_to_pot": summarise(m, rows, lambda r: (lambda s: "under 1" if s < 1 else "1 to 3" if s < 3 else "3 to 10" if s < 10 else "10 and over")(r["behind_bb"] / r["pot_bb"])),
                      "by_flop": summarise(m, rows, lambda r: r["texture"])}
    return rep


def train(set_folder, out, size="small", baseline="none", zero_sum=False, epochs=100, batch=256, lr=1e-3, limit=None, seed=0,
          delta=0.1, device=None, weight_decay=0.0, quiet=False, resume=False):
    torch.manual_seed(seed); np.random.seed(seed)
    device = device or ("cuda" if torch.cuda.is_available() else "cpu")
    out = Path(out); out.mkdir(parents=True, exist_ok=True)
    data = TurnSet(set_folder); batches = Batches(data, device)
    model = TurnNet(size, baseline, zero_sum).to(device)
    tr = data.train_indices(limit, seed)
    watch = np.concatenate([data.indices(s) for s in ("held_solve", "held_flop")])
    steps_per_epoch = max(1, len(tr) // batch)
    opt = torch.optim.AdamW(model.parameters(), lr=lr, weight_decay=weight_decay)
    sched = torch.optim.lr_scheduler.OneCycleLR(opt, max_lr=lr, total_steps=epochs * steps_per_epoch, pct_start=0.05)
    gen = torch.Generator(device=device); gen.manual_seed(seed)
    rng = np.random.default_rng(seed)
    config = {"set": str(set_folder), "size": size, "baseline": baseline, "zero_sum": zero_sum, "epochs": epochs, "batch": batch, "lr": lr,
              "limit": limit, "seed": seed, "huber_delta": delta, "device": device, "train_examples": int(len(tr)),
              "train_solves": len({data.rows[i]["solve"] for i in tr}), "numbers_in_network": model.count()}
    first, spent = 1, 0.0
    ck = out / "checkpoint.pt"
    if resume and ck.exists():
        state = torch.load(ck, map_location=device, weights_only=False)
        same = {k: v for k, v in state["config"].items() if k != "device"} == {k: v for k, v in config.items() if k != "device"}
        if not same:
            raise SystemExit(f"{ck} was made with other settings: {state['config']}")
        model.load_state_dict(state["model"]); opt.load_state_dict(state["opt"]); sched.load_state_dict(state["sched"])
        gen.set_state(state["gen"]); rng.bit_generator.state = state["rng"]
        first, spent = state["epoch"] + 1, state["seconds"]
    log = open(out / "log.jsonl", "a" if first > 1 else "w"); t0 = time.time() - spent
    for ep in range(first, epochs + 1):
        model.train(); order = rng.permutation(tr); total = 0.0
        for s in range(steps_per_epoch):
            board, pot, behind, w, v, e = batches.get(order[s * batch:(s + 1) * batch], swap_suits=True, generator=gen)
            pred = model(board, pot, behind, w, e)
            has = torch.isfinite(v)
            loss = (huber(pred - torch.nan_to_num(v), delta) * has).sum() / has.sum()
            opt.zero_grad(set_to_none=True); loss.backward(); opt.step(); sched.step()
            total += loss.item()
        line = {"epoch": ep, "train_loss": total / steps_per_epoch, "seconds": round(time.time() - t0, 1)}
        if len(watch) and (ep % max(1, epochs // 25) == 0 or ep in (1, epochs)):
            m = measure(model, batches, watch)
            line["held_hand_error_pct_pot"] = round(float(m["hand"].mean()), 4); line["held_range_error_pct_pot"] = round(float(m["range"].mean()), 4)
        log.write(json.dumps(line) + "\n"); log.flush()
        if not quiet and len(line) > 3:
            print(line, flush=True)
        torch.save({"config": config, "epoch": ep, "seconds": time.time() - t0, "model": model.state_dict(), "opt": opt.state_dict(),
                    "sched": sched.state_dict(), "gen": gen.get_state(), "rng": rng.bit_generator.state}, str(ck) + ".tmp")
        (Path(str(ck) + ".tmp")).replace(ck)
        if (out / "STOP").exists() and ep < epochs:
            print(f"stopped after pass {ep} of {epochs} by the STOP file; carry on with --resume", flush=True)
            return None
    rep = {"config": config, "train_seconds": round(time.time() - t0, 1), "splits": report(model, data, batches)}
    (out / "report.json").write_text(json.dumps(rep, indent=1))
    torch.save({"config": config, "state": model.state_dict()}, out / "model.pt")
    export(model.cpu(), out, extra={"trained_on": config})
    return rep


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("set"); ap.add_argument("--out", required=True)
    ap.add_argument("--size", default="small", choices=["tiny", "small", "medium", "large"])
    ap.add_argument("--baseline", default="none", choices=["none", "equity"]); ap.add_argument("--zero-sum", action="store_true")
    ap.add_argument("--epochs", type=int, default=100); ap.add_argument("--batch", type=int, default=256)
    ap.add_argument("--lr", type=float, default=1e-3); ap.add_argument("--limit", type=int); ap.add_argument("--seed", type=int, default=0)
    ap.add_argument("--delta", type=float, default=0.1); ap.add_argument("--device"); ap.add_argument("--resume", action="store_true")
    ap.add_argument("--threads", type=int, help="processor threads to use (for sharing the machine with another job)")
    a = ap.parse_args()
    if a.threads:
        torch.set_num_threads(a.threads)
    r = train(a.set, a.out, a.size, a.baseline, a.zero_sum, a.epochs, a.batch, a.lr, a.limit, a.seed, a.delta, a.device, resume=a.resume)
    if r is None:
        raise SystemExit(0)
    print(json.dumps({s: v["all"] for s, v in r["splits"].items()}, indent=1))
