"""Smoke tests: a river spot solves in well under a second, so these run anywhere."""
import json
from pathlib import Path

import pytest

import pontiac

SPOT = json.loads((Path(__file__).parent.parent / "examples" / "river_quick.json").read_text())
NODE = "river/BB_check/SB_bet0.5"


def freqs(node):
    return {a["name"]: a["frequency"] for a in node["actions"]}


def test_version():
    # the bundled program must be the same version as the package, so the tests never run a stale build
    assert pontiac.version().startswith(f"pontiac {pontiac.__version__} ")


def test_solve_reaches_target_and_evs_add_up(tmp_path):
    save = tmp_path / "spot.pontiac"
    r = pontiac.solve(SPOT, save=save)
    assert r["version"] == pontiac.version()
    assert r["out_of_position"] == "BB" and r["in_position"] == "SB"
    assert r["exploitability_pct"] <= SPOT["target_exploitability_pct"]
    assert r["stopped_because"] == "target_reached"
    assert abs(sum(r["ev_bb"].values()) - SPOT["pot_bb"]) < 0.05
    root = r["nodes"]["river"]
    assert root["player"] == "BB" and abs(sum(freqs(root).values()) - 1) < 1e-3
    assert "by_class" in root and "by_combo" in root
    # the saved solve answers the same question without solving again
    q = pontiac.query(save, NODE, hand="Q9s")
    assert q["player"] == "BB" and set(q["by_combo"]) == {"Qc9c", "Qd9d", "Qs9s"}
    assert q["by_class"]["Q9s"]["freqs"] == r["nodes"][NODE]["by_class"]["Q9s"]["freqs"]
    one = pontiac.query(save, NODE, hand="9cQc")
    assert list(one["by_combo"]) == ["Qc9c"]


def test_same_spot_gives_same_answer():
    a, b = pontiac.solve(SPOT), pontiac.solve(SPOT)
    assert a["ev_bb"] == b["ev_bb"] and a["iterations"] == b["iterations"]


def test_lock_every_action_for_some_hands():
    lock = {"node": NODE, "player": "BB", "lock": {"hands": "Q9s,Q8s,Q7s", "action_freqs": {"fold": 0, "call": 1, "allin": 0}}}
    r = pontiac.solve({**SPOT, "node_locks": [lock]})
    n = r["nodes"][NODE]
    assert "normal" not in r and n["locked"] and r["locked_decisions"] == 1
    assert n["by_class"]["Q9s"]["freqs"]["call"] == 1.0
    assert n["by_class"]["TT"]["freqs"]["call"] < 1.0  # hands outside the lock stay free


def test_partial_lock_keeps_normal_proportions():
    lock = {"node": NODE, "player": "BB", "lock": {"action_freqs": {"allin": 0.0}}}
    r = pontiac.solve({**SPOT, "node_locks": [lock]})
    assert "normal" in r  # a normal solve ran first
    assert freqs(r["nodes"][NODE])["allin"] == 0.0
    assert r["ev_bb"]["BB"] <= r["normal"]["ev_bb"]["BB"] + 0.02  # giving up an option cannot help


def test_habit():
    r = pontiac.solve({**SPOT, "habits": [{"player": "BB", "effect": "fold_less", "strength": 0.6}]})
    assert r["locked_decisions"] > 0
    assert r["ev_bb"]["SB"] > r["normal"]["ev_bb"]["SB"]  # the caller pays for it


def test_errors_are_readable():
    with pytest.raises(pontiac.SolverError, match="not an action"):
        pontiac.solve({**SPOT, "node_locks": [{"node": NODE, "lock": {"action_freqs": {"limp": 1}}}]})
    with pytest.raises(pontiac.SolverError, match="BB's turn"):
        pontiac.solve({**SPOT, "report_nodes": ["river/SB_check"]})
    with pytest.raises(pontiac.SolverError, match="ranges.BB"):
        pontiac.solve({**SPOT, "ranges": {"SB": "AA"}})


def test_auto_sizes_keeps_the_most_used_sizes():
    offered = [0.33, 0.66, 1.0, 1.5]
    r = pontiac.solve({**SPOT, "auto_sizes": {"candidates": offered, "keep": 2}})
    a = r["auto_sizes"]
    assert a["street"] == "river" and a["offered"] == offered
    for i, who in enumerate(("BB", "SB")):
        kept = a["chosen"][who]
        assert 1 <= len(kept) <= 2 and set(kept) <= set(offered)
        # the kept sizes are the most used ones in the rough solve, and are what the final solve offers
        use = {float(k[3:]): v for k, v in a["use"][who].items() if k.startswith("bet")}
        assert max(use, key=use.get) in kept
        node = r["nodes"]["river" if i == 0 else "river/BB_check"]
        assert {float(n[3:]) for n in freqs(node) if n.startswith("bet")} == set(kept)
        assert r["spot"]["bet_tree"][who]["river"]["bet"] == kept
    assert "auto_sizes" not in r["spot"] and r["stopped_because"] == "target_reached"
    assert abs(sum(r["ev_bb"].values()) - SPOT["pot_bb"]) < 0.05
    # plain true uses the standard menu
    assert pontiac.solve({**SPOT, "auto_sizes": True})["auto_sizes"]["offered"] == [0.25, 0.33, 0.5, 0.75, 1.0, 1.5]


