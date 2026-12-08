"""Cards, the fixed order of the 1,326 hands, suit swaps, flop types, and showdown equity on the turn.

Card numbering and hand order are the turn export's (docs/TURN_EXPORT.md): a card is
rank * 4 + suit (2c = 0, As = 51); hands are listed by lower card, then higher card.
"""
import itertools
import numpy as np

RANKS, SUITS = "23456789TJQKA", "cdhs"
PAIRS = [(lo, hi) for lo in range(52) for hi in range(lo + 1, 52)]
LO = np.array([a for a, _ in PAIRS]); HI = np.array([b for _, b in PAIRS])
HAND_INDEX = {p: i for i, p in enumerate(PAIRS)}
NH = 1326
# MEMBER[c, h] is 1 when hand h holds card c
MEMBER = np.zeros((52, NH)); MEMBER[LO, np.arange(NH)] = 1; MEMBER[HI, np.arange(NH)] = 1


def parse_board(text):
    return [RANKS.index(text[i]) * 4 + SUITS.index(text[i + 1]) for i in range(0, len(text), 2)]


def card_name(c):
    return RANKS[c // 4] + SUITS[c % 4]


# ---- suit swaps: the 24 ways to rename the suits ----
SUIT_PERMS = list(itertools.permutations(range(4)))
CARD_MAP = np.array([[(c // 4) * 4 + p[c % 4] for c in range(52)] for p in SUIT_PERMS])        # [perm, card] -> card


def _hand_source():
    src = np.zeros((len(SUIT_PERMS), NH), dtype=np.int64)
    for k in range(len(SUIT_PERMS)):
        a, b = CARD_MAP[k][LO], CARD_MAP[k][HI]
        new = np.array([HAND_INDEX[(min(x, y), max(x, y))] for x, y in zip(a, b)])
        src[k, new] = np.arange(NH)
    return src


# after swap k, the hand in place j is the old hand HAND_SOURCE[k, j]:  new_row = old_row[HAND_SOURCE[k]]
HAND_SOURCE = _hand_source()


def flop_type(flop_cards):
    """The flop with its suits renamed to a standard form: one of 1,755 kinds, as a string."""
    best = min(tuple(sorted(CARD_MAP[k][c] for c in flop_cards)) for k in range(len(SUIT_PERMS)))
    return "".join(card_name(c) for c in best)


def flop_texture(flop_cards):
    ranks = sorted(c // 4 for c in flop_cards); suits = len({c % 4 for c in flop_cards})
    paired = "trips" if len(set(ranks)) == 1 else "paired" if len(set(ranks)) == 2 else "unpaired"
    return paired + ", " + {1: "one suit", 2: "two suits", 3: "three suits"}[suits]


# ---- seven-card strength: a number that is larger for a better hand, equal for a tie ----
def _tables():
    top = np.zeros((8192, 6), dtype=np.int64)          # top[m, n]: the n highest bits of m, as a mask
    high = np.zeros(8192, dtype=np.int64)              # index of the highest bit
    straight = np.zeros(8192, dtype=np.int64)          # top rank of the best straight + 1, or 0
    for m in range(1, 8192):
        bits = [b for b in range(12, -1, -1) if m >> b & 1]
        high[m] = bits[0]
        for n in range(1, 6):
            top[m, n] = sum(1 << b for b in bits[:n])
        for t in range(12, 3, -1):
            if all(m >> (t - i) & 1 for i in range(5)):
                straight[m] = t + 1; break
        else:
            if m & 0b1000000001111 == 0b1000000001111:
                straight[m] = 4                        # the wheel: five-high
    return top, high, straight


_TOP, _HIGH, _STRAIGHT = _tables()


def strength(cards):
    """cards: integer array (..., 7). Returns an integer array (...) ranking the best five-card hand."""
    cards = np.asarray(cards)
    shape = cards.shape[:-1]
    c = cards.reshape(-1, 7)
    n = len(c); rows = np.arange(n)
    r, s = c // 4, c % 4
    counts = np.zeros((n, 13), dtype=np.int64); suit_n = np.zeros((n, 4), dtype=np.int64)
    suit_mask = np.zeros((n, 4), dtype=np.int64)
    for j in range(7):
        counts[rows, r[:, j]] += 1
        suit_n[rows, s[:, j]] += 1
        suit_mask[rows, s[:, j]] |= 1 << r[:, j]
    bit = 1 << np.arange(13)
    m1 = ((counts >= 1) * bit).sum(1); m2 = ((counts >= 2) * bit).sum(1)
    m3 = ((counts >= 3) * bit).sum(1); m4 = ((counts >= 4) * bit).sum(1)

    def score(cat, a=0, b=0, kick=0):
        return (cat << 24) | (a << 20) | (b << 16) | kick

    out = score(0, kick=_TOP[m1, 5])                                             # high card
    p = _HIGH[m2]; has = m2 > 0
    out = np.where(has, score(1, p, 0, _TOP[m1 & ~(1 << p), 3]), out)            # one pair
    rest2 = m2 & ~(1 << p); p2 = _HIGH[rest2]; has = rest2 > 0
    out = np.where(has, score(2, p, p2, _TOP[m1 & ~(1 << p) & ~(1 << p2), 1]), out)   # two pair
    t = _HIGH[m3]; has3 = m3 > 0
    out = np.where(has3, score(3, t, 0, _TOP[m1 & ~(1 << t), 2]), out)           # three of a kind
    st = _STRAIGHT[m1]
    out = np.where(st > 0, score(4, st), out)                                    # straight
    fs = suit_n.argmax(1); flush = suit_n[rows, fs] >= 5; fm = suit_mask[rows, fs]
    out = np.where(flush, score(5, kick=_TOP[fm, 5]), out)                       # flush
    rest = m2 & ~(1 << t); has = has3 & (rest > 0)
    out = np.where(has, score(6, t, _HIGH[rest]), out)                           # full house
    q = _HIGH[m4]; has = m4 > 0
    out = np.where(has, score(7, q, 0, _TOP[m1 & ~(1 << q), 1]), out)            # four of a kind
    sf = _STRAIGHT[fm]
    out = np.where(flush & (sf > 0), score(8, sf), out)                          # straight flush
    return out.reshape(shape)


def turn_equity(board, weights):
    """Showdown equity of every hand against the other player's range, checked down from the turn.

    board: four card numbers. weights: (2, 1326). Returns (2, 1326): the share of the pot a hand wins
    at showdown over every river card (a tie counts half), against the other range's hands that share
    no card with it. NaN where the hand is blocked by the board or faces nothing.
    """
    w = np.asarray(weights, dtype=np.float64)
    board = list(board)
    rivers = [c for c in range(52) if c not in board]
    R = len(rivers)
    cards = np.empty((R, NH, 7), dtype=np.int64)
    cards[:, :, 0] = LO; cards[:, :, 1] = HI
    cards[:, :, 2:6] = board
    cards[:, :, 6] = np.array(rivers)[:, None]
    s = strength(cards)                                                          # (R, NH)
    dead = MEMBER[board].sum(0) > 0                                              # (NH,)
    alive = ~(dead[None, :] | (MEMBER[rivers] > 0))                              # (R, NH)
    order = np.argsort(s, axis=1, kind="stable")
    ss = np.take_along_axis(s, order, 1)
    left = np.empty((R, NH), dtype=np.int64); right = np.empty((R, NH), dtype=np.int64)
    for i in range(R):
        left[i] = np.searchsorted(ss[i], s[i], "left"); right[i] = np.searchsorted(ss[i], s[i], "right")
    out = np.full((2, NH), np.nan)
    ri = np.arange(R)[:, None]
    for p in (0, 1):
        o = w[1 - p][None, :] * alive                                            # the other range, per river
        os_ = np.take_along_axis(o, order, 1)
        cum = np.concatenate([np.zeros((R, 1)), np.cumsum(os_, 1)], 1)           # (R, NH+1)
        # the same running totals, for the other range's hands holding each card
        per = MEMBER[:, order].transpose(1, 0, 2) * os_[:, None, :]              # (R, 52, NH)
        cumc = np.concatenate([np.zeros((R, 52, 1)), np.cumsum(per, 2)], 2)      # (R, 52, NH+1)
        lo = np.broadcast_to(LO, (R, NH)); hi = np.broadcast_to(HI, (R, NH))
        cl = lambda card, at: cumc[ri, card, at]
        win = cum[ri, left] - cl(lo, left) - cl(hi, left)
        tie = (cum[ri, right] - cum[ri, left]) - (cl(lo, right) - cl(lo, left)) - (cl(hi, right) - cl(hi, left)) + o
        total = cum[:, -1:] - cumc[ri, lo, NH] - cumc[ri, hi, NH] + o
        num = ((win + 0.5 * tie) * alive).sum(0); den = (total * alive).sum(0)
        ok = (den > 0) & ~dead
        out[p, ok] = num[ok] / den[ok]
    return out


def facing(weights):
    """How much of the other range each hand can face (the other player's hands sharing no card with
    it), shape (2, 1326), and the two ranges' joint mass. Same as the solver package's reader."""
    w = np.asarray(weights, dtype=np.float64)
    out = np.zeros((2, NH))
    for p in (0, 1):
        o = w[1 - p]
        per_card = np.bincount(LO, o, 52) + np.bincount(HI, o, 52)
        out[p] = o.sum() - per_card[LO] - per_card[HI] + o
    return out, float((w[0] * out[0]).sum())
