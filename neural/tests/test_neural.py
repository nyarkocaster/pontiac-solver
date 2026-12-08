"""Checks on the network code that need no solver and no training data.  pytest neural/tests"""
import itertools, random, sys
from pathlib import Path
import numpy as np
import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from neural import cards as C

torch = pytest.importorskip("torch")
from neural import model as M, export_weights as X


def _five(cs):
    r = sorted((c // 4 for c in cs), reverse=True); flush = len({c % 4 for c in cs}) == 1
    u = sorted(set(r), reverse=True); st = 0
    if len(u) == 5 and u[0] - u[4] == 4: st = u[0] + 1
    if u == [12, 3, 2, 1, 0]: st = 4
    cnt = sorted(((r.count(x), x) for x in u), reverse=True)
    shape = [c for c, _ in cnt]; order = [x for _, x in cnt]
    if st and flush: return (8, st)
    if shape == [4, 1]: return (7, *order)
    if shape == [3, 2]: return (6, *order)
    if flush: return (5, *r)
    if st: return (4, st)
    if shape == [3, 1, 1]: return (3, *order)
    if shape == [2, 2, 1]: return (2, *order)
    if shape == [2, 1, 1, 1]: return (1, *order)
    return (0, *r)


def _ranges(board, seed=0, share=0.3):
    rng = np.random.default_rng(seed)
    w = rng.random((2, 1326)) * (rng.random((2, 1326)) < share)
    w[:, C.MEMBER[board].sum(0) > 0] = 0
    return w


def test_hand_order_matches_the_export():
    assert C.PAIRS[0] == (0, 1) and C.PAIRS[-1] == (50, 51) and len(C.PAIRS) == 1326
    assert C.parse_board("2cAs") == [0, 51]


def test_seven_card_strength_against_a_slow_evaluator():
    rnd = random.Random(1)
    hands = [rnd.sample(range(52), 7) for _ in range(3000)]
    slow = [max(_five(c) for c in itertools.combinations(h, 5)) for h in hands]
    fast = C.strength(np.array(hands))
    idx = sorted(range(len(hands)), key=lambda i: slow[i])
    for a, b in zip(idx, idx[1:]):
        assert (slow[a] < slow[b]) == (fast[a] < fast[b]) and (slow[a] == slow[b]) == (fast[a] == fast[b])


def test_equity_adds_up_and_matches_a_slow_count():
    board = C.parse_board("Ks8s3d2c"); w = _ranges(board)
    e = C.turn_equity(board, w); f, mass = C.facing(w)
    assert abs(sum(np.nansum(w[p] * f[p] * e[p]) for p in (0, 1)) / mass - 1) < 1e-9
    p, h = 0, 100
    num = den = 0.0
    for o in np.nonzero(w[1])[0]:
        if {C.LO[o], C.HI[o]} & {C.LO[h], C.HI[h]}: continue
        for r in range(52):
            if r in board or r in (C.LO[o], C.HI[o], C.LO[h], C.HI[h]): continue
            a = C.strength(np.array([C.LO[h], C.HI[h], *board, r])); b = C.strength(np.array([C.LO[o], C.HI[o], *board, r]))
            num += w[1][o] * (1 if a > b else 0.5 if a == b else 0); den += w[1][o]
    assert abs(e[p, h] - num / den) < 1e-9


def test_suit_swaps():
    board = C.parse_board("Ks8s3d2c"); w = _ranges(board); e = C.turn_equity(board, w)
    for k in (0, 7, 23):
        b2 = [int(C.CARD_MAP[k][c]) for c in board]
        e2 = C.turn_equity(b2, w[:, C.HAND_SOURCE[k]])
        assert np.nanmax(np.abs(e2 - e[:, C.HAND_SOURCE[k]])) < 1e-9
        assert C.flop_type(b2[:3]) == C.flop_type(board[:3])
    assert len({C.flop_type(list(f)) for f in itertools.combinations(range(52), 3)}) == 1755


def test_facing_matches_between_numpy_and_torch():
    board = C.parse_board("Ks8s3d2c"); w = _ranges(board)
    f, mass = C.facing(w); ft, masst = M.facing(torch.tensor(w[None], dtype=torch.float64).float())
    assert np.allclose(ft[0].numpy(), f, rtol=1e-4, atol=1e-3) and abs(masst.item() / mass - 1) < 1e-4


def test_zero_sum_fix_makes_the_range_values_add_to_the_pot():
    board = C.parse_board("Ks8s3d2c"); w = torch.tensor(_ranges(board)[None], dtype=torch.float32)
    v = torch.randn(1, 2, 1326)
    fixed = M.zero_sum_fix(w, v)
    assert abs(M.range_values(w, fixed).sum().item() - 1) < 1e-4
    assert torch.allclose(fixed - v, (fixed - v)[0, 0, 0].expand_as(v))          # every hand moved by the same amount


@pytest.mark.parametrize("baseline,zero_sum", [("none", False), ("equity", True)])
def test_exported_weights_give_the_same_answer_in_plain_numpy(tmp_path, baseline, zero_sum):
    torch.manual_seed(0)
    net = M.TurnNet("tiny", baseline, zero_sum)
    board = C.parse_board("Ks8s3d2c"); w = _ranges(board).astype(np.float32); eq = C.turn_equity(board, w)
    with torch.no_grad():
        want = net(torch.tensor([board]), torch.tensor([6.0]), torch.tensor([30.0]), torch.tensor(w[None]),
                   torch.tensor(eq[None], dtype=torch.float32))[0].numpy()
    X.export(net, tmp_path, bits=32)
    got = X.forward(*X.load(tmp_path), board, 6.0, 30.0, w)
    assert np.abs(got - want).max() < 1e-4
    X.export(net, tmp_path, bits=16)
    got16 = X.forward(*X.load(tmp_path), board, 6.0, 30.0, w)
    assert np.abs(got16 - want).max() < 5e-3


def test_network_sizes_are_those_of_the_spec():
    counts = {s: M.TurnNet(s).count() for s in ("small", "medium", "large")}
    assert 3.0e6 < counts["small"] < 4.2e6 and 9e6 < counts["medium"] < 12e6 and 18e6 < counts["large"] < 22e6