def test_auto_sizes_errors_are_readable():
    with pytest.raises(pontiac.SolverError, match="cannot be combined with node_locks"):
        pontiac.solve({**SPOT, "auto_sizes": True, "node_locks": [{"node": NODE, "lock": {"action_freqs": {"fold": 1}}}]})
    with pytest.raises(pontiac.SolverError, match="more candidates"):
        pontiac.solve({**SPOT, "auto_sizes": {"candidates": [0.5, 1.0], "keep": 2}})
    with pytest.raises(pontiac.SolverError, match="two-player spots"):
        pontiac.solve({**THREE, "auto_sizes": True})


# ---- three players ----

THREE = json.loads((Path(__file__).parent.parent / "examples" / "three_way_river.json").read_text())


def test_three_players_unequal_stacks_and_rake():
    r = pontiac.solve(THREE)
    assert r["acting_order"] == ["BB", "CO", "BTN"]
    assert r["exploitability_pct"] <= THREE["target_exploitability_pct"]
    total = sum(r["ev_bb"].values())
    # rake comes out of the pot: 5% capped at 1.5 bb
    assert THREE["pot_bb"] - 1.5 - 0.05 <= total < THREE["pot_bb"]
    root = r["nodes"]["river"]
    assert root["player"] == "BB" and abs(sum(freqs(root).values()) - 1) < 1e-3
    assert root["stacks_bb"] == {"BB": 40.0, "CO": 100.0, "BTN": 65.0}
    # the shortest stack can never put in more than it has
    assert all(a["amount_bb"] <= 40.0 + 1e-6 for a in root["actions"])


def test_three_players_node_lock_is_obeyed():
    spot = dict(THREE, node_locks=[{"node": "river", "player": "BB", "action_freqs": {"check": 1.0}}])
    r = pontiac.solve(spot)
    assert r["locked_decisions"] >= 1
    assert freqs(r["nodes"]["river"])["check"] == pytest.approx(1.0, abs=1e-4)


def test_three_players_habit_reports_normal_play_too():
    spot = dict(THREE, habits=[{"player": "BTN", "street": "river", "effect": "fold_more", "strength": 0.5}])
    r = pontiac.solve(spot)
    assert "normal" in r and r["gain_pct_by_player"]["BTN"] == 0.0
    # the others profit from the mistake
    assert r["ev_bb"]["BTN"] < r["normal"]["ev_bb"]["BTN"]


def test_three_players_save_and_query(tmp_path):
    path = str(tmp_path / "three.pontiac")
    spot = dict(THREE, node_locks=[{"node": "river", "player": "BB", "action_freqs": {"check": 0.5}}])
    r = pontiac.solve(spot, save=path)
    assert r["saved_to"] == path and "normal" in r
    # every reported node reads back exactly, from the locked solve and from the normal one
    for node, want in list(r["nodes"].items())[:6]:
        got = pontiac.query(path, node, detail="combo")
        assert got["solve"] == "locked"
        assert {k: v for k, v in got.items() if k not in ("version", "solve")} == want
    first = next(iter(r["normal"]["nodes"]))
    got = pontiac.query(path, first, detail="combo", normal=True)
    assert got["solve"] == "normal" and got["actions"] == r["normal"]["nodes"][first]["actions"]
    # one hand class
    cls = next(iter(r["nodes"]["river"]["by_class"]))
    one = pontiac.query(path, "river", hand=cls)
    assert list(one["by_class"]) == [cls] and one["by_combo"]
    with pytest.raises(pontiac.SolverError, match="not available here"):
        pontiac.query(path, "river/BB_bet99")


# ---- push/fold ----

def test_pushfold_matches_published_ranges():
    r = pontiac.pushfold(10)
    assert r["jam_pct"] == pytest.approx(0.58, abs=0.03)
    assert r["call_pct"] == pytest.approx(0.37, abs=0.03)
    jam = dict(zip(r["classes"], r["jam"]))
    call = dict(zip(r["classes"], r["call"]))
    assert jam["AA"] == 1 and jam["22"] == 1 and jam["72o"] == 0
    assert call["A2o"] == 1 and call["32o"] == 0
    assert r["ev_small_blind_bb"] == pytest.approx(-r["ev_big_blind_bb"])
    # shorter stacks jam wider
    assert pontiac.pushfold(5)["jam_pct"] > r["jam_pct"] > pontiac.pushfold(20)["jam_pct"]


def test_pushfold_rejects_nonsense():
    with pytest.raises(pontiac.SolverError):
        pontiac.pushfold(0.5)


# ---- the two engines against each other ----

ALL_HANDS = ("22+,A2s+,K2s+,Q2s+,J2s+,T2s+,92s+,82s+,72s+,62s+,52s+,42s+,32s,"
             "A2o+,K2o+,Q2o+,J2o+,T2o+,92o+,82o+,72o+,62o+,52o+,42o+,32o")


