"""The heads-up turn value network (spec 2): a stack of fully connected layers with skip connections.

In:  the board, two numbers (stack behind / pot, and the pot in big blinds) and both ranges.
Out: every hand's value for each player, as a share of the pot at the turn start.

Two options, each to be tested against the plain version:
    baseline "equity"   the network predicts the difference from showdown equity
    zero_sum            after the network answers, any shortfall of the two range values from the
                        pot is spread evenly over every hand
"""
import numpy as np
import torch
import torch.nn as nn

try:
    from . import cards as C
except ImportError:
    import cards as C

SIZES = {"small": (4, 512), "medium": (6, 1024), "large": (6, 1536), "tiny": (2, 64)}   # layers x width
RANGE_SCALE = 100.0          # each range is rescaled to add to this
N_BOARD = 2 * (52 + 13 + 4)  # the flop as a set, then the turn card: cards, ranks, suits
N_IN = N_BOARD + 2 + 2 * C.NH


def features(board, pot, behind, weights):
    """board (B, 4) integers, flop first; pot, behind (B,); weights (B, 2, 1326). Returns (B, N_IN)."""
    B = board.shape[0]
    dev = weights.device
    flop, turn = board[:, :3], board[:, 3:]
    x = torch.zeros(B, N_BOARD, device=dev)
    rows = torch.arange(B, device=dev)[:, None]
    one = torch.ones(B, 3, device=dev)
    x.index_put_((rows, flop), one, accumulate=True)
    x.index_put_((rows, 52 + flop // 4), one / 3, accumulate=True)
    x.index_put_((rows, 65 + flop % 4), one / 3, accumulate=True)
    x[rows, 69 + turn] = 1; x[rows, 121 + turn // 4] = 1; x[rows, 134 + turn % 4] = 1
    nums = torch.stack([torch.log(behind / pot), torch.log(pot)], 1)
    w = weights / weights.sum(2, keepdim=True).clamp_min(1e-30) * RANGE_SCALE
    return torch.cat([x, nums, w.reshape(B, -1)], 1)


_MEMBER = {}


def _member(dev):
    if dev not in _MEMBER:
        _MEMBER[dev] = (torch.tensor(C.MEMBER, dtype=torch.float32, device=dev), torch.tensor(C.LO, device=dev), torch.tensor(C.HI, device=dev))
    return _MEMBER[dev]


def facing(weights):
    """(B, 2, 1326): how much of the other range each hand can face; and the joint mass (B,)."""
    member, lo, hi = _member(weights.device)
    o = weights.flip(1)
    per_card = o @ member.T                                           # (B, 2, 52)
    f = o.sum(2, keepdim=True) - per_card[:, :, lo] - per_card[:, :, hi] + o
    return f, (weights[:, 0] * f[:, 0]).sum(1)


def range_values(weights, values, f=None, mass=None):
    """(B, 2): each player's range-weighted value. Hands without a value (NaN) count as nothing."""
    if f is None:
        f, mass = facing(weights)
    return (weights * f * torch.nan_to_num(values)).sum(2) / mass.clamp_min(1e-30)[:, None]


def zero_sum_fix(weights, values):
    """Adds the same amount to every hand so the two range values add up to the whole pot (1)."""
    r = range_values(weights, values)
    return values + ((1 - r.sum(1)) / 2)[:, None, None]


class TurnNet(nn.Module):
    def __init__(self, size="small", baseline="none", zero_sum=False):
        super().__init__()
        layers, width = SIZES[size]
        self.size, self.baseline, self.zero_sum = size, baseline, zero_sum
        self.first = nn.Linear(N_IN, width)
        self.hidden = nn.ModuleList(nn.Linear(width, width) for _ in range(layers - 1))
        self.last = nn.Linear(width, 2 * C.NH)

    def forward(self, board, pot, behind, weights, equity=None):
        h = torch.relu(self.first(features(board, pot, behind, weights)))
        for layer in self.hidden:
            h = h + torch.relu(layer(h))                               # skip connection
        v = self.last(h).reshape(-1, 2, C.NH)
        if self.baseline == "equity":
            v = v + torch.nan_to_num(equity, nan=0.5)
        if self.zero_sum:
            v = zero_sum_fix(weights, v)
        return v

    def count(self):
        return sum(p.numel() for p in self.parameters())
