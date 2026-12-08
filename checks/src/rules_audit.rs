//! Rules audit of the two-player bet tree. Builds trees over a grid of pots, stacks, sizes and
//! starting streets, walks every node, and checks each action against the betting rules of
//! no-limit hold'em. Prints each kind of fault once with an example, and exits 1 if any is found.
use postflop_solver::*;
use std::collections::BTreeMap;

struct Walk { min_bet: i32, faults: BTreeMap<&'static str, (usize, String)>, nodes: usize }

impl Walk {
    fn fault(&mut self, kind: &'static str, tree: &ActionTree, what: String) {
        let e = self.faults.entry(kind).or_insert((0, String::new()));
        e.0 += 1;
        if e.1.is_empty() { e.1 = format!("{what} after {:?}", tree.history()); }
    }
    /// `street`: chips each player has put in on this street. `behind`: chips each still has.
    /// `inc`: the size of the last bet or full raise on this street. `closed`: the last
    /// aggression was an all-in, so only a call or a fold may follow.
    fn go(&mut self, tree: &mut ActionTree, player: usize, street: [i32; 2], behind: [i32; 2], inc: i32, closed: bool) {
        if tree.is_terminal_node() { return; }
        // a new card: the tree steps over the deal by itself, and the betting starts afresh
        let (player, street, inc, closed) = if tree.is_chance_node() { (0, [0, 0], 0, false) } else { (player, street, inc, closed) };
        self.nodes += 1;
        let opp = player ^ 1;
        let owed = street[opp] - street[player];
        let acts: Vec<Action> = tree.available_actions().to_vec();
        // everything this player can have in on this street, and what the other can match
        let all_in = street[player] + behind[player].min(behind[opp] + owed.max(0));
        if behind[player] <= 0 { self.fault("a player with no chips is asked to act", tree, format!("{acts:?}")); }
        let mut seen: Vec<i32> = vec![];
        for a in acts.iter().copied() {
            match a {
                Action::Fold => if owed <= 0 { self.fault("fold offered with nothing to call", tree, String::new()); },
                Action::Check => if owed != 0 { self.fault("check offered when facing a bet", tree, String::new()); },
                Action::Call => if owed <= 0 { self.fault("call offered with nothing to call", tree, String::new()); },
                Action::Bet(x) => {
                    if owed != 0 || street[opp] != 0 { self.fault("a bet offered when there is already a bet", tree, format!("bet {x}")); }
                    if x <= 0 { self.fault("a bet of nothing", tree, format!("bet {x}")); }
                    if x < self.min_bet { self.fault("an opening bet below the minimum bet", tree, format!("bet {x}, minimum {}", self.min_bet)); }
                    if x >= all_in { self.fault("a bet of the whole stack not shown as all-in", tree, format!("bet {x}, all-in is {all_in}")); }
                    seen.push(x);
                }
                Action::Raise(x) => {
                    if owed <= 0 { self.fault("a raise offered with nothing to raise", tree, format!("raise to {x}")); }
                    if closed { self.fault("a raise offered after an all-in", tree, format!("raise to {x}")); }
                    let least = street[opp] + inc.max(self.min_bet);
                    if x < least { self.fault("a raise smaller than the bet or raise before it", tree, format!("raise to {x}, least {least}")); }
                    if x >= all_in { self.fault("a raise of the whole stack not shown as all-in", tree, format!("raise to {x}, all-in is {all_in}")); }
                    seen.push(x);
                }
                Action::AllIn(x) => {
                    if closed && owed > 0 { self.fault("an all-in raise offered after an all-in", tree, format!("all-in {x}")); }
                    if x != all_in { self.fault("all-in is not the whole stack", tree, format!("all-in {x}, should be {all_in}")); }
                    if x <= street[opp] && owed > 0 { self.fault("an all-in that is only a call", tree, format!("all-in {x}")); }
                    seen.push(x);
                }
                _ => self.fault("an unexpected action", tree, format!("{a:?}")),
            }
        }
        let mut s = seen.clone(); s.sort_unstable(); s.dedup();
        if s.len() != seen.len() { self.fault("the same amount offered twice", tree, format!("{acts:?}")); }
        if owed > 0 && !acts.contains(&Action::Fold) { self.fault("no fold offered when facing a bet", tree, format!("{acts:?}")); }
        if owed > 0 && !acts.contains(&Action::Call) { self.fault("no call offered when facing a bet", tree, format!("{acts:?}")); }
        if owed == 0 && !acts.contains(&Action::Check) { self.fault("no check offered when nothing is owed", tree, format!("{acts:?}")); }
        for a in acts {
            let (mut st, mut bh, mut ninc, mut ncl) = (street, behind, inc, closed);
            match a {
                Action::Call => { let pay = owed.min(bh[player]); st[player] += pay; bh[player] -= pay; }
                Action::Bet(x) | Action::Raise(x) | Action::AllIn(x) => {
                    let pay = x - st[player]; bh[player] -= pay;
                    // a short all-in does not set a new raise size
                    let by = x - st[opp]; if by >= inc.max(1) || !matches!(a, Action::AllIn(_)) { ninc = by; }
                    st[player] = x; ncl = matches!(a, Action::AllIn(_));
                }
                _ => {}
            }
            tree.play(a).unwrap();
            self.go(tree, opp, st, bh, ninc, ncl);
            tree.undo().unwrap();
        }
    }
}

fn main() {
    let bb = 10; // chips per big blind, as the app uses for tournament spots
    let pots = [15, 20, 23, 25, 30, 45, 60, 100, 220, 400];
    let stacks = [3, 8, 15, 40, 100, 189, 250, 975, 2000];
    let bets = ["10%", "25%", "33%", "33%,75%", "50%,100%", "75%,150%", "33%,75%,a", "20%,e", "3c", "125%"];
    let raises = ["2.5x", "2x", "3x,a", "50%", "100%", "2x,4x", "a", ""];
    let mut total = Walk { min_bet: bb, faults: BTreeMap::new(), nodes: 0 };
    let (mut trees, mut refused) = (0usize, 0usize);
    for state in [BoardState::Flop, BoardState::Turn, BoardState::River] {
        for &pot in &pots { for &stack in &stacks { for b in bets { for r in raises {
            for (allin, donk) in [(1.5, None), (0.0, Some("50%")), (0.67, Some("25%"))] {
                let sizes = match BetSizeOptions::try_from((b, r)) { Ok(s) => s, Err(_) => { refused += 1; continue; } };
                let cfg = TreeConfig {
                    initial_state: state, starting_pot: pot, effective_stack: stack,
                    flop_bet_sizes: [sizes.clone(), sizes.clone()], turn_bet_sizes: [sizes.clone(), sizes.clone()], river_bet_sizes: [sizes.clone(), sizes.clone()],
                    turn_donk_sizes: donk.map(|d| DonkSizeOptions::try_from(d).unwrap()), river_donk_sizes: donk.map(|d| DonkSizeOptions::try_from(d).unwrap()),
                    add_allin_threshold: allin, force_allin_threshold: 0.15, merging_threshold: 0.1, ..Default::default()
                };
                let mut tree = match ActionTree::new_with_min_bet(cfg, bb) { Ok(t) => t, Err(_) => { refused += 1; continue; } };
                trees += 1;
                total.go(&mut tree, 0, [0, 0], [stack, stack], 0, false);
            }
        } } } }
    }
    println!("two-player rules audit: {trees} trees, {} decisions walked ({refused} size settings refused as unreadable)", total.nodes);
    // lines added by hand must meet the same rules
    let base = TreeConfig { initial_state: BoardState::Turn, starting_pot: 23, effective_stack: 189,
        turn_bet_sizes: [("75%", "2.5x").try_into().unwrap(), ("75%", "2.5x").try_into().unwrap()],
        river_bet_sizes: [("75%", "2.5x").try_into().unwrap(), ("75%", "2.5x").try_into().unwrap()], add_allin_threshold: 1.5, force_allin_threshold: 0.15, merging_threshold: 0.1, ..Default::default() };
    for (what, line, legal) in [
        ("a bet below the minimum bet", vec![Action::Bet(5)], false),
        ("a bet of exactly the minimum bet", vec![Action::Bet(10)], true),
        ("a raise smaller than the bet", vec![Action::Bet(17), Action::Raise(25)], false),
        ("a raise of exactly the bet", vec![Action::Bet(17), Action::Raise(34)], true),
        ("a bet larger than the stack", vec![Action::Bet(500)], false),
    ] {
        let mut t = ActionTree::new_with_min_bet(base.clone(), bb).unwrap();
        let r = t.add_line(&line);
        let (accepted, why) = match &r { Ok(()) => (true, String::new()), Err(e) => (false, e.clone()) };
        let ok = accepted == legal;
        println!("  adding a line with {what}: {} -> {}", if accepted { "accepted".to_string() } else { format!("refused ({why})") }, if ok { "as it should be" } else { "WRONG" });
        if !ok { total.faults.entry(if legal { "a legal added line is refused" } else { "an illegal added line is accepted" }).or_insert((0, what.to_string())).0 += 1; }
        if accepted && legal { let mut w = Walk { min_bet: bb, faults: BTreeMap::new(), nodes: 0 }; t.back_to_root(); w.go(&mut t, 0, [0, 0], [189, 189], 0, false); for (k, v) in w.faults { total.faults.entry(k).or_insert((0, v.1.clone())).0 += v.0; } }
    }
    if total.faults.is_empty() { println!("no faults"); return; }
    println!("FAULTS:");
    for (k, (n, eg)) in &total.faults { println!("  {k}: {n} times, e.g. {eg}"); }
    std::process::exit(1);
}