@pytest.mark.parametrize("board,street", [("Qh8c3h5d2s", "river"), ("Qh8c3h5d", "turn")])
def test_three_player_engine_agrees_with_two_player_engine(board, street):
    """A three-way pot where one player has already folded is a heads-up pot. The three-player
    engine (written for this project) and the two-player engine (postflop-solver) share no code,
    so the same answer from both is an independent check on each."""
    sb = "QQ,88,33,AQs-A9s,KQs,QJs,QTs,AQo,KQo,QJo,A8s,98s,JTs,T9s,76s,65s,55,44,KTs,K9s"
    bb = "Q9s,Q8s,Q7s,Q9o,KQo:0.5,A8s,K8s,98s,87s,A3s,JJ:0.25,TT,99,77,66,A5s,A4s,64s,54s,KJo,J9s"
    streets = {s: {"bet": [0.5], "raise": [2.5]} for s in ("turn", "river")}
    two = pontiac.solve({
        "players": ["SB", "BB"], "effective_stack_bb": 30, "pot_bb": 12, "board": board,
        "ranges": {"SB": sb, "BB": bb}, "bet_tree": dict(streets, allin_threshold=0),
        "target_exploitability_pct": 0.05, "max_seconds": 120})
    three = pontiac.solve({
        "players": ["BB", "CO", "BTN"], "folded": ["BTN"], "effective_stack_bb": 30, "pot_bb": 12, "board": board,
        # the folded player's cards are unknown, so they hold every hand equally
        "ranges": {"BB": bb, "CO": sb, "BTN": ALL_HANDS},
        "bet_tree": dict(streets, max_raises=3, allin_spr=0.0), "later_cards": "exact",
        "target_exploitability_pct": 0.05, "max_seconds": 300})
    assert sorted(k.replace("SB_", "CO_") for k in two["nodes"]) == sorted(three["nodes"])
    assert three["ev_bb"]["BTN"] == 0
    assert three["ev_bb"]["BB"] == pytest.approx(two["ev_bb"]["BB"], abs=0.02)
    assert three["ev_bb"]["CO"] == pytest.approx(two["ev_bb"]["SB"], abs=0.02)


# ---- tournaments ----

def test_icm_known_values():
    r = pontiac.icm([5000, 3000, 2000], [50, 30, 20])
    assert r["prize_value"] == pytest.approx([38.3929, 32.75, 28.8571], abs=1e-3)
    assert sum(r["prize_value"]) == pytest.approx(100)


def test_three_handed_pushfold_chips_and_prizes():
    chips = pontiac.pushfold3([10, 10, 10], iterations=120)
    prizes = pontiac.pushfold3([10, 10, 10], payouts=[50, 30, 20], iterations=120)
    d = lambda r: {x["id"]: x for x in r["decisions"]}
    assert sum(chips["value"]) == pytest.approx(0, abs=1e-3)
    assert sum(prizes["value"]) == pytest.approx(100, abs=0.01)
    assert max(chips["max_gain"]) < 0.02
    # with the button folded, the blinds play close to the heads-up ranges
    assert d(chips)["sb_jam"]["pct"] == pytest.approx(pontiac.pushfold(10)["jam_pct"], abs=0.03)
    # playing for prize money tightens every call
    for k in ("sb_call", "bb_call_btn", "bb_call_sb", "bb_call_both"):
        assert d(prizes)[k]["pct"] < d(chips)[k]["pct"]
    aa = chips["classes"].index("AA")
    assert all(x["freq"][aa] == 1 for x in chips["decisions"])


def test_heads_up_preflop():
    """Limps and raises can only help the button compared with push-or-fold, the strategy is
    stable inside its own model, and every flop line hands over two usable ranges."""
    r = pontiac.preflop(20, iterations=1200)
    pf = pontiac.pushfold(20)
    assert r["ev_button_bb"] > pf["ev_small_blind_bb"]
    assert abs(r["ev_button_bb"] + r["ev_big_blind_bb"]) < 1e-3
    assert r["max_gain_bb"] < 0.01
    root = r["nodes"][0]
    assert root["actions"][0] == "Fold" and "Limp" in root["actions"] and "All-in" in root["actions"]
    assert abs(sum(root["freqs"]) - 1) < 1e-3
    for k in range(169):
        assert abs(sum(a[k] for a in root["strategy"]) - 1) < 0.01
    aces = r["classes"].index("AA"); worst = r["classes"].index("32o")
    assert root["strategy"][0][aces] == 0 and root["strategy"][0][worst] > root["strategy"][0][aces]
    assert r["lines"] and all(l["button_range"] and l["big_blind_range"] and 0 < l["button_share"] < 1 for l in r["lines"])
    # with nothing but all-in or fold allowed past 2 bb the answer must match the push/fold calculator
    tiny = pontiac.preflop(3, limp=False, open_sizes=[2.0], iterations=3000)
    jam = tiny["nodes"][0]["freqs"][tiny["nodes"][0]["actions"].index("All-in")]
    assert abs(jam - pontiac.pushfold(3)["jam_pct"]) < 0.03


