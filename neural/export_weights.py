"""Writes a trained network as plain arrays a program can read without any library, and reads it back.

    weights.json   what the arrays are, in order, and how the input is laid out
    weights.bin    the arrays one after another, little-endian 16-bit (or 32-bit) floats, row by row

`forward` below is the whole calculation in plain numpy. It is the reference the Rust side is to match.
"""
import json
from pathlib import Path
import numpy as np

try:
    from . import cards as C
    from .model import RANGE_SCALE, N_BOARD, N_IN, SIZES
except ImportError:
    import cards as C
    from model import RANGE_SCALE, N_BOARD, N_IN, SIZES


def export(model, folder, bits=16, extra=None):
    folder = Path(folder); folder.mkdir(parents=True, exist_ok=True)
    dtype = {16: "<f2", 32: "<f4"}[bits]
    arrays, offset = [], 0
    with open(folder / "weights.bin", "wb") as fh:
        for name, p in model.state_dict().items():
            a = p.detach().cpu().numpy().astype(dtype)
            fh.write(a.tobytes())
            arrays.append({"name": name, "shape": list(a.shape), "offset_numbers": offset}); offset += a.size
    layers, width = SIZES[model.size]
    info = {"format": "pontiac-turn-net-1", "bits": bits, "numbers": offset, "size": model.size, "layers": layers, "width": width,
            "baseline": model.baseline, "zero_sum": model.zero_sum, "range_scale": RANGE_SCALE, "inputs": N_IN,
            "input_layout": [
                "0-51: 1 for each flop card (card = rank*4 + suit; 2c = 0, As = 51)",
                "52-64: flop cards of each rank / 3;  65-68: flop cards of each suit / 3",
                "69-120: 1 for the turn card;  121-133: 1 for its rank;  134-137: 1 for its suit",
                "138: ln(stack behind / pot);  139: ln(pot in big blinds)",
                "140-1465: range of the player out of position, rescaled to add to range_scale, hands in the turn export's order",
                "1466-2791: range of the player in position, the same"],
            "calculation": "h = relu(first(x)); for each hidden layer: h = h + relu(layer(h)); out = last(h), 1326 numbers for the "
                           "player out of position then 1326 for the player in position; a matrix is stored as [outputs][inputs] and "
                           "layer(h) = matrix . h + bias. If baseline is 'equity', add each hand's showdown equity against the other "
                           "range. If zero_sum, add (1 - sum of the two range values) / 2 to every hand. Values are shares of the pot "
                           "at the turn start.",
            "arrays": arrays}
    info.update(extra or {})
    (folder / "weights.json").write_text(json.dumps(info, indent=1))
    return info


def load(folder):
    folder = Path(folder)
    info = json.loads((folder / "weights.json").read_text())
    raw = np.fromfile(folder / "weights.bin", dtype={16: "<f2", 32: "<f4"}[info["bits"]]).astype(np.float32)
    arrays = {a["name"]: raw[a["offset_numbers"]: a["offset_numbers"] + int(np.prod(a["shape"]))].reshape(a["shape"]) for a in info["arrays"]}
    return info, arrays


def forward(info, arrays, board, pot_bb, behind_bb, weights):
    """One situation, in plain numpy. board: four card numbers, flop first; weights (2, 1326).
    Returns (2, 1326) values as shares of the pot."""
    w = np.asarray(weights, dtype=np.float64)
    x = np.zeros(info["inputs"])
    for c in board[:3]:
        x[c] += 1; x[52 + c // 4] += 1 / 3; x[65 + c % 4] += 1 / 3
    t = board[3]
    x[69 + t] = 1; x[121 + t // 4] = 1; x[134 + t % 4] = 1
    x[138] = np.log(behind_bb / pot_bb); x[139] = np.log(pot_bb)
    x[140:] = (w / np.maximum(w.sum(1, keepdims=True), 1e-30) * info["range_scale"]).reshape(-1)
    h = np.maximum(arrays["first.weight"] @ x + arrays["first.bias"], 0)
    for i in range(info["layers"] - 1):
        h = h + np.maximum(arrays[f"hidden.{i}.weight"] @ h + arrays[f"hidden.{i}.bias"], 0)
    v = (arrays["last.weight"] @ h + arrays["last.bias"]).reshape(2, C.NH)
    if info["baseline"] == "equity":
        v = v + np.nan_to_num(C.turn_equity(board, w), nan=0.5)
    if info["zero_sum"]:
        f, mass = C.facing(w)
        if mass > 0:
            v = v + (1 - (w * f * v).sum() / mass) / 2
    return v
