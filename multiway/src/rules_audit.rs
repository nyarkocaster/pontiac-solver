//! Rules audit of the three-player bet tree: builds trees over a grid of pots, stacks and sizes,
//! walks every decision, and checks each action against the betting rules of no-limit hold'em.
#![cfg(test)]
use crate::game::{Action, Game, Kind};
use crate::study::{build_game, Spec3};
use std::collections::BTreeMap;

struct Walk<'a> { g: &'a Game, min_bet: f64, faults: BTreeMap<&'static str, (usize, String)>, decisions: usize }

impl Walk<'_> {
    fn fault(&mut self, kind: &'static str, what: String) {
        let e = self.faults.entry(kind).or_insert((0, String::new()));
        e.0 += 1; if e.1.is_empty() { e.1 = what; }
    }
    /// `inc`: the last bet or full raise on this street. `acted`: who has acted on this street.
    /// `locked`: players who had already matched the betting when a short all-in came in; they may
    /// call or fold but not raise until someone makes a full raise.
    fn go(&mut self, id: usize, inc: f64, acted: [bool; 3], locked: [bool; 3], path: &str) {
        let g = self.g; let n = &g.nodes[id];
        match n.kind {
            Kind::Chance => { for &c in &n.children { self.go(c, 0.0, [false; 3], [false; 3], &format!("{path} | card")); } return; }
            Kind::Decision => {}
            _ => return,
        }
        self.decisions += 1;
        let p = n.player; let inv = n.invested; let stacks = g.stacks;
        let maxinv = (0..3).filter(|&q| !n.folded[q]).map(|q| inv[q]).fold(0.0, f64::max);
        let owed = maxinv - inv[p];
        let cover = (0..3).filter(|&q| q != p && !n.folded[q]).map(|q| stacks[q]).fold(0.0, f64::max);
        let top = stacks[p].min(cover);
        let here = format!("{path} -> seat {p} with {:?} (in so far {inv:?}, stacks {stacks:?})", n.actions.iter().map(|a| a.label()).collect::<Vec<_>>());
        if n.folded[p] { self.fault("a folded player is asked to act", here.clone()); }
        if inv[p] >= stacks[p] - 1e-9 { self.fault("a player with no chips is asked to act", here.clone()); }
        let has = |a: &Action| n.actions.iter().any(|x| std::mem::discriminant(x) == std::mem::discriminant(a));
        if owed > 1e-9 {
            if !has(&Action::Fold) || !has(&Action::Call) { self.fault("no fold or no call when facing a bet", here.clone()); }
            if has(&Action::Check) { self.fault("check offered when facing a bet", here.clone()); }
        } else {
            if !has(&Action::Check) { self.fault("no check offered when nothing is owed", here.clone()); }
            if has(&Action::Fold) || has(&Action::Call) { self.fault("fold or call offered with nothing to call", here.clone()); }
        }
        let mut amounts: Vec<f64> = vec![];
        for a in &n.actions {
            match a {
                Action::Bet(t) => {
                    if owed > 1e-9 || maxinv > n.base + 1e-9 { self.fault("a bet offered when there is already a bet", here.clone()); }
                    if t - maxinv < self.min_bet - 1e-9 { self.fault("an opening bet below the minimum bet", here.clone()); }
                    if *t >= top - 1e-9 { self.fault("a bet of the whole stack not shown as all-in", here.clone()); }
                    amounts.push(*t);
                }
                Action::Raise(t) => {
                    if owed <= 1e-9 { self.fault("a raise offered with nothing to raise", here.clone()); }
                    if t - maxinv < inc.max(self.min_bet) - 1e-9 { self.fault("a raise smaller than the bet or raise before it", format!("{here}; least raise is by {}", inc.max(self.min_bet))); }
                    if *t >= top - 1e-9 { self.fault("a raise of the whole stack not shown as all-in", here.clone()); }
                    if locked[p] { self.fault("a raise offered to a player who had already matched, after a short all-in", here.clone()); }
                    amounts.push(*t);
                }
                Action::AllIn(t) => {
                    if (t - top).abs() > 1e-6 { self.fault("all-in is not the whole stack", here.clone()); }
                    if *t <= maxinv + 1e-9 { self.fault("an all-in that is only a call", here.clone()); }
                    if locked[p] && *t > maxinv + 1e-9 { self.fault("an all-in raise offered to a player who had already matched, after a short all-in", here.clone()); }
                    amounts.push(*t);
                }
                _ => {}
            }
        }
        let mut s = amounts.clone(); s.sort_by(|a, b| a.partial_cmp(b).unwrap()); s.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        if s.len() != amounts.len() { self.fault("the same amount offered twice", here.clone()); }
        for (k, a) in n.actions.iter().enumerate() {
            let (mut ninc, mut nacted, mut nlocked) = (inc, acted, locked);
            nacted[p] = true;
            if let Action::Bet(t) | Action::Raise(t) | Action::AllIn(t) = a {
                let by = t - maxinv;
                let full = by >= inc.max(self.min_bet).max(1.0) - 1e-9 || maxinv <= n.base + 1e-9 && !matches!(a, Action::AllIn(_));
                if full { ninc = by; nlocked = [false; 3]; }
                else { for q in 0..3 { if q != p && !n.folded[q] && acted[q] && (inv[q] - maxinv).abs() < 1e-9 { nlocked[q] = true; } } }
            }
            self.go(n.children[k], ninc, nacted, nlocked, &format!("{path} {}", a.label()));
        }
    }
}