def test_prize_money_payoffs_in_a_two_player_pot():
    spot = json.loads((Path(__file__).parent.parent / "examples" / "icm_bubble_river.json").read_text())
    chips = dict(spot); chips.pop("icm")
    plain = pontiac.solve(chips)
    # winner-take-all between the two players is the same game as playing for chips
    same = pontiac.solve({**chips, "icm": {"payouts": [100]}})
    for name in ("SB", "BB"):
        assert abs(same["ev_bb"][name] - plain["ev_bb"][name]) < 0.02
    assert abs(sum(same["icm"]["prize_pool_share_pct"].values()) - 100) < 0.05
    # on the bubble with a big stack behind, the two players in the pot lose value to those sitting out,
    # and the player who can be knocked out calls an all-in less often
    r = pontiac.solve(spot)
    assert r["exploitability_pct"] <= spot["target_exploitability_pct"]
    assert sum(r["ev_bb"].values()) < spot["pot_bb"] - 0.1
    share, split = r["icm"]["prize_pool_share_pct"], r["icm"]["if_pot_were_split_pct"]
    assert share["BB"] > share["SB"] and abs(sum(share.values()) - sum(split.values())) < 1.0
    node = "river/BB_allin"
    assert freqs(r["nodes"][node])["call"] < freqs(plain["nodes"][node])["call"] - 0.01
    with pytest.raises(pontiac.SolverError):
        pontiac.solve({**spot, "icm": {"payouts": [50, 30, 20], "stacks_bb": {"SB": 30, "BB": 60}}})


def test_prize_money_three_player_engine_agrees_with_two_player_engine():
    """The same cross-check as for chips, for prize money: a three-way pot where one player has
    folded, against the two-player engine with that player's stack listed among the others."""
    sb = "QQ,88,33,AQs-A9s,KQs,QJs,QTs,AQo,KQo,QJo,A8s,98s,JTs,T9s,76s,65s,55,44,KTs,K9s"
    bb = "Q9s,Q8s,Q7s,Q9o,KQo:0.5,A8s,K8s,98s,87s,A3s,JJ:0.25,TT,99,77,66,A5s,A4s,64s,54s,KJo,J9s"
    streets = {"river": {"bet": [0.5], "raise": [2.5]}}
    two = pontiac.solve({
        "players": ["SB", "BB"], "effective_stack_bb": 30, "pot_bb": 12, "board": "Qh8c3h5d2s",
        "ranges": {"SB": sb, "BB": bb}, "bet_tree": dict(streets, allin_threshold=0),
        "target_exploitability_pct": 0.05, "max_seconds": 120, "icm": {"payouts": [50, 30, 20], "others_bb": [25, 40, 9]}})
    spot = {
        "players": ["BB", "CO", "BTN"], "folded": ["BTN"], "stacks_bb": {"BB": 30, "CO": 30, "BTN": 25}, "pot_bb": 12, "board": "Qh8c3h5d2s",
        "ranges": {"BB": bb, "CO": sb, "BTN": ALL_HANDS}, "bet_tree": dict(streets, max_raises=3, allin_spr=0.0),
        "target_exploitability_pct": 0.05, "max_seconds": 300}
    three = pontiac.solve({**spot, "icm": {"payouts": [50, 30, 20], "others_bb": [40, 9]}})
    assert three["ev_bb"]["BB"] == pytest.approx(two["ev_bb"]["BB"], abs=0.02)
    assert three["ev_bb"]["CO"] == pytest.approx(two["ev_bb"]["SB"], abs=0.02)
    assert three["icm"]["prize_pool_share_pct"]["BB"] == pytest.approx(two["icm"]["prize_pool_share_pct"]["BB"], abs=0.02)
    # one prize and nobody else: the same game as chips
    chips = pontiac.solve(spot); one = pontiac.solve({**spot, "icm": {"payouts": [100]}})
    for name in ("BB", "CO"):
        assert one["ev_bb"][name] == pytest.approx(chips["ev_bb"][name], abs=0.02)


def test_prize_money_three_players_at_showdown():
    spot = json.loads((Path(__file__).parent.parent / "examples" / "three_way_river.json").read_text())
    spot.pop("rake")
    r = pontiac.solve({**spot, "icm": {"payouts": [50, 30, 20], "others_bb": [30, 12]}})
    assert r["exploitability_pct"] <= spot["target_exploitability_pct"]
    # the players outside the hand gain when these three clash
    assert sum(r["ev_bb"].values()) < spot["pot_bb"] - 0.2
    assert abs(sum(r["icm"]["prize_pool_share_pct"].values()) - sum(r["icm"]["if_pot_were_split_pct"].values())) < 2.0
    with pytest.raises(pontiac.SolverError):
        pontiac.solve({**spot, "rake": 0.05, "icm": {"payouts": [50, 30, 20]}})


def test_package_carries_examples_guide_and_selftest():
    root = Path(__file__).parent.parent
    # the copies inside the package must be the same as the originals (scripts/build_cli.sh refreshes them)
    for f in (root / "examples").glob("*.json"):
        assert pontiac.example(f.stem) == json.loads(f.read_text()), f.name
    assert pontiac.guide() == (root / "docs" / "HEADLESS.md").read_text()
    assert "river_quick" in pontiac.examples()
    with pytest.raises(pontiac.SolverError):
        pontiac.example("no_such_spot")
    r = pontiac.selftest()
    assert r["ok"], r


FLOP_SPOT = {
    "players": ["SB", "BB"], "effective_stack_bb": 18, "pot_bb": 4, "board": "Ks7d2c",
    "ranges": {"SB": "AA,KK,77,AKs,KQs,KJs,QJs,JTs,T9s,98s,A5s,AKo,KQo", "BB": "QQ-88,22,KTs,K9s,QTs,J9s,T8s,97s,87s,A7s,KJo,KTo"},
    "bet_tree": {"flop": {"bet": [0.5], "raise": [2.5]}, "turn": {"bet": [0.66], "raise": [2.5]}, "river": {"bet": [0.66], "raise": [2.5]}, "allin_threshold": 0.67},
    "target_exploitability_pct": 0.1, "max_seconds": 120, "detail": "class",
}


