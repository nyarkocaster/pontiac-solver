// Checks the trainer's dealing against the solve it deals from: hands come as often as the solve
// has them, the other player acts as the solve does, and what a hand wins on average is what the
// solve says it is worth.
#[path = "../../app/src-tauri/src/study_core.rs"]
mod study_core;
use study_core::*;

fn main() {
    let hands: u64 = std::env::args().nth(1).and_then(|x| x.parse().ok()).unwrap_or(40000);
    let spec = StudySpec {
        oop_range: "99-55,ATs-A5s,KJs-KTs,QJs-QTs,JTs,AJo,ATo,KQo,KJo".into(),
        ip_range: "22+,A2s+,A9o+,K8s+,KJo+,Q9s+,QJo,J9s+,T8s+,97s+,87s,76s".into(),
        board: "Ks7h2d".into(), pot: 50, stack: 475,
        oop_flop_bet: "33%".into(), ip_flop_bet: "33%".into(), turn_bet: "66%".into(), river_bet: "66%".into(),
        raise: "2.5x".into(), allin_threshold: 0.67, accuracy_pct: 0.3, max_iter: 1000, leaks: vec![], threads: 2, low_memory: false, freeze_rest: true, confidence: 1.0, icm: None, ..Default::default()
    };
    let prog = StudyProgress::default();
    let out = solve_inner(&spec, &prog).unwrap();
    let ev = out.summary.base_ev; let expl = out.summary.base_expl_pct;
    println!("solved: values {:?}, accuracy {:.2}% of the pot", ev, expl);
    let mut st = StudyState::default();
    st.install(out);
    let root = st.view(false, &[]).unwrap();
    let after_check = st.view(false, &[0]).unwrap();
    let mut fails = 0;
    for hero in 0..2usize {
        // the player follows the solve: picks each action as often as the solve does
        let (mut won, mut priced, mut loss_best, mut n_dec, mut ends) = (0.0f64, 0.0f64, 0.0f64, 0u64, [0u64; 4]);
        let mut first_actions = vec![0u64; 8]; let mut n_first = 0u64;
        let mut aces = 0u64;
        for k in 0..hands {
            let seed = 1000 + k * 7919 + hero as u64;
            let d = st.drill_deal(false, &[], hero, seed, "").unwrap();
            if d.hero_hand.starts_with('A') { aces += 1; }
            let mut hist: Vec<usize> = vec![]; let mut first = true;
            loop {
                let s = st.drill_step(false, &hist, hero, &d.hero_hand, &d.villain_hand, seed).unwrap();
                if hero == 1 && first { if let Some(e) = s.events.first() { first_actions[e.index] += 1; n_first += 1; } }
                if let Some(over) = &s.over {
                    let (me, you) = (s.bets[hero] as f64, s.bets[1 - hero] as f64);
                    let v = match (over.as_str(), s.result.as_str()) {
                        ("fold_hero", _) => { ends[0] += 1; -me }
                        ("fold_villain", _) => { ends[1] += 1; spec.pot as f64 + you }
                        ("showdown", "win") => { ends[2] += 1; spec.pot as f64 + you }
                        ("showdown", "lose") => { ends[2] += 1; -me }
                        ("showdown", _) => { ends[2] += 1; spec.pot as f64 / 2.0 }
                        _ => { ends[3] += 1; 0.0 }
                    };
                    won += v; break;
                }
                let p = s.price.unwrap();
                if first { priced += p.freqs.iter().zip(&p.evs).map(|(f, e)| f * e).sum::<f64>(); first = false; }
                // sample the solve's own mix
                let u = ((seed.wrapping_mul(6364136223846793005).wrapping_add(s.history.len() as u64 * 1442695040888963407)) >> 11) as f64 / (1u64 << 53) as f64;
                let mut x = u; let mut a = p.freqs.len() - 1;
                for (i, f) in p.freqs.iter().enumerate() { if x < *f { a = i; break; } x -= f; }
                loss_best += p.evs[p.best] - p.evs[a]; n_dec += 1;
                hist = s.history.clone(); hist.push(a);
            }
        }
        let n = hands as f64;
        let se = 0.25 * (spec.pot as f64 + spec.stack as f64) / n.sqrt();
        println!("player {hero}: won on average {:.2}, the solve says {:.2} (priced at the first decision {:.2}); one standard error about {:.2}", won / n, ev[hero], priced / n, se);
        println!("   ends: folded {}, other folded {}, showdown {}, unsolved {}; following the solve gives up {:.3} chips a decision", ends[0], ends[1], ends[2], ends[3], loss_best / n_dec as f64);
        if (won / n - ev[hero]).abs() > 4.0 * se { println!("   FAIL: winnings do not match the solve"); fails += 1; }
        if hero == 0 && (priced / n - ev[hero]).abs() > 0.02 * spec.pot as f64 { println!("   FAIL: prices do not match the solve"); fails += 1; }
        // an action the whole range takes under 1 time in 1,000 can still be sampled now and then
        if ends[3] as f64 > 0.001 * n { println!("   FAIL: following the solve reached unsolved lines too often"); fails += 1; }
        if hero == 1 {
            let got: Vec<f64> = (0..root.actions.len()).map(|i| first_actions[i] as f64 / n_first as f64).collect();
            println!("   the other player's first action: dealt {:?}, the solve {:?}", got.iter().map(|x| (x * 1000.0).round() / 10.0).collect::<Vec<_>>(), root.action_freqs.iter().map(|x| (x * 1000.0).round() / 10.0).collect::<Vec<_>>());
            for i in 0..root.actions.len() { if (got[i] - root.action_freqs[i]).abs() > 0.015 { println!("   FAIL: first action {i}"); fails += 1; } }
        }
        let _ = (&after_check, aces);
    }
    // a hand taken down a line the solve never takes with it is still priced, with finite numbers
    let mut odd = 0; let mut stopped = 0; let mut seen = 0;
    for k in 0..3000u64 {
        let seed = 77 + k * 31;
        let d = st.drill_deal(false, &[], 0, seed, "").unwrap();
        let mut hist: Vec<usize> = vec![];
        for _ in 0..12 {
            let s = st.drill_step(false, &hist, 0, &d.hero_hand, &d.villain_hand, seed).unwrap();
            if s.over.as_deref() == Some("unsolved") { stopped += 1; }
            if s.over.is_some() { break; }
            let p = s.price.unwrap(); seen += 1;
            if p.evs.iter().any(|x| !x.is_finite() || x.abs() > 4.0 * (spec.pot + 2 * spec.stack) as f64) { odd += 1; }
            // the action the solve likes least, never a fold
            let a = (0..p.freqs.len()).filter(|&i| p.actions[i] != "Fold").min_by(|&x, &y| p.freqs[x].partial_cmp(&p.freqs[y]).unwrap()).unwrap();
            hist = s.history.clone(); hist.push(a);
        }
    }
    println!("always the least-used action: {seen} decisions priced, {odd} with numbers that cannot be right, {stopped} hands stopped as unsolved");
    if odd > 0 { fails += 1; }
    // Is a hand priced soundly after it has left the solve's own path? An action's value includes how the
    // solve then plays the hand. If the solve had no real strategy for a hand it never brings down a line,
    // that later play would be poor and the action would look worse than it is. Measured here: at decisions
    // reached with a hand the solve never has there, how much the solve's own mix for that hand gives up
    // against that hand's best action, next to the same figure for hands the solve does bring there.
    let (mut off, mut on): (Vec<f64>, Vec<f64>) = (vec![], vec![]);
    for hero in 0..2usize {
        for k in 0..4000u64 {
            let seed = 500_000 + k * 104_729 + hero as u64;
            let d = st.drill_deal(false, &[], hero, seed, "").unwrap();
            let mut hist: Vec<usize> = vec![];
            for depth in 0..12 {
                let s = st.drill_step(false, &hist, hero, &d.hero_hand, &d.villain_hand, seed).unwrap();
                if s.over.is_some() { break; }
                let p = s.price.unwrap();
                let own: f64 = p.freqs.iter().zip(&p.evs).map(|(f, e)| f * e).sum();
                let gap = (p.evs[p.best] - own) / s.pot as f64;
                if depth > 0 { if p.hand_weight < 1e-4 { off.push(gap); } else if p.hand_weight > 0.01 { on.push(gap); } }
                // an action the range takes often enough for the line to be solved, but this hand takes least
                let range = st.view(false, &s.history).unwrap().action_freqs;
                let a = (0..p.freqs.len()).filter(|&i| p.actions[i] != "Fold" && range[i] >= 0.05).min_by(|&x, &y| p.freqs[x].partial_cmp(&p.freqs[y]).unwrap());
                let Some(a) = a else { break };
                hist = s.history.clone(); hist.push(a);
            }
        }
    }
    let stat = |v: &mut Vec<f64>| { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); let n = v.len().max(1); (v.len(), v.iter().sum::<f64>() / n as f64 * 100.0, v[(n * 95 / 100).min(n - 1)] * 100.0, v[n - 1] * 100.0) };
    if off.is_empty() || on.is_empty() { println!("off-path check: no decisions found"); fails += 1; }
    else {
        let (a, b) = (stat(&mut off), stat(&mut on));
        println!("the solve's own mix against the hand's best action, in percent of the pot (decisions, mean, 95 in 100 under, worst):");
        println!("   hands the solve never has there: {} decisions, {:.2}, {:.2}, {:.2}", a.0, a.1, a.2, a.3);
        println!("   hands the solve does have there: {} decisions, {:.2}, {:.2}, {:.2}", b.0, b.1, b.2, b.3);
        if a.1 > 1.0 { println!("   FAIL: hands off the solve's path are played poorly later, so unusual plays are overpriced"); fails += 1; }
    }
    // A prize-money solve with bounties: a hand's result is a prize value, not chips, so winnings cannot be
    // counted from the pot. What can be checked is that the prices the trainer shows average to the solve's
    // own value for each seat, in the solve's units.
    {
        let spec = StudySpec {
            oop_range: "99-55,ATs-A5s,KJs-KTs,QJs-QTs,JTs,AJo,ATo,KQo,KJo".into(),
            ip_range: "22+,A2s+,A9o+,K8s+,KJo+,Q9s+,QJo,J9s+,T8s+,97s+,87s,76s".into(),
            board: "Ks7h2d9c3s".into(), pot: 600, stack: 1200,
            oop_flop_bet: "33%".into(), ip_flop_bet: "33%".into(), turn_bet: "66%".into(), river_bet: "66%,a".into(),
            raise: "2.5x".into(), allin_threshold: 0.67, accuracy_pct: 0.1, max_iter: 2000, leaks: vec![], threads: 2, low_memory: false, freeze_rest: true, confidence: 1.0,
            icm: Some(IcmSpec { payouts: vec![50.0, 30.0, 20.0], oop_stack: 1200.0, ip_stack: 3000.0, others: vec![2000.0], bounties: vec![8.0, 8.0], bounty_paid_pct: Some(50.0), bounty_added_pct: None }),
            ..Default::default()
        };
        let out = solve_inner(&spec, &StudyProgress::default()).unwrap();
        let ev = out.summary.base_ev; let k = out.summary.icm.as_ref().map(|i| i.pct_per_chip).unwrap_or(0.0);
        let mut st = StudyState::default(); st.install(out);
        for hero in 0..2usize {
            let (mut priced, mut n) = (0.0f64, 0u64);
            for i in 0..6000u64 {
                let seed = 9_000_000 + i * 7919 + hero as u64;
                let d = st.drill_deal(false, &[], hero, seed, "").unwrap();
                let s = st.drill_step(false, &[], hero, &d.hero_hand, &d.villain_hand, seed).unwrap();
                // a hand that ends before the player acts (the other player cannot fold first on the river) does not happen here
                let Some(p) = s.price else { continue };
                priced += p.freqs.iter().zip(&p.evs).map(|(f, e)| f * e).sum::<f64>(); n += 1;
            }
            let mean = priced / n.max(1) as f64;
            println!("prize money with bounties, player {hero}: prices average {:.1}, the solve says {:.1} (one chip is {:.4}% of the prize pool)", mean, ev[hero], k);
            // the in-position player's first decision comes after the other has acted, which leaves out no hands on the river
            if (mean - ev[hero]).abs() > 0.03 * spec.pot as f64 { println!("   FAIL: prices do not match the solve"); fails += 1; }
        }
        if !(k > 0.0) { println!("   FAIL: no prize value for a chip"); fails += 1; }
    }
    println!("{}", if fails == 0 { "ALL PASS" } else { "FAILED" });
    if fails > 0 { std::process::exit(1); }
}