#[test]
fn three_player_trees_follow_the_betting_rules() {
    let r = ["99-66,A9s-A7s,KTs+", "TT-77,AJs-ATs,KQs", "AA-TT,AKs-ATs,AKo"];
    let bb = 10.0;
    let mut faults: BTreeMap<&'static str, (usize, String)> = BTreeMap::new();
    let (mut trees, mut decisions) = (0usize, 0usize);
    for board in ["Kh9s6d4c2s", "Kh9s6d4c", "Kh9s6d"] {
        for pot in [15.0, 23.0, 30.0, 45.0, 100.0, 300.0] {
            for stacks in [[100.0, 100.0, 100.0], [189.0, 189.0, 189.0], [1000.0, 1000.0, 1000.0], [30.0, 100.0, 250.0], [250.0, 12.0, 100.0], [8.0, 60.0, 60.0], [100.0, 100.0, 35.0]] {
                // earlier streets grow fast with three players: fewer sizes and raises there
                let (bet_list, raise_cap): (&[&str], usize) = match board.len() { 10 => (&["33%", "33%, 75%", "20%", "50%, 125%"], 3), 8 => (&["33%", "20%, 75%"], 2), _ => (&["33%"], 2) };
                if board.len() == 6 && (pot == 45.0 || pot == 300.0) { continue; }
                for &bets in bet_list {
                    for (raises, mults) in [("60%", ""), ("25%", ""), ("100%", ""), ("", "2.5"), ("", "2, 3")] {
                        if board.len() < 10 && (raises == "100%" || mults == "2, 3") { continue; }
                        let s = Spec3 { min_bet: bb, ranges: [r[0].into(), r[1].into(), r[2].into()], board: board.into(), pot, stack: stacks[0], stacks: Some(stacks),
                            bet_sizes: bets.into(), raise_sizes: raises.into(), raise_mults: mults.into(), max_raises: raise_cap, allin_spr: 1.0, turn_cards: 1, river_cards: if board.len() == 10 { 0 } else { 1 }, ..Default::default() };
                        let g = match build_game(&s, false) { Ok(g) => g, Err(e) => panic!("{board} {pot} {stacks:?} {bets} {raises} {mults}: {e}") };
                        let mut w = Walk { g: &g, min_bet: bb, faults: BTreeMap::new(), decisions: 0 };
                        w.go(0, 0.0, [false; 3], [false; 3], &format!("{board} pot {pot} bets {bets} raises {raises}{mults}:"));
                        trees += 1; decisions += w.decisions;
                        for (k, v) in w.faults { let e = faults.entry(k).or_insert((0, v.1.clone())); e.0 += v.0; }
                    }
                }
            }
        }
    }
    // the same rules hold for sizes added by hand at single decisions: below the minimum, ordinary,
    // more than the stack, after a bet, after a short all-in, and on a later street
    for board in ["Kh9s6d4c2s", "Kh9s6d4c"] {
        for pot in [15.0, 30.0, 100.0] {
            for stacks in [[100.0, 100.0, 100.0], [1000.0, 1000.0, 1000.0], [30.0, 100.0, 250.0], [250.0, 12.0, 100.0], [8.0, 60.0, 60.0]] {
                for added in [vec!["+3"], vec!["+55", "+56", "+5000"], vec!["1+40", "1+41", "0-1+90"], vec!["0-0-1+1", "1-1+15", "1-2+70", "+200", "200+450", "200-1+20"], vec!["0-0-0+12", "0-0-0-0+33", "0-0-0-1+5"]] {
                    let s = Spec3 { min_bet: bb, ranges: [r[0].into(), r[1].into(), r[2].into()], board: board.into(), pot, stack: stacks[0], stacks: Some(stacks),
                        bet_sizes: "33%, 75%".into(), raise_sizes: "60%".into(), max_raises: 2, allin_spr: 1.0, turn_cards: 1, river_cards: if board.len() == 10 { 0 } else { 1 },
                        added_sizes: added.iter().map(|x| x.to_string()).collect(), ..Default::default() };
                    let g = match build_game(&s, false) { Ok(g) => g, Err(e) => panic!("{board} {pot} {stacks:?} added {added:?}: {e}") };
                    let mut w = Walk { g: &g, min_bet: bb, faults: BTreeMap::new(), decisions: 0 };
                    w.go(0, 0.0, [false; 3], [false; 3], &format!("{board} pot {pot} added {added:?}:"));
                    trees += 1; decisions += w.decisions;
                    for (k, v) in w.faults { let e = faults.entry(k).or_insert((0, v.1.clone())); e.0 += v.0; }
                }
            }
        }
    }
    println!("three-player rules audit: {trees} trees, {decisions} decisions walked");
    for (k, (n, eg)) in &faults { println!("  FAULT {k}: {n} times, e.g. {eg}"); }
    assert!(faults.is_empty(), "{} kinds of fault", faults.len());
}