def test_library_file_keeps_the_flop_and_solves_turns_again(tmp_path):
    whole, lib = tmp_path / "flop.pontiac", tmp_path / "flop.plib"
    r = pontiac.solve(FLOP_SPOT, save=whole, library=lib)
    assert r["library"]["saved_to"] == str(lib)
    # a fraction of a percent of the whole solve's size
    assert lib.stat().st_size < 60_000 and lib.stat().st_size * 200 < whole.stat().st_size
    head = pontiac.info(lib)
    assert head["format"] == 1 and head["names"] == ["BB", "SB"] and head["spot"]["board"] == "Ks7d2c"
    assert head["solve"]["exploitability_pct"] == r["exploitability_pct"]

    # every flop decision reads the same from the small file as from the whole solve
    todo, deals, seen = ["flop"], [], 0
    while todo:
        path = todo.pop()
        a = pontiac.query(whole, path, detail="combo")
        if a["kind"] == "terminal":
            continue
        b = pontiac.query(lib, path, detail="combo")
        assert b["kind"] == a["kind"] and b["source"] == "library file"
        if a["kind"] == "deal":
            assert sorted(a["next_paths"]) == sorted(b["next_paths"]) and len(b["cards"]) == len(b["next_paths"])
            deals.append((path, a["next_paths"]))
            continue
        seen += 1
        assert [x["name"] for x in a["actions"]] == [x["name"] for x in b["actions"]]
        if not a["reached"]:
            continue
        for x, y in zip(a["actions"], b["actions"]):
            assert abs(x["frequency"] - y["frequency"]) < 0.01, path
            todo.append(x["path"])
        assert abs(a["range_ev_bb"] - b["range_ev_bb"]) < 0.02 and abs(a["range_equity"] - b["range_equity"]) < 0.002, path
        for hand, x in a["by_combo"].items():
            if x["weight"] < 0.01:
                continue
            y = b["by_combo"][hand]
            assert abs(x["ev_bb"] - y["ev_bb"]) < 0.02 and abs(x["equity"] - y["equity"]) < 0.002, (path, hand)
            assert all(abs(x["freqs"][k] - y["freqs"][k]) < 0.01 for k in x["freqs"]), (path, hand)
    assert seen >= 4 and deals

    # the most common way to see a turn: a turn card is solved on the spot and agrees with the whole solve
    path, cards = max(deals, key=lambda d: pontiac.query(whole, d[1][0])["line_frequency"])
    turn = next(c for c in cards if c.endswith("=9h"))
    a = pontiac.query(whole, turn)
    kept = tmp_path / "turn.pontiac"
    b = pontiac.query(lib, turn, accuracy=0.05, save_turn=kept)
    t = b["turn_solve"]
    assert t["card"] == "9h" and t["exploitability_pct"] <= 0.05 and t["stopped_because"] == "target_reached"
    assert b["board"] == a["board"] and b["pot_bb"] == a["pot_bb"] and b["player"] == a["player"]
    assert [x["name"] for x in a["actions"]] == [x["name"] for x in b["actions"]]
    assert t["ev_difference_pct_of_pot"] < 1.0
    assert abs(a["range_ev_bb"] - b["range_ev_bb"]) < 0.01 * a["pot_bb"]
    for x, y in zip(a["actions"], b["actions"]):
        assert abs(x["frequency"] - y["frequency"]) < 0.08
    # the kept turn is an ordinary saved solve that starts on the turn
    again = pontiac.query(kept, "turn")
    assert again["board"] == b["board"] and freqs(again) == freqs(b)
    # further down the same turn: a river
    river = pontiac.query(lib, turn + "/BB_check/SB_check/river=2s", accuracy=0.05)
    assert river["street"] == "river" and river["kind"] == "decision" and river["pot_bb"] == a["pot_bb"]

    # a whole solve saved earlier packs to the same thing
    lib2 = tmp_path / "packed.plib"
    assert pontiac.pack(whole, lib2)["flop_nodes"] == r["library"]["flop_nodes"]
    assert freqs(pontiac.query(lib2, "flop/BB_check")) == freqs(pontiac.query(lib, "flop/BB_check"))


def test_library_file_errors_are_readable(tmp_path):
    with pytest.raises(pontiac.SolverError, match="flop spots"):
        pontiac.solve(SPOT, library=tmp_path / "x.plib")
    with pytest.raises(pontiac.SolverError, match="node_locks"):
        pontiac.solve({**FLOP_SPOT, "node_locks": [{"node": "flop", "action_freqs": {"check": 1.0}}]}, library=tmp_path / "x.plib")
    lib = tmp_path / "flop.plib"
    pontiac.solve({**FLOP_SPOT, "target_exploitability_pct": 2.0}, library=lib)
    with pytest.raises(pontiac.SolverError, match="cannot come here"):
        pontiac.query(lib, "flop/BB_check/SB_check/turn=Ks")
    bad = tmp_path / "cut.plib"
    bad.write_bytes(lib.read_bytes()[:-200])
    with pytest.raises(pontiac.SolverError, match="cut short or damaged"):
        pontiac.query(bad, "flop")


