// The trainer for three players: hands dealt through a finished three-player solve. The player
// holds one seat; the other two play as the solve does with the hands they hold; every action
// open to the player is priced for the exact hand held.
use crate::cards::card_str;
use crate::game::{Action, Game, Kind, Mode};
use crate::study::parse_hand;
use serde::Serialize;

#[derive(Serialize, Clone, Debug, Default)]
pub struct Deal3 { pub hands: [String; 3] }

#[derive(Serialize, Clone, Debug, Default)]
pub struct Event3 { pub kind: String, pub who: usize, pub label: String, pub amount: f64, pub card: String, pub index: usize }

#[derive(Serialize, Clone, Debug, Default)]
pub struct Price3 {
    pub actions: Vec<String>,
    /// bets and raises: the player's total on this street after the action (0 for the others)
    pub amounts: Vec<f64>,
    pub freqs: Vec<f64>,
    pub evs: Vec<f64>,
    pub best: usize,
    /// the share of this hand's starting weight that the solve still has here
    pub hand_weight: f64,
    /// the share of the player's whole range that the solve brings here
    pub reach: f64,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Step3 {
    pub history: Vec<usize>,
    pub events: Vec<Event3>,
    pub board: Vec<String>,
    pub street: String,
    pub pot: f64,
    /// chips each player has put in since the start of the spot
    pub bets: [f64; 3],
    /// chips each player had behind at the start of the spot
    pub stacks: [f64; 3],
    pub folded: [bool; 3],
    /// the largest amount in when the street on screen began
    pub street_base: f64,
    pub price: Option<Price3>,
    /// "fold_hero", "fold_others", "showdown" or "unsolved" when the hand is over for the player
    pub over: Option<String>,
    /// showdown: the players still in with the best hand
    pub winners: Vec<usize>,
    pub note: String,
}

fn rng(seed: u64, salt: u64) -> f64 {
    let mut z = seed.wrapping_add(salt.wrapping_mul(0x9E3779B97F4A7C15)).wrapping_add(0x9E3779B97F4A7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
    ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}
fn pick(weights: &[f64], u: f64) -> Option<usize> {
    let total: f64 = weights.iter().sum();
    if !(total > 0.0) { return None; }
    let mut x = u * total; let mut last = None;
    for (i, &w) in weights.iter().enumerate() {
        if w <= 0.0 { continue; }
        last = Some(i);
        if x < w { return Some(i); }
        x -= w;
    }
    last
}
fn name(c: (u8, u8)) -> String {
    let (hi, lo) = if c.0 / 4 >= c.1 / 4 { (c.0, c.1) } else { (c.1, c.0) };
    format!("{}{}", card_str(hi), card_str(lo))
}
fn clash(a: (u8, u8), b: (u8, u8)) -> bool { a.0 == b.0 || a.0 == b.1 || a.1 == b.0 || a.1 == b.1 }
fn amount(a: &Action) -> f64 { match a { Action::Bet(x) | Action::Raise(x) | Action::AllIn(x) => *x, _ => 0.0 } }

/// The value of the best five cards out of seven: higher wins.
pub fn seven_card_value(cards: &[u8]) -> u32 {
    let mut ranks = [0u8; 13]; let mut suits = [0u8; 4];
    for &c in cards { ranks[(c / 4) as usize] += 1; suits[(c % 4) as usize] += 1; }
    let straight_top = |has: &dyn Fn(usize) -> bool| -> Option<u32> {
        for top in (4..13).rev() { if (0..5).all(|k| has(top - k)) { return Some(top as u32); } }
        if has(12) && (0..4).all(|k| has(k)) { return Some(3); }
        None
    };
    let pack = |cat: u32, v: &[u32]| -> u32 { let mut x = cat; for i in 0..5 { x = x * 13 + v.get(i).copied().unwrap_or(0); } x };
    let flush = (0..4).find(|&s| suits[s] >= 5);
    if let Some(s) = flush {
        let has = |r: usize| cards.iter().any(|&c| (c % 4) as usize == s && (c / 4) as usize == r);
        if let Some(t) = straight_top(&has) { return pack(8, &[t]); }
    }
    let by = |n: u8| -> Vec<u32> { (0..13).rev().filter(|&r| ranks[r] == n).map(|r| r as u32).collect() };
    let (four, three, two) = (by(4), by(3), by(2));
    let rest = |skip: &[u32], n: usize| -> Vec<u32> { (0..13u32).rev().filter(|r| ranks[*r as usize] > 0 && !skip.contains(r)).take(n).collect() };
    if let Some(&q) = four.first() { let mut v = vec![q]; v.extend(rest(&[q], 1)); return pack(7, &v); }
    if !three.is_empty() && (three.len() > 1 || !two.is_empty()) {
        let p = if three.len() > 1 { three[1].max(two.first().copied().unwrap_or(0)) } else { two[0] };
        return pack(6, &[three[0], p]);
    }
    if let Some(s) = flush {
        let v: Vec<u32> = (0..13u32).rev().filter(|&r| cards.iter().any(|&c| (c % 4) as usize == s && (c / 4) as u32 == r)).take(5).collect();
        return pack(5, &v);
    }
    if let Some(t) = straight_top(&|r| ranks[r] > 0) { return pack(4, &[t]); }
    if let Some(&t) = three.first() { let mut v = vec![t]; v.extend(rest(&[t], 2)); return pack(3, &v); }
    if two.len() >= 2 { let mut v = vec![two[0], two[1]]; v.extend(rest(&[two[0], two[1]], 1)); return pack(2, &v); }
    if let Some(&p) = two.first() { let mut v = vec![p]; v.extend(rest(&[p], 3)); return pack(1, &v); }
    pack(0, &rest(&[], 5))
}

/// Follows a line from the start of the solve: the node it ends at, each player's range there, and
/// whether the player `hero` took an action on the way that the solve takes with almost no hand.
struct At { id: usize, r: [Vec<f32>; 3], board: Vec<u8>, never: bool }
fn follow(game: &Game, history: &[usize], hero: usize) -> Result<At, String> {
    let mut at = At { id: 0, r: game.cfg.ranges.clone(), board: game.cfg.board.clone(), never: false };
    for &a in history {
        let node = &game.nodes[at.id];
        match node.kind {
            Kind::FoldEnd | Kind::Showdown => return Err("The line goes on after the hand has ended.".into()),
            Kind::Chance => {
                let n = node.cards.iter().position(|&c| c as usize == a).ok_or("That card was not dealt in this solve.")?;
                at.r = game.without_card([&at.r[0], &at.r[1], &at.r[2]], a as u8);
                at.board.push(a as u8); at.id = node.children[n];
            }
            _ => {
                if a >= node.actions.len() { return Err("The line names an action the solve does not have.".into()); }
                let p = node.player; let nh = game.hands[p].len();
                let s = game.avg_strategy(at.id);
                let before: f64 = game.hands[p].iter().map(|&h| at.r[p][h as usize] as f64).sum();
                for (i, &h) in game.hands[p].iter().enumerate() { at.r[p][h as usize] *= s[a * nh + i]; }
                let after: f64 = game.hands[p].iter().map(|&h| at.r[p][h as usize] as f64).sum();
                if p == hero && !(after >= before * 1e-3) { at.never = true; }
                at.id = node.children[a];
            }
        }
    }
    Ok(at)
}
fn slot(game: &Game, p: usize, key: (u8, u8)) -> Option<usize> {
    game.hands[p].iter().position(|&h| { let c = game.deck.cards[h as usize]; c == key || c == (key.1, key.0) })
}

/// Deals the three players a hand each at the decision `start`, as often as the solve has that
/// deal there. `fixed`: the player's own hand when it is chosen and not dealt ("" to deal one).
pub fn deal3(game: &Game, start: &[usize], hero: usize, seed: u64, fixed: &str) -> Result<Deal3, String> {
    if hero > 2 { return Err("no such player".into()); }
    let at = follow(game, start, hero)?;
    let node = &game.nodes[at.id];
    if matches!(node.kind, Kind::FoldEnd | Kind::Showdown | Kind::Chance) { return Err("Practice starts at a decision, not at a card or at the end of a hand.".into()); }
    if node.folded[hero] { return Err("That player has folded by this point.".into()); }
    let (a, b) = ((hero + 1) % 3, (hero + 2) % 3);
    let cards = |p: usize, i: usize| game.deck.cards[game.hands[p][i] as usize];
    let w = |p: usize, i: usize| at.r[p][game.hands[p][i] as usize].max(0.0) as f64;
    // a folded player still holds two cards; they are dealt from the range the player folded with,
    // which is what `r` holds for a player who has left
    let z = game.reach_sum(hero, &at.r[a], &at.r[b]);
    let k = if fixed.trim().is_empty() {
        let wh: Vec<f64> = (0..game.hands[hero].len()).map(|i| w(hero, i) * z[i].max(0.0)).collect();
        pick(&wh, rng(seed, 1)).ok_or("The solve never gets to this decision, so there are no hands to deal here.")?
    } else {
        let key = parse_hand(fixed)?;
        if at.board.contains(&key.0) || at.board.contains(&key.1) { return Err("That hand uses a card that is on the board.".into()); }
        let k = slot(game, hero, key).ok_or("That hand is not in the range the solve gives this player.")?;
        if !(z[k] > 0.0) { return Err("The other players' ranges leave no hands that can be held alongside that one here.".into()); }
        k
    };
    let hc = cards(hero, k);
    let nb = game.hands[b].len();
    let wa: Vec<f64> = (0..game.hands[a].len()).map(|i| {
        let ca = cards(a, i);
        if clash(ca, hc) || w(a, i) <= 0.0 { return 0.0; }
        let free: f64 = (0..nb).map(|j| { let cb = cards(b, j); if clash(cb, hc) || clash(cb, ca) { 0.0 } else { w(b, j) } }).sum();
        w(a, i) * free
    }).collect();
    let i = pick(&wa, rng(seed, 2)).ok_or("The other players have no hands left to hold here.")?;
    let ca = cards(a, i);
    let wb: Vec<f64> = (0..nb).map(|j| { let cb = cards(b, j); if clash(cb, hc) || clash(cb, ca) { 0.0 } else { w(b, j) } }).collect();
    let j = pick(&wb, rng(seed, 3)).ok_or("The other players have no hands left to hold here.")?;
    let mut hands: [String; 3] = Default::default();
    hands[hero] = name(hc); hands[a] = name(ca); hands[b] = name(cards(b, j));
    Ok(Deal3 { hands })
}

fn price_at(game: &Game, at: &At, hero: usize, key: (u8, u8)) -> Result<Price3, String> {
    let node = &game.nodes[at.id];
    let k = slot(game, hero, key).ok_or("This hand is not in the range the solve gives this player.")?;
    let nh = game.hands[hero].len(); let na = node.actions.len();
    let s = game.avg_strategy(at.id);
    let z = game.reach_sum(hero, &at.r[(hero + 1) % 3], &at.r[(hero + 2) % 3]);
    if !(z[k] > 0.0) { return Err("The other players' ranges leave no hands that can be held alongside this one here, so it cannot be priced.".into()); }
    // An action's worth is the hand's value just after it, with the hand played as well as it can be from
    // there on against the other players' strategies. The solve's own later play cannot be used for this:
    // for a hand it never brings down a line it has no strategy worth the name, and pricing the action as
    // if the hand were then played at random would make every unusual play look far worse than it is.
    let evs: Vec<f64> = (0..na).map(|a| {
        let cfv = game.walk(node.children[a], hero, [&at.r[0], &at.r[1], &at.r[2]], Mode::BestResponse);
        cfv[k] as f64 / z[k] + node.invested[hero]
    }).collect();
    if evs.iter().any(|x| !x.is_finite()) { return Err("The solve has no value for this hand here.".into()); }
    let best = (0..na).max_by(|&a, &b| evs[a].partial_cmp(&evs[b]).unwrap_or(std::cmp::Ordering::Equal)).unwrap_or(0);
    let h = game.hands[hero][k] as usize;
    let start: f64 = game.hands[hero].iter().map(|&x| game.cfg.ranges[hero][x as usize] as f64).sum();
    let here: f64 = game.hands[hero].iter().map(|&x| at.r[hero][x as usize] as f64).sum();
    Ok(Price3 {
        actions: node.actions.iter().map(|a| a.label()).collect(), amounts: node.actions.iter().map(|a| (amount(a) - node.base).max(0.0)).collect(),
        freqs: (0..na).map(|a| s[a * nh + k] as f64).collect(), evs, best,
        hand_weight: if game.cfg.ranges[hero][h] > 0.0 { (at.r[hero][h] / game.cfg.ranges[hero][h]) as f64 } else { 0.0 },
        reach: if start > 0.0 { here / start } else { 0.0 },
    })
}

/// What each action is worth for `hand` at the decision `history` leads to (for the player to act there).
pub fn price3(game: &Game, history: &[usize], hand: &str) -> Result<Price3, String> {
    let key = parse_hand(hand)?;
    let at = follow(game, history, 3)?;
    let node = &game.nodes[at.id];
    if matches!(node.kind, Kind::FoldEnd | Kind::Showdown | Kind::Chance) { return Err("There is no decision here.".into()); }
    price_at(game, &at, node.player, key)
}

/// Plays the solve on from `history` until it is `hero`'s turn or the hand ends.
pub fn step3(game: &Game, history: &[usize], hero: usize, hands: &[String; 3], seed: u64) -> Result<Step3, String> {
    if hero > 2 { return Err("no such player".into()); }
    let keys = [parse_hand(&hands[0])?, parse_hand(&hands[1])?, parse_hand(&hands[2])?];
    let held: Vec<u8> = keys.iter().flat_map(|k| [k.0, k.1]).collect();
    let mut at = follow(game, history, hero)?;
    let mut out = Step3::default();
    let mut hist = history.to_vec();
    let stack = game.cfg.stack;
    out.stacks = game.cfg.extra.stacks.unwrap_or([stack; 3]);
    loop {
        let node = &game.nodes[at.id];
        out.bets = node.invested; out.folded = node.folded; out.street_base = node.base;
        out.pot = game.cfg.pot + node.invested.iter().sum::<f64>();
        out.board = at.board.iter().map(|&c| card_str(c)).collect();
        out.street = match at.board.len() { 3 => "flop", 4 => "turn", _ => "river" }.into();
        if node.folded[hero] && !matches!(node.kind, Kind::FoldEnd | Kind::Showdown) { out.over = Some("fold_hero".into()); break; }
        match node.kind {
            Kind::FoldEnd => { out.over = Some(if node.folded[hero] { "fold_hero" } else { "fold_others" }.into()); out.winners = vec![node.player]; break; }
            Kind::Showdown => {
                // all the chips can go in before the river: the rest of the board is dealt here
                let mut full = at.board.clone(); let mut n = 0u64;
                while full.len() < 5 {
                    let free: Vec<u8> = (0..52u8).filter(|c| !full.contains(c) && !held.contains(c)).collect();
                    let c = free[(rng(seed, 900 + n + hist.len() as u64) * free.len() as f64) as usize % free.len()];
                    n += 1; full.push(c);
                    out.events.push(Event3 { kind: "card".into(), card: card_str(c), index: c as usize, ..Default::default() });
                }
                out.board = full.iter().map(|&c| card_str(c)).collect();
                let val = |p: usize| { let mut c = full.clone(); c.push(keys[p].0); c.push(keys[p].1); seven_card_value(&c) };
                let live: Vec<usize> = (0..3).filter(|&p| !node.folded[p]).collect();
                let top = live.iter().map(|&p| val(p)).max().unwrap_or(0);
                out.winners = live.into_iter().filter(|&p| val(p) == top).collect();
                out.over = Some(if node.folded[hero] { "fold_hero" } else { "showdown" }.into());
                break;
            }
            Kind::Chance => {
                let free: Vec<u8> = node.cards.iter().copied().filter(|c| !held.contains(c)).collect();
                if free.is_empty() { return Err("No card is left to deal.".into()); }
                let c = free[(rng(seed, 500 + hist.len() as u64) * free.len() as f64) as usize % free.len()];
                let n = node.cards.iter().position(|&x| x == c).unwrap();
                out.events.push(Event3 { kind: "card".into(), card: card_str(c), index: c as usize, ..Default::default() });
                at.r = game.without_card([&at.r[0], &at.r[1], &at.r[2]], c);
                at.board.push(c); hist.push(c as usize); at.id = node.children[n];
            }
            _ => {
                if at.never {
                    out.over = Some("unsolved".into());
                    out.note = "The solve takes that action with fewer than 1 hand in 1,000 here, so it has not worked out what should happen after it. The hand stops here.".into();
                    break;
                }
                let p = node.player;
                if p == hero { out.price = Some(price_at(game, &at, hero, keys[hero])?); break; }
                let k = slot(game, p, keys[p]).ok_or("Another player's hand is not in its range.")?;
                let nh = game.hands[p].len();
                let s = game.avg_strategy(at.id);
                let w: Vec<f64> = (0..node.actions.len()).map(|a| s[a * nh + k].max(0.0) as f64).collect();
                let a = pick(&w, rng(seed, 100 + hist.len() as u64)).unwrap_or(0);
                out.events.push(Event3 { kind: "action".into(), who: p, label: node.actions[a].label(), amount: (amount(&node.actions[a]) - node.base).max(0.0), index: a, ..Default::default() });
                for (i, &h) in game.hands[p].iter().enumerate() { at.r[p][h as usize] *= s[a * nh + i]; }
                hist.push(a); at.id = node.children[a];
            }
        }
    }
    out.history = hist;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::study::{solve3, Progress3, Spec3};

    /// Thousands of hands dealt through a river solve, every player following the solve: what each
    /// seat takes out of the pot on average is what the solve says the seat is worth, and the
    /// prices at a seat's first decision average to the same number.
    #[test]
    fn dealt_hands_win_what_the_solve_says() {
        let spec = Spec3 {
            ranges: ["99-22,A9s-A2s,KTs+,QTs+,ATo+,KQo".into(), "TT-22,AJs-A2s,KTs+,QJs,AQo+".into(), "AA-22,AKs-A2s,K9s+,QTs+,AKo-ATo,KJo+".into()],
            board: "Kh9s6d4c2s".into(), pot: 30.0, stack: 60.0, bet_sizes: "66%".into(), raise_sizes: "60%".into(), max_raises: 1, allin_spr: 1.0, threads: 1,
            accuracy_pct: 0.0, max_iter: 400, ..Default::default()
        };
        let st = solve3(&spec, &Progress3::default()).unwrap();
        let game = st.base.as_ref().unwrap();
        let want = st.summary.as_ref().unwrap().base_ev;
        let n = 6000u64;
        for hero in 0..3usize {
            let (mut sum, mut sq, mut priced, mut np, mut stopped) = (0.0f64, 0.0f64, 0.0f64, 0u64, 0u64);
            for k in 0..n {
                let seed = 31 + k * 7919 + hero as u64 * 13;
                let d = deal3(game, &[], hero, seed, "").unwrap();
                let keys = [parse_hand(&d.hands[0]).unwrap(), parse_hand(&d.hands[1]).unwrap(), parse_hand(&d.hands[2]).unwrap()];
                assert!(!clash(keys[0], keys[1]) && !clash(keys[0], keys[2]) && !clash(keys[1], keys[2]));
                let mut hist: Vec<usize> = vec![]; let mut first = true;
                let mut end;
                loop {
                    let s = step3(game, &hist, hero, &d.hands, seed).unwrap();
                    end = s.history.clone();
                    if let Some(o) = &s.over { if o == "unsolved" { stopped += 1; } break; }
                    let p = s.price.unwrap();
                    if first { priced += p.freqs.iter().zip(&p.evs).map(|(f, e)| f * e).sum::<f64>(); np += 1; first = false; }
                    let a = pick(&p.freqs, rng(seed, 7000 + s.history.len() as u64)).unwrap();
                    hist = s.history.clone(); hist.push(a);
                }
                // after the player has folded the others still play the hand out; what the player gets is settled
                let mut at = follow(game, &end, 3).unwrap();
                let mut guard = 0;
                while !matches!(game.nodes[at.id].kind, Kind::FoldEnd | Kind::Showdown) {
                    let node = &game.nodes[at.id]; guard += 1; assert!(guard < 20);
                    assert!(node.folded[hero], "the hand stopped while the player was still in");
                    let pl = node.player; let kk = slot(game, pl, keys[pl]).unwrap(); let nh = game.hands[pl].len();
                    let sv = game.avg_strategy(at.id);
                    let w: Vec<f64> = (0..node.actions.len()).map(|a| sv[a * nh + kk] as f64).collect();
                    let a = pick(&w, rng(seed, 8000 + guard)).unwrap();
                    end.push(a); at = follow(game, &end, 3).unwrap();
                }
                let node = &game.nodes[at.id];
                let val = |p: usize| { let mut c = at.board.clone(); c.push(keys[p].0); c.push(keys[p].1); seven_card_value(&c) };
                let mut got = -node.invested[hero];
                for (chips, who) in &node.pots {
                    let live: Vec<usize> = (0..3).filter(|&p| who[p]).collect();
                    let top = live.iter().map(|&p| val(p)).max().unwrap();
                    let winners: Vec<usize> = live.into_iter().filter(|&p| val(p) == top).collect();
                    if winners.contains(&hero) { got += chips / winners.len() as f64; }
                }
                sum += got; sq += got * got;
            }
            let mean = sum / n as f64; let se = ((sq / n as f64 - mean * mean) / n as f64).sqrt();
            println!("player {hero}: won {mean:.3} on average, the solve says {:.3}, priced {:.3}; standard error {se:.3}; stopped {stopped}", want[hero], priced / np.max(1) as f64);
            assert!((mean - want[hero]).abs() < 4.0 * se + 0.15, "player {hero}: {mean} against {}", want[hero]);
            assert!((priced / np.max(1) as f64 - want[hero]).abs() < 4.0 * se + 0.3);
            assert!(stopped as f64 <= 0.002 * n as f64);
        }
    }

    /// A prize-money solve with bounties: results are prize values, so winnings cannot be counted from
    /// the pot; the prices the trainer shows must still average to the solve's own value for each seat.
    #[test]
    fn prices_match_a_prize_money_solve() {
        let spec = Spec3 {
            ranges: ["99-22,A9s-A2s,KTs+,QTs+,ATo+,KQo".into(), "TT-22,AJs-A2s,KTs+,QJs,AQo+".into(), "AA-22,AKs-A2s,K9s+,QTs+,AKo-ATo,KJo+".into()],
            board: "Kh9s6d4c2s".into(), pot: 30.0, stack: 60.0, stacks: Some([25.0, 60.0, 40.0]), bet_sizes: "66%".into(), raise_sizes: "60%".into(), max_raises: 1, allin_spr: 1.0, threads: 1,
            accuracy_pct: 0.0, max_iter: 400, icm_payouts: vec![50.0, 30.0, 20.0], icm_others: vec![45.0], icm_bounties: vec![6.0, 6.0, 6.0], icm_bounty_paid_pct: Some(50.0), ..Default::default()
        };
        let st = solve3(&spec, &Progress3::default()).unwrap();
        let game = st.base.as_ref().unwrap();
        let sum = st.summary.as_ref().unwrap();
        assert!(sum.icm.as_ref().unwrap().pct_per_chip > 0.0);
        for hero in 0..3usize {
            let (mut priced, mut n) = (0.0f64, 0u64);
            for k in 0..3000u64 {
                let seed = 77 + k * 7919 + hero as u64 * 13;
                let d = deal3(game, &[], hero, seed, "").unwrap();
                let s = step3(game, &[], hero, &d.hands, seed).unwrap();
                let Some(p) = s.price else { continue };
                priced += p.freqs.iter().zip(&p.evs).map(|(f, e)| f * e).sum::<f64>(); n += 1;
            }
            // hands that end before the player acts are left out, so only the first seat is exact
            let mean = priced / n.max(1) as f64;
            println!("prize money, player {hero}: prices average {mean:.3} over {n} hands, the solve says {:.3}", sum.base_ev[hero]);
            if hero == 0 { assert!((mean - sum.base_ev[0]).abs() < 0.6, "{mean} against {}", sum.base_ev[0]); }
            assert!(mean.is_finite());
        }
    }
}