SWEEP_SPOT = {"players": ["BTN", "BB"], "effective_stack_bb": 20, "pot_bb": 6, "board": "Qh8c3h",
              "ranges": {"BTN": "TT+,AQs+,AKo,KQs", "BB": "99-66,AJs-ATs,KJs,QJs,JTs"},
              "bet_tree": {"flop": {"bet": [0.5], "raise": []}, "turn": {"bet": [0.75], "raise": []}, "river": {"bet": [0.75], "raise": []}, "allin_threshold": 0.67},
              "rake": 0, "target_exploitability_pct": 1.0, "max_seconds": 30}


def test_sweep_flop_lists():
    every = pontiac.sweep_flops("all")
    assert every["flops"] == 1755 and sum(x["weight"] for x in every["list"]) == 22100
    some = pontiac.sweep_flops(50)
    assert some["flops"] == 50 and len({x["flop"] for x in some["list"]}) == 50
    paired = sum(1 for x in some["list"] if x["texture"]["pairing"] == "paired") / 50
    assert 0.12 <= paired <= 0.22  # 17% of all flops are paired
    with pytest.raises(pontiac.SolverError):
        pontiac.sweep_flops("Qh8c")


def test_sweep_with_a_habit_solves_each_flop_twice(tmp_path):
    # the big blind folds too little: the button should gain from it on every flop
    spot = dict(SWEEP_SPOT, habits=[{"player": "BB", "effect": "fold_less", "strength": 0.6, "street": "all"}])
    out = tmp_path / "habit"
    r = pontiac.sweep(spot, flops=["KcTd2h", "8c7c5d"], out_dir=out)
    assert r["locked"] is True and r["flops"] == 2 and r["with_locks_failed"] == []
    for x in r["rows"]:
        w = x["with_locks"]
        assert w["locked_decisions"] > 0
        # both solves split the same pot
        assert abs(sum(p["ev_bb"] for p in w["players"].values()) - 6) < 0.05
        assert abs(sum(w["ev_change_bb"].values())) < 0.1
        assert abs(w["ev_change_bb"]["BTN"] - (w["players"]["BTN"]["ev_bb"] - x["players"]["BTN"]["ev_bb"])) < 0.002
        assert w["ev_change_bb"]["BTN"] > -0.05, "a player who can adjust does not lose to a habit"
    a = r["all_flops"]["with_locks"]
    assert a["flops"] == 2 and abs(a["ev_change_bb"]["BTN"] + a["ev_change_bb"]["BB"]) < 0.1
    assert abs(a["ev_change_bb"]["BTN"] - sum(x["with_locks"]["ev_change_bb"]["BTN"] for x in r["rows"]) / 2) < 0.002
    assert "with_locks" in r["by_kind_of_flop"]["suits"]["rainbow"]
    head = (out / "summary.csv").read_text().splitlines()[0]
    assert head.endswith("BB_ev_bb_with_locks,BTN_ev_bb_with_locks,BB_ev_change_bb,BTN_ev_change_bb")  # out of position first
    assert len((out / "summary.csv").read_text().splitlines()[1].split(",")) == len(head.split(","))
    # the library files are the normal solves, and a normal sweep in the same folder is a different spot
    assert (out / "KcTd2h.plib").is_file()
    with pytest.raises(pontiac.SolverError):
        pontiac.sweep(SWEEP_SPOT, flops=["KcTd2h"], out_dir=out)
    # a second sweep takes its flops from the first one's folder: same flops, same weights
    plain = pontiac.sweep(SWEEP_SPOT, flops=str(out), out_dir=tmp_path / "plain")
    assert [(x["flop"], x["weight"]) for x in plain["rows"]] == [(x["flop"], x["weight"]) for x in r["rows"]]
    assert plain["locked"] is False and "with_locks" not in plain["rows"][0] and "with_locks" not in plain["all_flops"]
    with pytest.raises(pontiac.SolverError):
        pontiac.sweep(SWEEP_SPOT, flops=str(tmp_path), out_dir=tmp_path / "none")


def test_sweep_solves_keeps_files_and_resumes(tmp_path):
    out = tmp_path / "study"
    r = pontiac.sweep(SWEEP_SPOT, flops=["KcTd2h", "8c7c5d"], out_dir=out)
    assert r["flops"] == 2 and r["solved_now"] == 2 and r["stopped_before_target"] == []
    rows = {x["flop"]: x for x in r["rows"]}
    assert rows["8c7c5d"]["texture"]["straights_possible"] == 2 and rows["KcTd2h"]["texture"]["suits"] == "rainbow"
    for x in rows.values():
        assert abs(sum(p["ev_bb"] for p in x["players"].values()) - 6) < 0.05
        assert abs(sum(p["equity"] for p in x["players"].values()) - 1) < 0.01
        assert abs(sum(x["first_to_act"]["actions"].values()) - 1) < 1e-3
    # the button holds the big pairs: far more of its range is far ahead on a dry king-high flop
    k = rows["KcTd2h"]["players"]
    assert k["BTN"]["share_at_75_equity_or_more"] > 0.5 > k["BB"]["share_at_75_equity_or_more"]
    assert r["all_flops"]["flops"] == 2 and (out / "summary.csv").read_text().count("\n") == 3
    # each flop is a library file that answers questions, and its numbers match the row
    q = pontiac.query(out / "KcTd2h.plib", "flop/BB_check")
    assert abs(1 - freqs(q)["check"] - rows["KcTd2h"]["after_a_check"]["bets"]) < 0.01
    # asking again solves only what is missing
    again = pontiac.sweep(SWEEP_SPOT, flops=["KcTd2h", "8c7c5d", "Qc5c4c"], out_dir=out)
    assert again["solved_now"] == 1 and again["kept_from_before"] == 2
    # a different spot must not be mixed into the same folder
    other = dict(SWEEP_SPOT, pot_bb=8)
    with pytest.raises(pontiac.SolverError):
        pontiac.sweep(other, flops=["KcTd2h"], out_dir=out)


def test_mcp_server_runs_a_small_study(tmp_path):
    """Drives `python -m pontiac mcp` the way an assistant's client does: one JSON message per line."""
    import os
    import subprocess
    import sys
    env = dict(os.environ, PONTIAC_WORK=str(tmp_path))
    p = subprocess.Popen([sys.executable, "-m", "pontiac", "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, env=env, cwd=Path(__file__).parent.parent)
    n = [0]

    def rpc(method, params=None):
        n[0] += 1
        p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": n[0], "method": method, "params": params or {}}) + "\n")
        p.stdin.flush()
        r = json.loads(p.stdout.readline())
        assert r["id"] == n[0] and "error" not in r, r
        return r["result"]

    def tool(name, **args):
        r = rpc("tools/call", {"name": name, "arguments": args})
        text = r["content"][0]["text"]
        return r["isError"], (json.loads(text) if text[:1] in "{[" else text)

    try:
        init = rpc("initialize", {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "test", "version": "0"}})
        assert init["protocolVersion"] == "2025-03-26" and init["serverInfo"]["name"] == "pontiac-solver"
        p.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")  # no answer expected
        names = {t["name"] for t in rpc("tools/list")["tools"]}
        assert {"guide", "solve_start", "sweep_start", "job_status", "sweep_summary", "query"} <= names
        assert len(rpc("prompts/list")["prompts"]) >= 3
        err, guide = tool("guide")
        assert not err and "Spot file" in guide
        err, started = tool("sweep_start", spot=SWEEP_SPOT, flops=["KcTd2h", "8c7c5d"], folder="study")
        assert not err
        for _ in range(12):
            err, st = tool("job_status", job=started["job"], wait_seconds=20)
            assert not err
            if not st["running"]:
                break
        assert not st["running"] and st["flops_finished"] == 2 and "error" not in st
        err, summary = tool("sweep_summary", folder="study")
        assert not err and len(summary["rows"]) == 2 and summary["all_flops"]["flops"] == 2
        err, q = tool("query", file="study/KcTd2h.plib", node="flop/BB_check", hand="AA")
        assert not err and q["player"] == "BTN"
        # mistakes come back as a message the assistant can act on, and names cannot leave the work folder
        err, msg = tool("query", file="../outside.plib", node="flop")
        assert err and "outside the work folder" in msg
        err, msg = tool("sweep_summary", folder="nothing-here")
        assert err
    finally:
        p.stdin.close()
        p.wait(timeout=20)


def test_each_action_is_priced_per_hand(tmp_path):
    save = tmp_path / "spot.pontiac"
    pontiac.solve(SPOT, save=save)
    q = pontiac.query(save, NODE, hand="Q9s")
    for row in [q["by_class"]["Q9s"], *q["by_combo"].values()]:
        ev, cost, fr = row["action_ev_bb"], row["action_cost_bb"], row["freqs"]
        assert set(ev) == set(cost) == set(fr)
        assert min(cost.values()) == 0 and all(c >= 0 for c in cost.values())
        assert abs(max(ev.values()) - ev[min(cost, key=cost.get)]) < 1e-9
        # the hand's value is its actions' values weighted by how often it takes each
        assert abs(sum(ev[a] * fr[a] for a in ev) - row["ev_bb"]) < 0.01
        # folding gives up everything the hand was worth; an action it takes often costs next to nothing
        assert cost["fold"] > 2 and cost[max(fr, key=fr.get)] < 0.1


def test_turn_export_and_labels(tmp_path):
    np = pytest.importorskip("numpy")
    spot = {"players": ["BB", "SB"], "oop": "BB", "board": "Ks8s3d", "pot_bb": 4, "effective_stack_bb": 18,
            "ranges": {"SB": "AA,KK,QQ,AKs,87s", "BB": "JJ,TT,99,AQs,76s"},
            "bet_tree": {s: {"bet": ["33%", "75%"] if s != "flop" else ["33%"], "raise": ["2.5x"]} for s in ("flop", "turn", "river")},
            "target_exploitability_pct": 0.3, "max_iterations": 300, "threads": 1}
    plain = pontiac.solve(spot)
    out = tmp_path / "ex"
    res = pontiac.solve(spot, export_turns=out, export_steps=[3, 10])
    info = res.pop("turn_export")
    # the export leaves the result as it would be without it
    drop = lambda r: {k: v for k, v in r.items() if k not in ("total_seconds", "runtime_seconds", "turn_export")}
    assert drop(res) == drop(plain)
    ex = pontiac.read_turn_export(out)
    kinds = ex.header["records_by_kind"]
    assert info["menu_matches"] and kinds["finished"] > 49 and kinds["step"] >= kinds["finished"] and kinds["step_average"] >= kinds["finished"]
    assert ex.weights.shape == ex.values.shape == ex.labels.shape == (len(ex), 2, 1326) and ex.start_weights.shape == (2, 1326)
    assert len(ex.hands) == 1326 and ex.hands[0] == "2d2c" and ex.hands[-1] == "AsAh"
    # the starting ranges: 3 pairs of 6 hands and two suited hands of 4, less the hands that hold a flop card
    assert int((ex.start_weights[1] > 0).sum()) == 6 + 3 + 6 + 3 + 3 and int((ex.start_weights[0] > 0).sum()) == 6 + 6 + 6 + 4 + 4
    fin = [r for r in ex.records if r["kind"] == "finished"]
    for r in fin:
        a, b = ex.range_values(r["n"])
        # the two players' range values add up to the pot at the turn start
        assert abs(a + b - r["pot_bb"]) < 1e-3 * r["pot_bb"], r["path"]
        card = r["board"][6:]
        held = [i for i, h in enumerate(ex.hands) if card in (h[:2], h[2:])]
        # a hand that holds the turn card is not there
        assert not ex.weights[r["n"]][:, held].any() and np.isnan(ex.values[r["n"]][:, held]).all()
        # a trusted hand is in the starting range and takes the line with at least 5% of its weight
        tr = ex.trusted(r["n"])
        assert (ex.weights[r["n"]][tr] >= 0.05 * ex.start_weights[tr] - 1e-9).all() and not tr[ex.start_weights == 0].any()
    # every way to reach the turn or end on the flop is counted once
    assert 0 < sum(r["line_reach"] for r in fin) <= 1 + 1e-6
    steps = [r for r in ex.records if r["kind"] == "step"]
    assert {r["step"] for r in steps} == {3, 10} and not any(r["has_values"] for r in steps)
    assert np.isnan(ex.values[steps[0]["n"]]).all() and np.isnan(ex.labels).all()
    # labelling: a few records solved as turn starts; stopping and starting again skips what is done
    first = pontiac.label_turns(out, kinds="step", jobs=1, limit=3)
    assert first["labelled"] == 3 and first["could_not_label"] == 0 and first["target_missed"] == 0 and first["floor"] == 0.002
    again = pontiac.label_turns(out, kinds="step", jobs=2, limit=2)
    assert again["already_labelled"] == 3 and again["labelled"] == 2
    fin_run = pontiac.label_turns(out, kinds="finished", jobs=2, limit=2, floor=0)
    assert fin_run["labelled"] == 2
    ex = pontiac.read_turn_export(out)
    done = [r for r in ex.records if r["labelled"]]
    assert len(done) == 7 and all(r["label"]["met"] for r in done)
    for r in done:
        a, b = ex.range_values(r["n"], labels=True)
        # exact without a floor. With one, each hand's value is against a range that also holds the floor's hands;
        # in these five-class ranges those are a good part of it, so the sum is only roughly the pot
        if r["label"]["floor"] == 0:
            assert abs(a + b - r["pot_bb"]) < 1e-3 * r["pot_bb"]
        else:
            assert 0.5 * r["pot_bb"] < a + b < 1.5 * r["pot_bb"]
        lab = ex.labels[r["n"]]
        card_ok = np.array([not any(c in (h[:2], h[2:]) for c in (r["board"][i:i + 2] for i in (0, 2, 4, 6))) for h in ex.hands])
        if r["label"]["floor"] > 0:
            # with the floor every hand that shares no card with the board has a value, in the range or not
            assert np.isfinite(lab[:, card_ok]).all() and np.isnan(lab[:, ~card_ok]).all()
        else:
            # without it only the hands of the range have one, and a finished record keeps its own values beside the label
            assert (np.isfinite(lab) == (ex.weights[r["n"]] > 0)).all() and np.isfinite(ex.values[r["n"]]).any()
    # a sampled export keeps the number asked for, in the stated shares, and the same seed gives the same records
    for name in ("s1", "s2"):
        pontiac.solve(spot, export_turns=tmp_path / name, export_steps=[3, 10], export_keep=20, export_seed=7)
    s1, s2 = pontiac.read_turn_export(tmp_path / "s1"), pontiac.read_turn_export(tmp_path / "s2")
    assert s1.header["records_by_kind"] == {"finished": 6, "step": 10, "step_average": 4} and s1.header["records_before_sampling"] == kinds
    assert [r["path"] for r in s1.records] == [r["path"] for r in s2.records] and (np.asarray(s1.weights) == np.asarray(s2.weights)).all()
    assert sorted(r["step"] for r in s1.records if r["kind"] == "step") == [3] * 5 + [10] * 5
    assert not (tmp_path / "s1" / "turns.all.tmp").exists() and (tmp_path / "s1" / "turns.bin").stat().st_size == 20 * 6 * 1326 * 4
    one = next(r for r in s1.records if r["kind"] == "finished")
    a, b = s1.range_values(one["n"])
    assert abs(a + b - one["pot_bb"]) < 1e-3 * one["pot_bb"] and 0 < one["pick_weight"] <= 1
    # a spot the export is not for is refused with the reason
    with pytest.raises(pontiac.SolverError, match="start on the flop"):
        pontiac.solve({**spot, "board": "Ks8s3d2c"}, export_turns=tmp_path / "no")
