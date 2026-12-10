//! Heads-up preflop with limps, raises, re-raises and all-ins, for any stack depth.
//!
//! All-in pots are exact (the same all-in table push/fold uses). Pots that see a flop with chips
//! behind are *modelled*, not solved: each player gets their all-in share of the pot, shifted
//! toward the player in position, the last raiser, and hands that play well after the flop, and
//! the shift grows with the chips left behind. The size of that shift was set by solving flops
//! with the postflop engine (see `FlopModel`). Treat the output as a strong starting point, and
//! check the lines that matter in the postflop solver; `lines` hands over the ranges for that.
use crate::{class_name, combos, compat, equity};
use serde::{Deserialize, Serialize};

const N: usize = 169;

/// How pots that reach a flop are valued. Pot shares, as fractions of the pot.
///
/// The defaults were fitted at 20 big blinds by solving the model's own lines on five or six flops
/// with the two-player postflop engine and comparing the button's share of the pot. Limped pots
/// (the common line): model 63.7%, solved 64.5%. Raise-and-call pots: the model was 2 points low
/// in one round and 9 points high in another, as the raising range changed shape; one shift
/// cannot follow that. Against a published solver chart for heads-up tournaments (Poker Academy,
/// small ante): at 20 bb they give limp 73 / raise 25 / all-in 1 / fold 1, this gives
/// 84 / 13 / 2 / 1 without an ante; at 10 bb they give limp 61 / all-in 29 / fold 10, this gives
/// 39 / 39 / 21. So: the right shape, with frequencies that can be 10 to 20 points off.
#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct FlopModel {
    /// extra share for the button (in position after the flop), at deep stacks
    pub position: f64,
    /// extra share for the player who made the last raise before the flop, at deep stacks
    pub initiative: f64,
    /// extra share for suited hands, and half as much again for connected ones; offsuit unconnected hands give up half of it
    pub playability: f64,
    /// stack-to-pot ratio at which half of the shifts above apply (none when all the chips are in)
    pub half_spr: f64,
}
impl Default for FlopModel { fn default() -> Self { FlopModel { position: 0.16, initiative: 0.04, playability: 0.02, half_spr: 7.0 } } }

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PreSpec {
    /// the shorter stack, in big blinds, before blinds and antes go in
    pub stack: f64,
    #[serde(default = "half")] pub small_blind: f64,
    /// ante paid by each player, in big blinds
    #[serde(default)] pub ante: f64,
    /// sizes the button may open to, in big blinds (for example [2.0] or [2.0, 2.5])
    #[serde(default = "opens")] pub open_sizes: Vec<f64>,
    #[serde(default = "yes")] pub limp: bool,
    /// a re-raise is this many times the raise it faces; a raise over a limp is this many big blinds
    #[serde(default = "three")] pub reraise: f64,
    /// sizes the big blind may raise to over a limp, in big blinds; empty means the single size from `reraise`
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub over_limp: Vec<f64>,
    /// sizes the big blind may re-raise to over an open, in big blinds; empty means `reraise` times the open
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub over_open: Vec<f64>,
    /// sizes for the raise after that (the four-bet over a three-bet), in big blinds; empty means all-in only, as before
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub four_bet: Vec<f64>,
    /// sizes for the raise after the four-bet, in big blinds; empty means all-in only
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub five_bet: Vec<f64>,
    #[serde(default)] pub iterations: usize,
    #[serde(default)] pub model: Option<FlopModel>,
    /// rake as a percent of the pot (5.0 for 5%), taken only from pots that see a flop or go to a
    /// showdown ("no flop, no drop"): a pot that ends with a fold before the flop is never raked
    #[serde(default, skip_serializing_if = "is_zero")] pub rake_pct: f64,
    /// the most that is taken from one pot, in big blinds; 0 with a rake means no cap
    #[serde(default, skip_serializing_if = "is_zero")] pub rake_cap: f64,
}
fn is_zero(x: &f64) -> bool { *x == 0.0 }
impl PreSpec {
    /// what is taken from a pot of this size that is raked now (an all-in called before the flop)
    pub fn rake_on(&self, pot: f64) -> f64 { rake_of(self.rake_pct, self.rake_cap, pot) }
}
fn rake_of(pct: f64, cap: f64, pot: f64) -> f64 { if pct <= 0.0 { 0.0 } else { let r = pot * pct / 100.0; if cap > 0.0 { r.min(cap) } else { r } } }
fn half() -> f64 { 0.5 } fn yes() -> bool { true } fn three() -> f64 { 3.0 } fn opens() -> Vec<f64> { vec![2.0] }

#[derive(Clone, Debug)]
enum Kind { Decision, Fold { winner: usize }, Showdown, Flop { raiser: Option<usize> } }

#[derive(Clone, Debug)]
struct Node { kind: Kind, player: usize, put: [f64; 2], actions: Vec<(String, f64)>, children: Vec<usize>, path: String, regret: Vec<f64>, sum: Vec<f64> }

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PreNode {
    pub id: usize, pub path: String, pub player: String, pub situation: String,
    pub actions: Vec<String>, pub amounts_bb: Vec<f64>,
    /// how often each action is taken here, over the range that gets here
    pub freqs: Vec<f64>,
    /// how often the hand reaches this decision
    pub reach: f64,
    /// per action, how often each of the 169 hand classes takes it (AA, AKs, ... 22 chart order)
    pub strategy: Vec<Vec<f64>>,
    /// how much of each class is still in the acting player's range here
    pub range: Vec<f64>,
    /// where each action leads: a decision id, or -1 when the betting ends
    pub next: Vec<i64>,
    /// per action, what taking it is worth in big blinds with each of the 169 classes, counted from the
    /// start of the hand, given how both players play from there on (0 for a hand that never gets here).
    /// Two actions a hand mixes between should be worth about the same.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub values: Vec<Vec<f64>>,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct FlopLine { #[serde(skip)] pub leaf: usize, #[serde(skip)] pub reach: [Vec<f64>; 2], pub path: String, pub freq: f64, pub pot_bb: f64, pub behind_bb: f64, pub button_range: String, pub big_blind_range: String, pub button_share: f64,
    /// true when the share comes from solved flops, false when it is the estimate
    pub solved: bool }
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Preflop {
    pub stack_bb: f64, pub small_blind: f64, pub ante: f64,
    pub ev_button_bb: f64, pub ev_big_blind_bb: f64,
    /// the most either player could gain by changing strategy, inside this model (bb per hand)
    pub max_gain_bb: f64,
    /// what the button, then the big blind, would gain per hand by replying perfectly to the other's
    /// reported strategy, in big blinds, with this result's own flop values (absent in older files)
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub best_reply_gain_bb: Vec<f64>,
    /// what the reported strategy gives up against this result's own values, per hand dealt, summed over
    /// every decision (the pass-mark figure; the same number `preflop --check` prints). Absent in older files.
    #[serde(default, skip_serializing_if = "Option::is_none")] pub own_cost_all_bb: Option<f64>,
    pub iterations: usize,
    pub nodes: Vec<PreNode>,
    /// every way the hand reaches a flop, with both ranges, ready for the postflop solver
    pub lines: Vec<FlopLine>,
    pub model: FlopModel, pub model_note: String,
    /// accurate mode only: what each round of flop solves did
    #[serde(skip_serializing_if = "Option::is_none")] pub accurate: Option<Vec<PassInfo>>,
    /// the strategy at every tree node, kept so the next accurate round can move only part of the way
    #[serde(skip)] pub sigmas: Vec<Vec<f64>>,
    pub classes: Vec<String>,
}

struct Game { nodes: Vec<Node>, stack: f64, ante: f64, cp: Vec<f64>, eq: Vec<f64>, play: Vec<f64>, model: FlopModel,
    /// flop leaves fitted to solved flops: per class, a pot-share offset for the button's hand and
    /// one for the big blind's hand (the button's share of a match-up is equity + button offset - big blind offset)
    solved: std::collections::HashMap<usize, [Vec<f64>; 2]>,
    /// raked games only: the part of each solved line's pot that the flop solves say goes to the rake
    taken: std::collections::HashMap<usize, f64>, rake_pct: f64, rake_cap: f64 }

fn playability(i: usize) -> f64 {
    let (r, c) = (i / 13, i % 13);
    if r == c { return 0.25; }
    let (hi, lo) = (r.min(c), r.max(c)); // 0 = ace
    let gap = lo - hi; let suited = c > r;
    let connected = gap <= 2 && hi >= 2; // king-high or lower, at most one gap
    (if suited { 1.0 } else { -0.5 }) + if connected { 0.5 } else { 0.0 }
}

impl Game {
    fn add(&mut self, kind: Kind, player: usize, put: [f64; 2], path: String) -> usize {
        self.nodes.push(Node { kind, player, put, actions: vec![], children: vec![], path, regret: vec![], sum: vec![] });
        self.nodes.len() - 1
    }
    /// `raises`: raises so far; `last`: who raised last; `limped`: the button just called the big blind
    fn build(&mut self, spec: &PreSpec, p: usize, put: [f64; 2], raises: usize, last: Option<usize>, limped: bool, path: String) -> usize {
        let id = self.add(Kind::Decision, p, put, path.clone());
        let o = 1 - p; let s = self.stack - self.ante; // chips that can go in
        let facing = put[o] > put[p] + 1e-9;
        let name = ["SB", "BB"][p];
        let step = |a: &str| if path.is_empty() { format!("{name} {a}") } else { format!("{path} > {name} {a}") };
        let mut acts: Vec<(String, f64, usize)> = vec![];
        if facing {
            let f = self.add(Kind::Fold { winner: o }, p, put, step("fold")); acts.push(("Fold".into(), 0.0, f));
            let mut np = put; np[p] = put[o];
            if put[o] >= s - 1e-9 { let c = self.add(Kind::Showdown, p, np, step("call")); acts.push(("Call".into(), put[o], c)); }
            else if raises == 0 && p == 0 {
                if spec.limp { let c = self.build(spec, 1, np, 0, None, true, step("limp")); acts.push(("Limp".into(), put[o], c)); }
            } else { let c = self.add(Kind::Flop { raiser: last }, p, np, step("call")); acts.push(("Call".into(), put[o], c)); }
        } else {
            let c = self.add(Kind::Flop { raiser: None }, p, put, step("check")); acts.push(("Check".into(), 0.0, c));
        }
        if put[o] < s - 1e-9 {
            // sized raises: opens for the first raise, then one re-raise size, then all-in only
            let sizes: Vec<f64> = match raises {
                0 if !limped => spec.open_sizes.clone(),
                0 if !spec.over_limp.is_empty() => spec.over_limp.clone(),
                0 => vec![spec.reraise.max(2.0)],
                1 if p == 1 && !spec.over_open.is_empty() => spec.over_open.clone(),
                1 => vec![put[o] * spec.reraise],
                2 => spec.four_bet.clone(),
                3 => spec.five_bet.clone(),
                _ => vec![],
            };
            for to in sizes {
                let to = (to * 100.0).round() / 100.0;
                if to <= put[o] * 1.99 - 1e-9 && raises > 0 || to <= put[o] + 1e-9 || to >= 0.4 * s { continue; }
                let mut np = put; np[p] = to;
                let label = if raises == 0 { "Raise" } else { "Re-raise" };
                let c = self.build(spec, o, np, raises + 1, Some(p), false, step(&format!("raise {to}")));
                acts.push((format!("{label} to {to}"), to, c));
            }
            let mut np = put; np[p] = s;
            let c = self.build(spec, o, np, raises + 1, Some(p), false, step("all-in"));
            acts.push(("All-in".into(), s, c));
        }
        let n = &mut self.nodes[id];
        n.actions = acts.iter().map(|a| (a.0.clone(), a.1)).collect(); n.children = acts.iter().map(|a| a.2).collect();
        n.regret = vec![0.0; acts.len() * N]; n.sum = vec![0.0; acts.len() * N];
        id
    }

    /// what `hero` wins or loses, in big blinds, when hero holds class i and the other player class j
    fn payoff(&self, id: usize, hero: usize, i: usize, j: usize) -> f64 {
        let n = &self.nodes[id]; let paid = n.put[hero] + self.ante; let pot = n.put[0] + n.put[1] + 2.0 * self.ante;
        match n.kind {
            Kind::Fold { winner } => if winner == hero { pot - paid } else { -paid },
            Kind::Showdown => self.eq[i * N + j] * (pot - rake_of(self.rake_pct, self.rake_cap, pot)) - paid,
            Kind::Flop { .. } if self.solved.contains_key(&id) => {
                let (b, x) = if hero == 0 { (i, j) } else { (j, i) };
                let share = self.solved_share(id, b, x);
                // in a raked game the two shares add up to less than the pot by the part the flop solves lost to the rake
                let left = 1.0 - self.taken.get(&id).copied().unwrap_or(0.0);
                (if hero == 0 { share } else { left - share }) * pot - paid
            }
            Kind::Flop { raiser } => {
                let (b, x) = if hero == 0 { (i, j) } else { (j, i) }; // button's class, big blind's class
                let share = self.button_share(n, raiser, b, x);
                // the estimate knows nothing of the betting to come, so it takes the rake on the pot as it stands
                (if hero == 0 { share } else { 1.0 - share }) * (pot - rake_of(self.rake_pct, self.rake_cap, pot)) - paid
            }
            Kind::Decision => unreachable!(),
        }
    }
    fn solved_share(&self, id: usize, b: usize, x: usize) -> f64 { let v = &self.solved[&id]; (self.eq[b * N + x] + v[0][b] - v[1][x]).clamp(-0.5, 1.5) }  // loose bounds only: the fit is linear, and tight ones stop it reproducing the solved values
    fn button_share(&self, n: &Node, raiser: Option<usize>, b: usize, x: usize) -> f64 {
        let pot = n.put[0] + n.put[1] + 2.0 * self.ante;
        let spr = (self.stack - self.ante - n.put[0].max(n.put[1])).max(0.0) / pot;
        let depth = spr / (spr + self.model.half_spr);
        let m = &self.model;
        let shift = m.position + m.initiative * match raiser { Some(0) => 1.0, Some(_) => -1.0, None => 0.0 } + m.playability * (self.play[b] - self.play[x]);
        (self.eq[b * N + x] + depth * shift).clamp(0.0, 1.0)
    }

    fn sigma(&self, id: usize, avg: bool) -> Vec<f64> {
        let n = &self.nodes[id]; let na = n.actions.len(); let src = if avg { &n.sum } else { &n.regret };
        let mut s = vec![0.0; na * N];
        for h in 0..N {
            let tot: f64 = (0..na).map(|a| src[a * N + h].max(0.0)).sum();
            for a in 0..na { s[a * N + h] = if tot > 0.0 { src[a * N + h].max(0.0) / tot } else { 1.0 / na as f64 }; }
        }
        s
    }
    /// per-class value for `hero` (summed over the other player's hands, weighted by their reach).
    /// mode 0: one training step; 1: value of the average strategies; 2: hero's best reply to the average.
    fn walk(&mut self, id: usize, hero: usize, mine: &[f64], theirs: &[f64], t: f64, mode: u8) -> Vec<f64> {
        if !matches!(self.nodes[id].kind, Kind::Decision) {
            return (0..N).map(|i| (0..N).map(|j| { let w = self.cp[i * N + j] * theirs[j]; if w > 0.0 { w * self.payoff(id, hero, i, j) } else { 0.0 } }).sum()).collect();
        }
        let (p, na, kids) = { let n = &self.nodes[id]; (n.player, n.actions.len(), n.children.clone()) };
        let s = self.sigma(id, mode != 0);
        if p != hero {
            let mut val = vec![0.0; N];
            for a in 0..na {
                let r: Vec<f64> = (0..N).map(|h| theirs[h] * s[a * N + h]).collect();
                if r.iter().all(|&x| x <= 0.0) { continue; }
                let v = self.walk(kids[a], hero, mine, &r, t, mode);
                for h in 0..N { val[h] += v[h]; }
            }
            return val;
        }
        let vals: Vec<Vec<f64>> = (0..na).map(|a| { let r: Vec<f64> = (0..N).map(|h| mine[h] * s[a * N + h]).collect(); self.walk(kids[a], hero, &r, theirs, t, mode) }).collect();
        let mut val = vec![0.0; N];
        for h in 0..N {
            val[h] = if mode == 2 { (0..na).map(|a| vals[a][h]).fold(f64::MIN, f64::max) } else { (0..na).map(|a| s[a * N + h] * vals[a][h]).sum() };
        }
        if mode == 0 {
            let n = &mut self.nodes[id];
            for a in 0..na { for h in 0..N {
                n.regret[a * N + h] = (n.regret[a * N + h] + vals[a][h] - val[h]).max(0.0);
                n.sum[a * N + h] += t * mine[h] * s[a * N + h];
            } }
        }
        val
    }
    /// Value for `hero` of every class at node `id` when both players follow the strategies `sig`
    /// (summed over the other player's hands, weighted by their reach), and, at each of hero's
    /// decisions on the way, what each action is worth per hand (`out[node][action][class]`).
    fn value_under(&self, sig: &[Vec<f64>], id: usize, hero: usize, theirs: &[f64], out: &mut Vec<Vec<Vec<f64>>>) -> Vec<f64> {
        let n = &self.nodes[id];
        if !matches!(n.kind, Kind::Decision) {
            return (0..N).map(|i| (0..N).map(|j| { let w = self.cp[i * N + j] * theirs[j]; if w > 0.0 { w * self.payoff(id, hero, i, j) } else { 0.0 } }).sum()).collect();
        }
        let (na, s) = (n.actions.len(), &sig[id]);
        let mut val = vec![0.0; N];
        if n.player != hero {
            for a in 0..na {
                let r: Vec<f64> = (0..N).map(|h| theirs[h] * s[a * N + h]).collect();
                if r.iter().all(|&x| x <= 0.0) { continue; }
                let v = self.value_under(sig, n.children[a], hero, &r, out);
                for h in 0..N { val[h] += v[h]; }
            }
            return val;
        }
        let den: Vec<f64> = (0..N).map(|h| (0..N).map(|j| self.cp[h * N + j] * theirs[j]).sum()).collect();
        let mut rec = vec![vec![0.0; N]; na];
        for a in 0..na {
            let v = self.value_under(sig, n.children[a], hero, theirs, out);
            for h in 0..N { val[h] += s[a * N + h] * v[h]; if den[h] > 1e-9 { rec[a][h] = v[h] / den[h]; } }
        }
        out[id] = rec;
        val
    }
    /// Value for `hero` of every class at node `id` when the other player follows `sig` and hero
    /// takes, hand by hand, whatever is worth most from here on (hero's best reply to `sig`).
    fn best_under(&self, sig: &[Vec<f64>], id: usize, hero: usize, theirs: &[f64]) -> Vec<f64> {
        let n = &self.nodes[id];
        if !matches!(n.kind, Kind::Decision) {
            return (0..N).map(|i| (0..N).map(|j| { let w = self.cp[i * N + j] * theirs[j]; if w > 0.0 { w * self.payoff(id, hero, i, j) } else { 0.0 } }).sum()).collect();
        }
        let (na, s) = (n.actions.len(), &sig[id]);
        if n.player != hero {
            let mut val = vec![0.0; N];
            for a in 0..na {
                let r: Vec<f64> = (0..N).map(|h| theirs[h] * s[a * N + h]).collect();
                if r.iter().all(|&x| x <= 0.0) { continue; }
                let v = self.best_under(sig, n.children[a], hero, &r);
                for h in 0..N { val[h] += v[h]; }
            }
            return val;
        }
        let mut val = vec![f64::MIN; N];
        for a in 0..na {
            let v = self.best_under(sig, n.children[a], hero, theirs);
            for h in 0..N { if v[h] > val[h] { val[h] = v[h]; } }
        }
        val
    }
    fn total(&self, v: &[f64]) -> f64 { (0..N).map(|i| combos(i) * v[i]).sum::<f64>() / (1326.0 * 1225.0) }
}

/// Range text for the flop solver with at least `floor` of every hand, so each hand gets a value.
/// The presence every hand is lifted to in one player's range for a flop line. `floor` is a fixed
/// amount; `share` caps it so the lifted hands together make up at most that fraction of the
/// range (a narrow line gets a smaller floor). Zero when neither is asked for.
pub fn line_floor(w: &[f64], floor: f64, share: f64) -> f64 {
    if share <= 0.0 { return floor.max(0.0); }
    let cap = if floor > 0.0 { floor } else { 0.05 };
    let present: f64 = (0..N).filter(|&i| w[i] >= 0.005).map(|i| combos(i) * w[i]).sum();
    let absent: f64 = (0..N).filter(|&i| w[i] < 0.005).map(|i| combos(i)).sum();
    if absent <= 0.0 { return cap.min(0.001); }
    (share * present / absent).min(cap).max(0.0001)
}
/// The range one player's flops are solved with when the floor is relative: the line's reach scaled
/// so its most present hand counts 1 (a flop solve does not care about the scale), then every
/// hand lifted to the floor. A line nobody takes at all gets every hand equally.
pub fn solved_range(w: &[f64], floor: f64, share: f64) -> Vec<f64> {
    let m = w.iter().cloned().fold(0.0f64, f64::max);
    if m <= 1e-12 { return vec![1.0; N]; }
    let r: Vec<f64> = w.iter().map(|x| x / m).collect();
    let f = line_floor(&r, floor, share);
    r.iter().map(|&x| x.max(f)).collect()
}
pub fn range_with_floor(w: &[f64], floor: f64) -> String {
    (0..N).map(|i| { let x = w[i].max(floor).min(1.0); if x > 0.995 { class_name(i) } else { format!("{}:{:.4}", class_name(i), x) } }).collect::<Vec<_>>().join(",")
}
fn range_text(w: &[f64]) -> String {
    (0..N).filter(|&i| w[i] >= 0.005).map(|i| if w[i] > 0.995 { class_name(i) } else { format!("{}:{:.2}", class_name(i), w[i]) }).collect::<Vec<_>>().join(",")
}

const ACCURATE_NOTE: &str = "All-in pots are exact. Lines marked solved take their values from real flop solves of a sample of flops, fed back and repeated; rarer lines still use the estimate. The flop solves use one bet size per street and a sample of flops, so small frequency differences are not meaningful.";

/// One round of accurate mode, for progress reports.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PassInfo {
    pub pass: usize,
    /// how far this round moved from the strategy before it toward the fresh solve (1 = all the way)
    #[serde(default)] pub step: f64,
    /// true once the button's totals have stopped moving (see `AccurateOpts::settled_points`)
    #[serde(default)] pub settled: bool,
    /// the button's first decision after this round's flop values went in
    pub root_actions: Vec<String>, pub root_freqs: Vec<f64>,
    /// per line solved this round: the button's pot share used going in, and what the flop solves gave
    pub lines: Vec<PassLine>,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PassLine { pub path: String, pub freq: f64, pub share_before: f64, pub share_solved: f64, pub flops: usize, pub worst_accuracy_pct: f64,
    /// the two players' flop values as a share of the pot, added together, before they are scaled to add up to it (1.0 = they already do)
    #[serde(default)] pub values_total: f64,
    /// with pinned totals: each player's total as valued minus the flop solves' own, as a fraction of the pot (button first), before pinning
    #[serde(default)] pub side_gap: [f64; 2],
    /// for a rarely taken line whose values are averaged over rounds: the button's share from this round's flop solves, the share actually used, and how many rounds are in the average, and the share the earlier rounds' values give on this round's ranges
    #[serde(default, deserialize_with = "four_numbers")] pub averaged: Option<[f64; 4]>,
    /// the button's share the next preflop solve uses for this line, over the ranges the flops were solved with
    #[serde(default)] pub used: Option<f64>,
    /// with a relative floor, per player (button first): the presence of the line's most present hand before rescaling, the floor after rescaling, and how many of the 169 hands were lifted to it
    #[serde(default)] pub rescaled: Option<[[f64; 3]; 2]>,
    /// set when this line's flops were not solved this round: its values are kept from this earlier
    /// round, because its ranges had hardly moved since (see `AccurateOpts::reuse_points`)
    #[serde(default, skip_serializing_if = "Option::is_none")] pub kept_from: Option<usize> }

/// How far each round moves from the strategy so far toward the fresh solve.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum StepRule {
    /// the same share every round (0.35 is what the first accurate runs used); never has to stop moving
    Fixed(f64),
    /// the strategy is the plain average of every round's fresh solve (round n moves 1/n)
    Average,
    /// the average with later rounds counting more, in proportion to the round number (round n moves 2/(n+1))
    Rising,
}
impl StepRule {
    pub fn step(&self, round: usize) -> f64 {
        let n = round.max(1) as f64;
        match self { StepRule::Fixed(x) => x.clamp(0.01, 1.0), StepRule::Average => 1.0 / n, StepRule::Rising => 2.0 / (n + 1.0) }
    }
}
/// Options for an accurate run beyond the basic ones.
#[derive(Clone, Debug)]
pub struct AccurateOpts {
    pub step: StepRule,
    /// stop early once each of the button's totals has changed by less than this many points
    /// (percent of hands) over the last three rounds
    pub settled_points: Option<f64>,
    /// never stop for being settled before this round
    pub min_rounds: usize,
    /// start from another run's strategy (its `sigmas`), which then counts as one round already done
    pub start: Option<Vec<Vec<f64>>>,
    /// how many rounds the starting strategy counts as when the rounds are averaged (1 unless set).
    /// A larger number makes the first rounds move the strategy less, which suits a start that is
    /// already close to the answer (the same chart with a small change to the game).
    pub seed_rounds: usize,
    /// the flop solves gave every hand at least this much presence (see `line_floor`), so the
    /// check that the two players' values add to the pot must weight by the same ranges
    pub floor: f64,
    pub floor_share: f64,
    /// per line (by path), each player's whole-range value in big blinds from the flop solves'
    /// own weights (button first). When present, each player's values in that line are scaled to
    /// that total, so the valuing step cannot move value between the players.
    /// lines (by path) whose flops are solved every round however rarely they are taken
    pub always: Vec<String>,
    /// solve every line's flops every round, however rarely it is taken (needs a floor, or a line nobody takes has empty ranges)
    pub always_all: bool,
    /// average the values of lines under the solving mark over rounds
    pub smooth_thin: bool,
    /// the floor is relative to each line's most present hand (see `solved_range`), and the fit to the
    /// flop values is weighted by the ranges the flops were solved with
    pub relative_floor: bool,
    /// Width, in big blinds, of a soft choice between actions inside each round's preflop solve:
    /// a hand whose actions are worth nearly the same plays them nearly equally instead of picking
    /// one outright, so values that differ by less than the flop solves' error do not flip whole
    /// groups of hands from round to round. Zero leaves the solve as it is.
    pub soft_choice: f64,
    /// values from the run this one was started from, to begin the running averages with
    pub thin_seed: Vec<(usize, [Vec<f64>; 2])>,
    pub pin: Option<std::rc::Rc<std::cell::RefCell<std::collections::HashMap<String, [f64; 2]>>>>,
    /// Zero: every line's flops are solved every round. Above zero: a line's flops are solved again
    /// only once its ranges have moved more than this many points (percent of a player's range,
    /// averaged over the two players) since they were last solved; until then the line keeps the
    /// values from that solve. Never before round 4, and never more than `reuse_max` rounds running.
    /// A replay of the 25 bb chart ended at the same cost with 3 points and worse with 5.
    pub reuse_points: f64,
    pub reuse_max: usize,
}
/// How far a line's two ranges have moved between two rounds, in points of a player's range
/// (half the summed difference of the two normalised ranges, as a percentage), averaged over the players.
pub fn range_move(a: &[Vec<f64>; 2], b: &[Vec<f64>; 2]) -> f64 {
    let mut m = 0.0;
    for p in 0..2 {
        let (wa, wb): (f64, f64) = ((0..N).map(|i| combos(i) * a[p][i]).sum(), (0..N).map(|i| combos(i) * b[p][i]).sum());
        if wa <= 0.0 || wb <= 0.0 { return f64::INFINITY; }
        m += 50.0 * (0..N).map(|i| combos(i) * (a[p][i] / wa - b[p][i] / wb).abs()).sum::<f64>();
    }
    m / 2.0
}
impl Default for AccurateOpts { fn default() -> Self { AccurateOpts { step: StepRule::Fixed(0.35), settled_points: None, min_rounds: 6, start: None, seed_rounds: 1, floor: 0.0, floor_share: 0.0, pin: None, reuse_points: 0.0, reuse_max: 3, always: vec![], always_all: false, smooth_thin: false, thin_seed: vec![], relative_floor: false, soft_choice: 0.0 } } }

/// Have the button's totals stopped moving? True when, over the last three rounds (four readings),
/// no total's highest and lowest reading differ by `points` or more.
/// Reads the four `averaged` numbers, taking a missing one (written as null by builds up to
/// d05b0cd when a line had no earlier rounds) as the first, so an older .resume file still loads.
fn four_numbers<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<[f64; 4]>, D::Error> {
    let v: Option<Vec<Option<f64>>> = serde::Deserialize::deserialize(d)?;
    Ok(v.and_then(|v| if v.len() == 4 { let first = v[0].unwrap_or(0.0); Some([0, 1, 2, 3].map(|i| v[i].unwrap_or(first))) } else { None }))
}
pub fn settled(history: &[PassInfo], points: f64) -> bool {
    if history.len() < 4 { return false; }
    let last = &history[history.len() - 4..];
    let n = last[0].root_freqs.len();
    if last.iter().any(|h| h.root_freqs.len() != n) { return false; }
    (0..n).all(|a| { let v: Vec<f64> = last.iter().map(|h| h.root_freqs[a] * 100.0).collect(); v.iter().cloned().fold(f64::MIN, f64::max) - v.iter().cloned().fold(f64::MAX, f64::min) < points })
}

/// What a flop evaluator hands back for one line: per hand class, the big blinds each player wins
/// from the pot on average (button first, then big blind); how many flops; the worst accuracy reached.
pub type LineValues = ([Vec<f64>; 2], usize, f64);

/// Accurate mode: after each preflop solve, every common line that reaches a flop is handed to
/// `eval`, which solves real flops with those ranges; the values go back in as what each hand is
/// worth at that point, and the preflop is solved again. Ranges and values chase each other, so
/// values are averaged with the previous round's to settle. `floor` keeps a sliver of every hand
/// in the ranges sent out so that every hand gets a value.
/// Everything an accurate run needs to carry on after the round it has just finished.
#[derive(Clone, Serialize, Deserialize)]
pub struct Checkpoint {
    pub rounds_done: usize,
    /// fitted flop values by line (leaf id), as used for the last preflop solve
    pub solved: Vec<(usize, [Vec<f64>; 2])>,
    /// the strategy the last preflop solve stepped away from
    pub prev: Vec<Vec<f64>>,
    pub history: Vec<PassInfo>,
    /// how many rounds are in the running average of each rarely taken line's values
    #[serde(default)] pub thin_rounds: Vec<(usize, usize)>,
    /// raked games only: the share of each solved line's pot lost to the rake
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub taken: Vec<(usize, f64)>,
    /// with `reuse_points`: per line (leaf id), the round its flops were last solved and the ranges they were solved for
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub last_solved: Vec<(usize, usize, [Vec<f64>; 2])>,
}

pub fn solve_accurate(spec: &PreSpec, passes: usize, min_freq: f64, eval: &mut dyn FnMut(&FlopLine, usize) -> Result<LineValues, String>, report: &mut dyn FnMut(&PassInfo, &Preflop)) -> Result<Preflop, String> {
    solve_accurate_from(spec, passes, min_freq, eval, report, None, &mut |_| {})
}

/// As `solve_accurate`, but can start from a checkpoint and hands one out after every round.
/// The preflop solve is deterministic, so a resumed run gives the same answer as an unbroken one.
pub fn solve_accurate_from(spec: &PreSpec, passes: usize, min_freq: f64, eval: &mut dyn FnMut(&FlopLine, usize) -> Result<LineValues, String>, report: &mut dyn FnMut(&PassInfo, &Preflop), resume: Option<Checkpoint>, checkpoint: &mut dyn FnMut(&Checkpoint)) -> Result<Preflop, String> {
    solve_accurate_opts(spec, passes, min_freq, eval, report, resume, checkpoint, &AccurateOpts::default())
}

/// As `solve_accurate_from`, with a choice of how the rounds are averaged, an early stop once the
/// button's totals have settled, and an optional starting strategy.
pub fn solve_accurate_opts(spec: &PreSpec, passes: usize, min_freq: f64, eval: &mut dyn FnMut(&FlopLine, usize) -> Result<LineValues, String>, report: &mut dyn FnMut(&PassInfo, &Preflop), resume: Option<Checkpoint>, checkpoint: &mut dyn FnMut(&Checkpoint), opts: &AccurateOpts) -> Result<Preflop, String> {
    let mut solved: std::collections::HashMap<usize, [Vec<f64>; 2]> = Default::default();
    let mut thin_rounds: std::collections::HashMap<usize, usize> = Default::default();
    let mut taken: std::collections::HashMap<usize, f64> = Default::default();
    let mut last_solved: std::collections::HashMap<usize, (usize, [Vec<f64>; 2])> = Default::default();
    let thin_seed: std::collections::HashMap<usize, [Vec<f64>; 2]> = opts.thin_seed.iter().cloned().collect();
    let mut history: Vec<PassInfo> = vec![];
    let mut first = 1;
    let mut resumed: Option<Preflop> = None;
    // a starting strategy counts as one round already behind us when the rounds are averaged
    let offset = if opts.start.is_some() { opts.seed_rounds.max(1) } else { 0 };
    if let Some(c) = resume {
        solved = c.solved.into_iter().collect(); taken = c.taken.into_iter().collect(); last_solved = c.last_solved.into_iter().map(|(a, b, c)| (a, (b, c))).collect(); thin_rounds = c.thin_rounds.into_iter().collect(); history = c.history; first = c.rounds_done + 1;
        let mut o = solve_with(spec, &solved, &taken, Some((&c.prev, opts.step.step(c.rounds_done + offset))), opts.soft_choice)?;
        o.accurate = Some(history.clone()); o.model_note = ACCURATE_NOTE.into();
        resumed = Some(o);
        if let Some(points) = opts.settled_points { if history.len() >= opts.min_rounds && settled(&history, points) { return Ok(resumed.unwrap()); } }
    }
    let cp = compat(); let eq: Vec<f64> = (0..N * N).map(|k| equity(k / N, k % N)).collect();
    let mut out = match (resumed, &opts.start) {
        (Some(o), _) => o,
        (None, Some(start)) => {
            let o = solve_with(spec, &solved, &taken, Some((start, 0.0)), 0.0)?;
            if o.sigmas.len() != start.len() || o.sigmas.iter().zip(start.iter()).any(|(a, b)| a.len() != b.len()) { return Err("the starting strategy was made for a different preflop tree (stack, sizes or limp setting)".into()); }
            o
        }
        (None, None) => solve_with(spec, &solved, &taken, None, opts.soft_choice)?,
    };
    // Each round the flops are solved for the ranges as they stand, and the strategy then moves only
    // part of the way toward the best answer to those values. The values are only right for the
    // ranges they were solved with; small steps keep the two in agreement, and a strategy that no
    // longer moves is one where every hand is doing its best against real flop results.
    for pass in first..=passes.max(1) {
        let step = opts.step.step(pass + offset);
        let mut lines = vec![];
        for l in out.lines.iter().filter(|l| l.freq >= min_freq || opts.always_all || opts.always.iter().any(|a| a == &l.path)) {
            if opts.reuse_points > 0.0 && pass >= 4 && solved.contains_key(&l.leaf) {
                if let Some((when, reach)) = last_solved.get(&l.leaf) {
                    if pass > *when && pass - *when <= opts.reuse_max && range_move(&l.reach, reach) < opts.reuse_points {
                        lines.push(PassLine { path: l.path.clone(), freq: l.freq, share_before: l.button_share, share_solved: l.button_share, flops: 0, worst_accuracy_pct: 0.0, values_total: 1.0, side_gap: [0.0; 2], averaged: None, used: None, rescaled: None, kept_from: Some(*when) });
                        continue;
                    }
                }
            }
            let (mut vals, flops, worst) = eval(l, pass)?;
            if opts.reuse_points > 0.0 { last_solved.insert(l.leaf, (pass, l.reach.clone())); }
            let values_total;
            let mut line_taken = 0.0f64;
            let mut side_gap = [0.0f64; 2];
            let rel_reach: [Vec<f64>; 2] = [0, 1].map(|p| solved_range(&l.reach[p], opts.floor, opts.floor_share));
            // A sample of flops pairs each hand a little more often than the full deck does, so the two
            // players' solved values add up to slightly more than the pot. Scale both back so they add up.
            {
                let mut share = [0.0f64; 2];
                // the ranges the flops were solved with: the line's own, lifted to the floor if one was used
                let solved_reach: [Vec<f64>; 2] = if opts.relative_floor { rel_reach.clone() } else { [0, 1].map(|p| { let f = line_floor(&l.reach[p], opts.floor, opts.floor_share); l.reach[p].iter().map(|&x| if f > 0.0 { x.max(f).min(1.0) } else { x }).collect() }) };
                let cut = |p: usize| if opts.relative_floor || line_floor(&l.reach[p], opts.floor, opts.floor_share) > 0.0 { 0.0 } else { 0.005 };
                for p in 0..2 { let (mut num, mut den) = (0.0, 0.0);
                    for i in 0..N { if !(vals[p][i].is_finite() && solved_reach[p][i] > cut(p)) { continue; }
                        let w: f64 = (0..N).filter(|&j| vals[1 - p][j].is_finite() && solved_reach[1 - p][j] > cut(1 - p)).map(|j| cp[i * N + j] * solved_reach[1 - p][j]).sum();
                        let m = combos(i) * solved_reach[p][i] * w; num += m * vals[p][i]; den += m; }
                    share[p] = if den > 0.0 { num / den / l.pot_bb } else { 0.5 }; }
                let mut total = share[0] + share[1];
                values_total = total;
                if let Some(t) = opts.pin.as_ref().and_then(|m| m.borrow().get(&l.path).copied()) {
                    for p in 0..2 { if t[p].is_finite() { side_gap[p] = share[p] - t[p] / l.pot_bb; } }
                    for p in 0..2 { if share[p] > 0.0 && t[p].is_finite() { let k = t[p] / l.pot_bb / share[p]; for v in vals[p].iter_mut() { *v *= k; } } }
                    total = (t[0] + t[1]) / l.pot_bb;
                }
                if spec.rake_pct > 0.0 {
                    // Raked: the two sides no longer add up to the pot, and the shortfall is the rake the flop
                    // solves took. Only the flop solves' own totals say how much that is (the sample's bias and
                    // the rake cannot be told apart otherwise), so a raked run needs them pinned.
                    if opts.pin.is_none() { return Err("a raked run needs --pin-totals: the flop solves' own totals are what say how much of each pot the rake took".into()); }
                    // never more than the rake could take: the cap, or with no cap the percentage of both stacks
                    let most = if spec.rake_cap > 0.0 { spec.rake_cap.min(2.0 * spec.stack * spec.rake_pct / 100.0) } else { 2.0 * spec.stack * spec.rake_pct / 100.0 } / l.pot_bb;
                    line_taken = (1.0 - total).clamp(0.0, most.min(0.9));
                    if total > 0.5 { let k = (1.0 - line_taken) / total; for p in 0..2 { for v in vals[p].iter_mut() { *v *= k; } } }
                } else if total > 0.5 { for p in 0..2 { for v in vals[p].iter_mut() { *v /= total; } } }
            }
            let entry = if opts.relative_floor { fit_offsets(&cp, &eq, &rel_reach, &vals, l.pot_bb, 0.0, line_taken) } else { fit_offsets(&cp, &eq, &l.reach, &vals, l.pot_bb, 0.005, line_taken) };
            if std::env::var("PONTIAC_FIT_DEBUG").is_ok() {
                // does the fit give back what was solved, for each side, and do the two sides' solved shares add up?
                let mut tot = [0.0f64; 4]; let mut wsum = [0.0f64; 2];
                for b in 0..N { if !(vals[0][b].is_finite() && l.reach[0][b] > 0.005) { continue; }
                    let (mut w, mut sh) = (0.0, 0.0);
                    for x in 0..N { if !(vals[1][x].is_finite() && l.reach[1][x] > 0.005) { continue; } let k = cp[b * N + x] * l.reach[1][x]; w += k; sh += k * (eq[b * N + x] + entry[0][b] - entry[1][x]); }
                    let m = combos(b) * l.reach[0][b] * w; tot[0] += m * sh / w.max(1e-12); tot[1] += m * vals[0][b] / l.pot_bb; wsum[0] += m; }
                for x in 0..N { if !(vals[1][x].is_finite() && l.reach[1][x] > 0.005) { continue; }
                    let (mut w, mut sh) = (0.0, 0.0);
                    for b in 0..N { if !(vals[0][b].is_finite() && l.reach[0][b] > 0.005) { continue; } let k = cp[x * N + b] * l.reach[0][b]; w += k; sh += k * (1.0 - eq[b * N + x] - entry[0][b] + entry[1][x]); }
                    let m = combos(x) * l.reach[1][x] * w; tot[2] += m * sh / w.max(1e-12); tot[3] += m * vals[1][x] / l.pot_bb; wsum[1] += m; }
                eprintln!("FIT {}: button fitted {:.4} solved {:.4} | big blind fitted {:.4} solved {:.4} | solved shares add to {:.4}", l.path, tot[0] / wsum[0], tot[1] / wsum[0], tot[2] / wsum[1], tot[3] / wsum[1], tot[1] / wsum[0] + tot[3] / wsum[1]);
            }
            // the button's share these flop solves gave, over the ranges that were sent
            let (mut num, mut den) = (0.0, 0.0);
            for i in 0..N { let w = combos(i) * l.reach[0][i]; if vals[0][i].is_finite() { num += w * vals[0][i]; den += w; } }
            lines.push(PassLine { path: l.path.clone(), freq: l.freq, share_before: l.button_share, share_solved: if den > 0.0 { ((num / den / l.pot_bb) * 1e4).round() / 1e4 } else { 0.0 }, flops, worst_accuracy_pct: worst, values_total: (values_total * 1e4).round() / 1e4 , side_gap, averaged: None, used: None, rescaled: None, kept_from: None});
            // a line almost nobody takes is valued on very few hands and its values swing from round to
            // round; average them over rounds with the same weights as the strategy, so one noisy round
            // cannot move the decision that leads into it
            let mut entry = entry;
            let mut averaged = None;
            let weight = |p: usize, i: usize| if opts.relative_floor { rel_reach[p][i] } else { l.reach[p][i].max(opts.floor) };
            // the button's share these offsets stand for, over the ranges the flops were solved with
                let fitted = |e: &[Vec<f64>; 2]| -> f64 { let (mut num, mut den) = (0.0, 0.0);
                for b in 0..N { for x in 0..N { let k = combos(b) * weight(0, b) * cp[b * N + x] * weight(1, x); if k > 0.0 && e[0][b].is_finite() && e[1][x].is_finite() { num += k * (eq[b * N + x] + e[0][b] - e[1][x]); den += k; } } }
            if den > 0.0 { num / den } else { f64::NAN } };
            let raw_fit = fitted(&entry);
            if opts.smooth_thin && l.freq < min_freq.max(0.005) {
                let raw = fitted(&entry);
                let old = solved.get(&l.leaf).or(thin_seed.get(&l.leaf));
                // plain mean of the first four rounds, then each new round counts a quarter
                let had = thin_rounds.get(&l.leaf).copied().unwrap_or(if old.is_some() { 1 } else { 0 });
                let n = had + 1; let w = (1.0 / n as f64).max(0.25);
                let prior = old.map(|o| fitted(o)).unwrap_or(f64::NAN);
                if let Some(old) = old { for p in 0..2 { for i in 0..N { if old[p][i].is_finite() && entry[p][i].is_finite() { entry[p][i] = (1.0 - w) * old[p][i] + w * entry[p][i]; } } } }
                if spec.rake_pct > 0.0 { if let Some(&t) = taken.get(&l.leaf) { line_taken = (1.0 - w) * t + w * line_taken; } }
                thin_rounds.insert(l.leaf, n);
                averaged = Some([raw, fitted(&entry), n as f64, if prior.is_finite() { prior } else { raw }]);
            } else { thin_rounds.remove(&l.leaf); }
            { let last = lines.last_mut().unwrap(); last.averaged = averaged; last.used = Some(fitted(&entry)); if opts.relative_floor { last.share_solved = (raw_fit * 1e4).round() / 1e4; last.rescaled = Some([0usize, 1].map(|p| { let m = l.reach[p].iter().cloned().fold(0.0f64, f64::max); let lifted = if m > 1e-12 { let f = line_floor(&l.reach[p].iter().map(|x| x / m).collect::<Vec<_>>(), opts.floor, opts.floor_share); [m, f, (0..N).filter(|&i| l.reach[p][i] / m < f).count() as f64] } else { [0.0, 1.0, N as f64] }; lifted })); } }
            solved.insert(l.leaf, entry);
            if spec.rake_pct > 0.0 { taken.insert(l.leaf, line_taken); }
        }
        let prev = std::mem::take(&mut out.sigmas);
        out = solve_with(spec, &solved, &taken, Some((&prev, step)), opts.soft_choice)?;
        let mut info = PassInfo { pass, step, settled: false, root_actions: out.nodes[0].actions.clone(), root_freqs: out.nodes[0].freqs.clone(), lines };
        history.push(info.clone());
        let done = match opts.settled_points { Some(points) => history.len() >= opts.min_rounds && settled(&history, points), None => false };
        if done { info.settled = true; history.last_mut().unwrap().settled = true; }
        // hand over the whole answer as it stands, so a run that stops later loses one round, not everything
        out.accurate = Some(history.clone());
        out.model_note = ACCURATE_NOTE.into();
        report(&info, &out);
        let mut sv: Vec<(usize, [Vec<f64>; 2])> = solved.iter().map(|(k, v)| (*k, v.clone())).collect(); sv.sort_by_key(|x| x.0);
        checkpoint(&Checkpoint { rounds_done: pass, solved: sv, prev, history: history.clone(), thin_rounds: thin_rounds.iter().map(|(a, b)| (*a, *b)).collect(), taken: { let mut t: Vec<(usize, f64)> = taken.iter().map(|(a, b)| (*a, *b)).collect(); t.sort_by_key(|x| x.0); t },
                last_solved: { let mut t: Vec<(usize, usize, [Vec<f64>; 2])> = last_solved.iter().map(|(a, (b, c))| (*a, *b, c.clone())).collect(); t.sort_by_key(|x| x.0); t } });
        if done { break; }
    }
    out.accurate = Some(history);
    out.model_note = ACCURATE_NOTE.into();
    Ok(out)
}

/// Turns solved per-hand values into match-up payoffs the preflop solve can use. The button's
/// share of the pot when class `b` meets class `x` is taken to be equity(b, x) + up[b] - down[x];
/// the offsets are chosen so that, against the ranges that were solved, every hand's average
/// comes out at its solved value. Because the match-up equity stays in, the payoffs still move
/// sensibly when the ranges shift in the next preflop solve. Hands that were not in the solved
/// range get the average offset of the hands that were.
fn fit_offsets(cp: &[f64], eq: &[f64], reach: &[Vec<f64>; 2], vals: &[Vec<f64>; 2], pot: f64, min_have: f64, taken: f64) -> [Vec<f64>; 2] {
    // `have`: in the range that was solved, so it counts when averaging over the other player's hands.
    // `valued`: has a solved value, so it gets its own offset; a hand kept in the solve only as a sliver
    // (see --floor) has a value without being in the range.
    let have = |p: usize, i: usize| vals[p][i].is_finite() && reach[p][i] > min_have;
    let valued = |p: usize, i: usize| vals[p][i].is_finite();
    let (mut up, mut down) = (vec![0.0; N], vec![0.0; N]);
    for _ in 0..40 {
        for b in 0..N {
            if !valued(0, b) { continue; }
            let (mut w, mut e, mut d) = (0.0, 0.0, 0.0);
            for x in 0..N { if !have(1, x) { continue; } let k = cp[b * N + x] * reach[1][x]; w += k; e += k * eq[b * N + x]; d += k * down[x]; }
            if w > 0.0 { up[b] = vals[0][b] / pot - e / w + d / w; }
        }
        for x in 0..N {
            if !valued(1, x) { continue; }
            let (mut w, mut e, mut u) = (0.0, 0.0, 0.0);
            for b in 0..N { if !have(0, b) { continue; } let k = cp[x * N + b] * reach[0][b]; w += k; e += k * eq[b * N + x]; u += k * up[b]; }
            if w > 0.0 { down[x] = vals[1][x] / pot - (1.0 - taken) + e / w + u / w; }
        }
        // only the difference matters; keep the big blind's offsets centred
        let (mut w, mut m) = (0.0, 0.0);
        for x in 0..N { if have(1, x) { let k = combos(x) * reach[1][x]; w += k; m += k * down[x]; } }
        if w > 0.0 { let m = m / w; for x in 0..N { if valued(1, x) { down[x] -= m; } } for b in 0..N { if valued(0, b) { up[b] -= m; } } }
    }
    for (p, v) in [(0usize, &mut up), (1, &mut down)] {
        let (mut w, mut m) = (0.0, 0.0);
        for i in 0..N { if have(p, i) { let k = combos(i) * reach[p][i]; w += k; m += k * v[i]; } }
        let mean = if w > 0.0 { m / w } else { 0.0 };
        for i in 0..N { if !valued(p, i) { v[i] = mean; } else { v[i] = v[i].clamp(-2.0, 2.0); } }
    }
    [up, down]
}

pub fn solve(spec: &PreSpec) -> Result<Preflop, String> { solve_with(spec, &Default::default(), &Default::default(), None, 0.0) }

/// `blend`: the previous strategy and how far to move from it toward the new solve (1 = all the way).
fn solve_with(spec: &PreSpec, solved: &std::collections::HashMap<usize, [Vec<f64>; 2]>, taken: &std::collections::HashMap<usize, f64>, blend: Option<(&[Vec<f64>], f64)>, soft: f64) -> Result<Preflop, String> {
    if !(spec.stack > 1.5 && spec.stack <= 250.0) { return Err("stack must be more than 1.5 and at most 250 big blinds".into()); }
    if !(spec.small_blind > 0.0 && spec.small_blind < 1.0) { return Err("small blind must be between 0 and 1 big blind".into()); }
    if !(spec.ante >= 0.0 && spec.ante < spec.stack - 1.0) { return Err("ante must be zero or more, and leave chips behind".into()); }
    if spec.open_sizes.iter().any(|&x| !(x >= 2.0 && x <= 10.0)) { return Err("open sizes must be between 2 and 10 big blinds".into()); }
    if !(spec.reraise >= 2.0 && spec.reraise <= 6.0) { return Err("the re-raise multiple must be between 2 and 6".into()); }
    if spec.over_limp.iter().chain(spec.over_open.iter()).any(|&x| !(x >= 2.0 && x <= 20.0)) || spec.over_limp.len() > 3 || spec.over_open.len() > 3 { return Err("the big blind's raise sizes must be between 2 and 20 big blinds, at most three each".into()); }
    if spec.four_bet.iter().chain(spec.five_bet.iter()).any(|&x| !(x >= 4.0 && x <= 120.0)) || spec.four_bet.len() > 2 || spec.five_bet.len() > 2 { return Err("four-bet and five-bet sizes must be between 4 and 120 big blinds, at most two each".into()); }
    if !(spec.rake_pct >= 0.0 && spec.rake_pct <= 20.0) || !(spec.rake_cap >= 0.0) { return Err("rake must be between 0 and 20 percent, and the cap zero or more big blinds".into()); }
    let model = spec.model.clone().unwrap_or_default();
    let mut g = Game { nodes: vec![], stack: spec.stack, ante: spec.ante, cp: compat(), eq: (0..N * N).map(|k| equity(k / N, k % N)).collect(), play: (0..N).map(playability).collect(), model: model.clone(), solved: solved.clone(), taken: taken.clone(), rake_pct: spec.rake_pct, rake_cap: spec.rake_cap };
    g.build(spec, 0, [spec.small_blind, 1.0], 0, None, false, String::new());
    let iters = if spec.iterations > 0 { spec.iterations } else { 3000 };
    let ones = vec![1.0; N];
    for t in 1..=iters { for hero in 0..2 { g.walk(0, hero, &ones, &ones, t as f64, 0); } }
    let ev: Vec<f64> = (0..2).map(|h| { let v = g.walk(0, h, &ones, &ones, 0.0, 1); g.total(&v) }).collect();
    let best: Vec<f64> = (0..2).map(|h| { let v = g.walk(0, h, &ones, &ones, 0.0, 2); g.total(&v) }).collect();
    let r = |x: f64, d: i32| { let m = 10f64.powi(d); (x * m).round() / m };

    // read the tree back out: reach of each player at every node under the average strategies
    let mut reach: Vec<[Vec<f64>; 2]> = vec![[vec![], vec![]]; g.nodes.len()];
    reach[0] = [ones.clone(), ones.clone()];
    let mut ids: Vec<i64> = vec![-1; g.nodes.len()]; let mut nodes = vec![]; let mut lines = vec![];
    let share_of = |rc: &[Vec<f64>; 2]| -> f64 { let mut t = 0.0; for i in 0..N { if rc[0][i] <= 0.0 { continue; } for j in 0..N { t += combos(i) * g.cp[i * N + j] * rc[0][i] * rc[1][j]; } } t / (1326.0 * 1225.0) };
    let mut sigmas: Vec<Vec<f64>> = vec![vec![]; g.nodes.len()];
    // this solve's own answer; with a soft choice, the point where every hand weights its actions
    // by what they are worth against the other player doing the same (found by repeated smoothed replies)
    let mut own: Vec<Vec<f64>> = (0..g.nodes.len()).map(|i| if matches!(g.nodes[i].kind, Kind::Decision) { g.sigma(i, true) } else { vec![] }).collect();
    if soft > 0.0 {
        // 2,000 steps: with 200 the fold and all-in totals were still 3 to 5 points off where they end up
        for k in 1..=2000 {
            let mut av: Vec<Vec<Vec<f64>>> = vec![vec![]; g.nodes.len()];
            for hero in 0..2 { g.value_under(&own, 0, hero, &ones, &mut av); }
            let step = 1.0 / (k as f64 + 1.0);
            for i in 0..g.nodes.len() {
                let na = av[i].len(); if na == 0 { continue; }
                for h in 0..N {
                    if av[i].iter().all(|v| v[h] == 0.0) { continue; }
                    let top = (0..na).map(|a| av[i][a][h]).fold(f64::MIN, f64::max);
                    let w: Vec<f64> = (0..na).map(|a| ((av[i][a][h] - top) / soft).exp()).collect();
                    let tot: f64 = w.iter().sum();
                    for a in 0..na { let x = &mut own[i][a * N + h]; *x += step * (w[a] / tot - *x); }
                }
            }
        }
    }
    // the acting player's own reach of every decision, per hand, under the earlier average and under this solve
    let own_reach = |sig: &[Vec<f64>]| -> Vec<Vec<f64>> {
        let mut at: Vec<[Vec<f64>; 2]> = vec![[vec![], vec![]]; g.nodes.len()]; at[0] = [ones.clone(), ones.clone()];
        let mut res: Vec<Vec<f64>> = vec![vec![]; g.nodes.len()];
        for i in 0..g.nodes.len() {
            if !matches!(g.nodes[i].kind, Kind::Decision) || at[i][0].is_empty() || sig.len() != g.nodes.len() || sig[i].is_empty() { continue; }
            let n = &g.nodes[i]; let p = n.player; res[i] = at[i][p].clone();
            for a in 0..n.actions.len() { let mut c = at[i].clone(); for h in 0..N { c[p][h] *= sig[i][a * N + h]; } at[n.children[a]] = c; }
        }
        res
    };
    let reach_new = own_reach(&own);
    let reach_old = match blend { Some((old, _)) => own_reach(old), None => vec![] };
    for i in 0..g.nodes.len() {
        if !matches!(g.nodes[i].kind, Kind::Decision) { continue; }
        let new = own[i].clone();
        sigmas[i] = match blend {
            Some((old, step)) if old.len() == g.nodes.len() && old[i].len() == new.len() => {
                // Each round's answer counts, for each hand, by how often that hand reached this decision
                // through the player's own earlier choices in that round. A hand that did not get here in a
                // round has no real answer for it (the solve leaves it spread evenly), and blending that in
                // at full weight left strong hands part-folding at decisions deep in the tree.
                let (ro, rn) = (&reach_old[i], &reach_new[i]); let na = new.len() / N;
                let mut out = vec![0.0; new.len()];
                for h in 0..N {
                    let (wo, wn) = ((1.0 - step) * ro[h], step * rn[h]);
                    let k = if wo + wn > 1e-9 { wn / (wo + wn) } else { step };
                    for a in 0..na { let x = a * N + h; out[x] = old[i][x] + k * (new[x] - old[i][x]); }
                }
                out
            }
            _ => new };
    }
    // what each action is worth to each hand under the strategies being reported
    let mut action_values: Vec<Vec<Vec<f64>>> = vec![vec![]; g.nodes.len()];
    let mut reported_ev = [0.0f64; 2];
    for hero in 0..2 { let v = g.value_under(&sigmas, 0, hero, &ones, &mut action_values); reported_ev[hero] = g.total(&v); }
    // what each player could add by replying perfectly to the other's reported strategy (with the same flop values)
    let reply_gain: Vec<f64> = (0..2).map(|hero| { let v = g.best_under(&sigmas, 0, hero, &ones); (g.total(&v) - reported_ev[hero]).max(0.0) }).collect();
    let decisions: Vec<usize> = (0..g.nodes.len()).filter(|&i| matches!(g.nodes[i].kind, Kind::Decision)).collect();
    for (k, &i) in decisions.iter().enumerate() { ids[i] = k as i64; }
    for i in 0..g.nodes.len() {
        let n = g.nodes[i].clone(); let rc = reach[i].clone();
        match n.kind {
            Kind::Decision => {
                let s = sigmas[i].clone(); let na = n.actions.len(); let p = n.player;
                for a in 0..na { let mut c = rc.clone(); for h in 0..N { c[p][h] *= s[a * N + h]; } reach[n.children[a]] = c; }
                let here = share_of(&rc);
                let freqs: Vec<f64> = (0..na).map(|a| if here > 0.0 { r(share_of(&reach[n.children[a]]) / here, 4) } else { 0.0 }).collect();
                let facing = n.put[1 - p] > n.put[p] + 1e-9;
                let situation = if n.path.is_empty() { "Small blind (button) acts first".to_string() }
                    else if !facing { "Big blind after a limp".to_string() }
                    else { format!("{} facing {}", ["Small blind", "Big blind"][p], if n.put[1 - p] >= spec.stack - spec.ante - 1e-9 { "an all-in".to_string() } else { format!("a raise to {}", n.put[1 - p]) }) };
                nodes.push(PreNode { id: ids[i] as usize, path: n.path.clone(), player: ["Small blind", "Big blind"][p].into(), situation,
                    actions: n.actions.iter().map(|a| a.0.clone()).collect(), amounts_bb: n.actions.iter().map(|a| a.1).collect(), freqs, reach: r(here, 4),
                    strategy: (0..na).map(|a| (0..N).map(|h| r(s[a * N + h], 3)).collect()).collect(), range: rc[p].iter().map(|&x| r(x, 3)).collect(),
                    next: n.children.iter().map(|&c| ids[c]).collect(),
                    values: action_values[i].iter().map(|v| v.iter().map(|&x| r(x, 4)).collect()).collect() });
            }
            Kind::Flop { raiser } => {
                let freq = share_of(&rc);
                let pot = n.put[0] + n.put[1] + 2.0 * spec.ante;
                let (mut num, mut den) = (0.0, 0.0);
                let got = g.solved.get(&i);
                for b in 0..N { if rc[0][b] <= 0.0 { continue; } for x in 0..N { let w = combos(b) * g.cp[b * N + x] * rc[0][b] * rc[1][x]; if w > 0.0 { num += w * match got { Some(_) => g.solved_share(i, b, x), None => g.button_share(&n, raiser, b, x) }; den += w; } } }
                lines.push(FlopLine { leaf: i, reach: rc.clone(), solved: got.is_some(), path: n.path.clone(), freq: r(freq, 4), pot_bb: r(pot, 2), behind_bb: r(spec.stack - spec.ante - n.put[0].max(n.put[1]), 2),
                    button_range: range_text(&rc[0]), big_blind_range: range_text(&rc[1]), button_share: r(if den > 0.0 { num / den } else { 0.0 }, 4) });
            }
            _ => {}
        }
    }
    lines.sort_by(|a, b| b.freq.partial_cmp(&a.freq).unwrap());
    let own_cost: f64 = nodes.iter().filter(|n| !n.values.is_empty()).map(|n| {
        let (mut num, mut den) = (0.0, 0.0);
        for h in 0..N {
            let w = combos(h) * n.range[h]; if w <= 0.0 { continue; }
            let best = n.values.iter().map(|v| v[h]).fold(f64::NEG_INFINITY, f64::max);
            let got: f64 = n.values.iter().zip(&n.strategy).map(|(v, s)| v[h] * s[h]).sum();
            num += w * (best - got); den += w;
        }
        if den > 0.0 { n.reach * num / den } else { 0.0 }
    }).sum();
    Ok(Preflop {
        stack_bb: spec.stack, small_blind: spec.small_blind, ante: spec.ante, ev_button_bb: r(ev[0], 4), ev_big_blind_bb: r(ev[1], 4),
        max_gain_bb: r((best[0] - ev[0]).max(best[1] - ev[1]), 4), best_reply_gain_bb: reply_gain.iter().map(|&x| r(x, 4)).collect(), own_cost_all_bb: Some(r(own_cost, 5)), iterations: iters, nodes, lines, model,
        model_note: "All-in pots are exact. Pots that see a flop are estimated, not solved: each hand gets its all-in share of the pot, shifted toward the button, the last raiser and hands that play well after the flop. Solve the lines that matter in the postflop solver.".into(),
        classes: (0..N).map(class_name).collect(), accurate: None, sigmas,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    /// With limps and small raises switched off the tree is push or fold, and must give the push/fold answer.
    #[test]
    fn all_in_only_reproduces_push_fold() {
        for stack in [8.0, 12.0, 20.0] {
            let spec: PreSpec = serde_json::from_value(serde_json::json!({"stack": stack, "open_sizes": [], "limp": false, "iterations": 4000})).unwrap();
            let p = solve(&spec).unwrap();
            let pf = crate::solve(stack, 0.5, 0.0).unwrap();
            let root = &p.nodes[0];
            let jam = root.actions.iter().position(|a| a == "All-in").expect("all-in at the root");
            assert_eq!(root.actions.len(), 2, "{:?}", root.actions);
            assert!((root.freqs[jam] - pf.jam_pct).abs() < 0.01, "{stack} bb: jam {} vs push/fold {}", root.freqs[jam], pf.jam_pct);
            let call = p.nodes.iter().find(|n| n.path == "SB all-in").expect("big blind's reply");
            let c = call.actions.iter().position(|a| a == "Call").unwrap();
            assert!((call.freqs[c] - pf.call_pct).abs() < 0.01, "{stack} bb: call {} vs push/fold {}", call.freqs[c], pf.call_pct);
            assert!((p.ev_button_bb - pf.ev_small_blind_bb).abs() < 0.005, "{stack} bb: EV {} vs {}", p.ev_button_bb, pf.ev_small_blind_bb);
        }
    }
    /// The measure that decides whether a line's flops are solved again
    #[test]
    fn range_move_is_zero_for_the_same_ranges_and_100_for_ranges_that_share_nothing() {
        let a = [(0..N).map(|i| if i < 80 { 1.0 } else { 0.0 }).collect::<Vec<f64>>(), vec![0.5; N]];
        let scaled = [a[0].iter().map(|x| x * 0.3).collect::<Vec<f64>>(), a[1].clone()];
        let other = [(0..N).map(|i| if i < 80 { 0.0 } else { 1.0 }).collect::<Vec<f64>>(), a[1].clone()];
        assert!(range_move(&a, &a) < 1e-12);
        assert!(range_move(&a, &scaled) < 1e-9, "the same range at a different frequency has not moved");
        assert!((range_move(&a, &other) - 50.0).abs() < 1e-9, "one player's range wholly changed, the other's not: 50 points on average");
        assert!(range_move(&a, &[vec![0.0; N], a[1].clone()]).is_infinite());
    }
    /// Rake before the flop: a pot that ends with a fold is never raked, a called all-in is, and what
    /// the two players lose between them is exactly the rake on the pots that were called.
    #[test]
    fn rake_is_taken_only_from_called_all_ins() {
        let free: PreSpec = serde_json::from_value(serde_json::json!({"stack": 12.0, "open_sizes": [], "limp": false, "iterations": 4000})).unwrap();
        let raked: PreSpec = serde_json::from_value(serde_json::json!({"stack": 12.0, "open_sizes": [], "limp": false, "iterations": 4000, "rake_pct": 5.0, "rake_cap": 0.5})).unwrap();
        assert!((raked.rake_on(24.0) - 0.5).abs() < 1e-12 && (raked.rake_on(4.0) - 0.2).abs() < 1e-12 && free.rake_on(24.0) == 0.0);
        let (a, b) = (solve(&free).unwrap(), solve(&raked).unwrap());
        assert!((a.ev_button_bb + a.ev_big_blind_bb).abs() < 0.0005, "no rake: the two values must cancel");
        let lost = -(b.ev_button_bb + b.ev_big_blind_bb);
        // the share of hands that end in a called all-in, from the values themselves: each costs 0.5 bb
        assert!(lost > 0.05 && lost < 0.25, "raked: the two players together lose {lost}");
        let call = |p: &Preflop| { let n = p.nodes.iter().find(|n| n.path == "SB all-in").unwrap(); n.freqs[n.actions.iter().position(|x| x == "Call").unwrap()] };
        assert!(call(&b) < call(&a), "the big blind calls less when the called pot is raked: {} vs {}", call(&b), call(&a));
        // the saved settings of a run without rake do not mention it, so older saves still match
        assert!(!serde_json::to_string(&free).unwrap().contains("rake"));
    }
    /// Raked flop values: the two sides add up to less than the pot. With the lost share passed in,
    /// the fit gives back both sides' values; without it, it cannot.
    #[test]
    fn fit_gives_back_raked_values() {
        let cp = compat(); let eq: Vec<f64> = (0..N * N).map(|k| equity(k / N, k % N)).collect();
        let reach = [(0..N).map(|i| if i % 3 == 0 { 0.2 } else { 1.0 }).collect::<Vec<f64>>(), (0..N).map(|i| if i % 5 == 0 { 0.1 } else { 0.8 }).collect::<Vec<f64>>()];
        let (pot, r) = (6.0, 0.04);
        let share = |b: usize, x: usize| (eq[b * N + x] + 0.03 + 0.01 * ((b % 7) as f64 - (x % 4) as f64) / 7.0).clamp(0.0, 1.0);
        let mut v = [vec![0.0; N], vec![0.0; N]];
        for b in 0..N { let (mut w, mut t) = (0.0, 0.0); for x in 0..N { let k = cp[b * N + x] * reach[1][x]; w += k; t += k * (1.0 - r) * share(b, x); } v[0][b] = t / w * pot; }
        for x in 0..N { let (mut w, mut t) = (0.0, 0.0); for b in 0..N { let k = cp[x * N + b] * reach[0][b]; w += k; t += k * (1.0 - r) * (1.0 - share(b, x)); } v[1][x] = t / w * pot; }
        let worst = |taken: f64| -> f64 {
            let e = fit_offsets(&cp, &eq, &reach, &v, pot, 0.0, taken); let mut worst = 0.0f64;
            for b in 0..N { let (mut w, mut t) = (0.0, 0.0); for x in 0..N { let k = cp[b * N + x] * reach[1][x]; w += k; t += k * (eq[b * N + x] + e[0][b] - e[1][x]); } worst = worst.max((t / w * pot - v[0][b]).abs()); }
            for x in 0..N { let (mut w, mut t) = (0.0, 0.0); for b in 0..N { let k = cp[x * N + b] * reach[0][b]; w += k; t += k * (1.0 - taken - eq[b * N + x] - e[0][b] + e[1][x]); } worst = worst.max((t / w * pot - v[1][x]).abs()); }
            worst };
        assert!(worst(r) < 0.002, "with the rake's share: worst miss {} bb", worst(r));
        assert!(worst(0.0) > 0.05, "without it the fit should not be able to match: {}", worst(0.0));
    }
    /// If the "flop solver" is the estimate itself, accurate mode must land back on the plain answer
    /// and its predictions must match what the solver then reports.
    #[test]
    fn accurate_mode_recovers_a_known_payoff() {
        let spec: PreSpec = serde_json::from_str(r#"{"stack":20,"iterations":1500}"#).unwrap();
        let plain = solve(&spec).unwrap();
        let cp = compat(); let eq: Vec<f64> = (0..N * N).map(|k| equity(k / N, k % N)).collect();
        let play: Vec<f64> = (0..N).map(playability).collect(); let m = FlopModel::default();
        let mut eval = |l: &FlopLine, _pass: usize| -> Result<LineValues, String> {
            let spr = l.behind_bb / l.pot_bb; let depth = spr / (spr + m.half_spr);
            let raiser = l.path.rsplit(" > ").find(|s| s.contains("raise")).map(|s| if s.starts_with("SB") { 1.0 } else { -1.0 }).unwrap_or(0.0);
            let share = |b: usize, x: usize| (eq[b * N + x] + depth * (m.position + m.initiative * raiser + m.playability * (play[b] - play[x]))).clamp(0.0, 1.0);
            let mut v = [vec![f64::NAN; N], vec![f64::NAN; N]];
            for b in 0..N { if l.reach[0][b] < 0.005 { continue; } let (mut w, mut s) = (0.0, 0.0); for x in 0..N { if l.reach[1][x] < 0.005 { continue; } let k = cp[b * N + x] * l.reach[1][x]; w += k; s += k * share(b, x); } if w > 0.0 { v[0][b] = s / w * l.pot_bb; } }
            for x in 0..N { if l.reach[1][x] < 0.005 { continue; } let (mut w, mut s) = (0.0, 0.0); for b in 0..N { if l.reach[0][b] < 0.005 { continue; } let k = cp[x * N + b] * l.reach[0][b]; w += k; s += k * (1.0 - share(b, x)); } if w > 0.0 { v[1][x] = s / w * l.pot_bb; } }
            Ok((v, 1, 0.0))
        };
        let mut log = vec![];
        let acc = solve_accurate(&spec, 4, 0.02, &mut eval, &mut |i: &PassInfo, _so_far: &Preflop| log.push(i.clone())).unwrap();
        for i in &log { println!("pass {}: {:?} {:?}", i.pass, i.root_freqs, i.lines.iter().map(|l| (l.path.clone(), l.share_before, l.share_solved)).collect::<Vec<_>>()); }
        println!("plain {:?}", plain.nodes[0].freqs);
        for (a, b) in acc.nodes[0].freqs.iter().zip(&plain.nodes[0].freqs) { assert!((a - b).abs() < 0.05, "{a} vs {b}"); }
        for l in &log.last().unwrap().lines { assert!((l.share_before - l.share_solved).abs() < 0.02, "{} {} {}", l.path, l.share_before, l.share_solved); }
    }

    /// Averaged rounds: the step sizes are those of an average, the run stops when the button's
    /// totals stop moving, a stopped run resumes to the same answer, and another run's strategy can
    /// be the starting point.
    #[test]
    fn averaged_rounds_settle_and_resume() {
        assert!((StepRule::Average.step(4) - 0.25).abs() < 1e-12 && (StepRule::Rising.step(4) - 0.4).abs() < 1e-12 && StepRule::Fixed(0.35).step(9) == 0.35);
        let spec: PreSpec = serde_json::from_str(r#"{"stack":15,"iterations":600}"#).unwrap();
        let cp = compat(); let eq: Vec<f64> = (0..N * N).map(|k| equity(k / N, k % N)).collect();
        let play: Vec<f64> = (0..N).map(playability).collect(); let m = FlopModel::default();
        let mut eval = |l: &FlopLine, _pass: usize| -> Result<LineValues, String> {
            let spr = l.behind_bb / l.pot_bb; let depth = spr / (spr + m.half_spr);
            let raiser = l.path.rsplit(" > ").find(|s| s.contains("raise")).map(|s| if s.starts_with("SB") { 1.0 } else { -1.0 }).unwrap_or(0.0);
            let share = |b: usize, x: usize| (eq[b * N + x] + depth * (m.position + m.initiative * raiser + m.playability * (play[b] - play[x]))).clamp(0.0, 1.0);
            let mut v = [vec![f64::NAN; N], vec![f64::NAN; N]];
            for b in 0..N { if l.reach[0][b] < 0.005 { continue; } let (mut w, mut s) = (0.0, 0.0); for x in 0..N { if l.reach[1][x] < 0.005 { continue; } let k = cp[b * N + x] * l.reach[1][x]; w += k; s += k * share(b, x); } if w > 0.0 { v[0][b] = s / w * l.pot_bb; } }
            for x in 0..N { if l.reach[1][x] < 0.005 { continue; } let (mut w, mut s) = (0.0, 0.0); for b in 0..N { if l.reach[0][b] < 0.005 { continue; } let k = cp[x * N + b] * l.reach[0][b]; w += k; s += k * (1.0 - share(b, x)); } if w > 0.0 { v[1][x] = s / w * l.pot_bb; } }
            Ok((v, 1, 0.0))
        };
        let opts = AccurateOpts { step: StepRule::Rising, settled_points: Some(1.0), min_rounds: 4, start: None, seed_rounds: 1, ..Default::default() };
        // an unbroken run stops by itself, well short of the 12 rounds allowed
        let mut cps: Vec<Checkpoint> = vec![];
        let whole = solve_accurate_opts(&spec, 12, 0.02, &mut eval, &mut |_, _| {}, None, &mut |c: &Checkpoint| cps.push(c.clone()), &opts).unwrap();
        let hist = whole.accurate.clone().unwrap();
        assert!(hist.len() >= 4 && hist.len() < 12 && hist.last().unwrap().settled, "{} rounds", hist.len());
        assert!((hist[2].step - 0.5).abs() < 1e-12);
        for l in &hist.last().unwrap().lines { assert!((l.values_total - 1.0).abs() < 0.02, "{} {}", l.path, l.values_total); }
        // stopped after round 2 and resumed: the same rounds and the same answer
        let again = solve_accurate_opts(&spec, 12, 0.02, &mut eval, &mut |_, _| {}, Some(cps[1].clone()), &mut |_| {}, &opts).unwrap();
        assert_eq!(again.accurate.as_ref().unwrap().len(), hist.len());
        for (a, b) in again.nodes[0].freqs.iter().zip(&whole.nodes[0].freqs) { assert!((a - b).abs() < 1e-9, "{a} vs {b}"); }
        // started from the finished run's strategy, the first round barely moves it
        let warm = AccurateOpts { step: StepRule::Rising, settled_points: None, min_rounds: 4, start: Some(whole.sigmas.clone()), seed_rounds: 1, ..Default::default() };
        let mut first: Option<PassInfo> = None;
        solve_accurate_opts(&spec, 1, 0.02, &mut eval, &mut |i: &PassInfo, _| first = Some(i.clone()), None, &mut |_| {}, &warm).unwrap();
        let first = first.unwrap();
        assert!((first.step - 2.0 / 3.0).abs() < 1e-12);
        for (a, b) in first.root_freqs.iter().zip(&whole.nodes[0].freqs) { assert!((a - b).abs() < 0.03, "{a} vs {b}"); }
        // a strategy for another tree is refused
        let other: PreSpec = serde_json::from_str(r#"{"stack":15,"iterations":600,"limp":false}"#).unwrap();
        assert!(solve_accurate_opts(&other, 1, 0.02, &mut eval, &mut |_, _| {}, None, &mut |_| {}, &warm).is_err());
    }

    /// A run stopped after two rounds and resumed must end exactly where an unbroken run ends.
    #[test]
    fn accurate_mode_resumes_exactly() {
        let spec: PreSpec = serde_json::from_str(r#"{"stack":15,"iterations":600}"#).unwrap();
        let cp = compat(); let eq: Vec<f64> = (0..N * N).map(|k| equity(k / N, k % N)).collect();
        let mut eval = |l: &FlopLine, _pass: usize| -> Result<LineValues, String> {
            let share = |b: usize, x: usize| (eq[b * N + x] + 0.08).clamp(0.0, 1.0);
            let mut v = [vec![f64::NAN; N], vec![f64::NAN; N]];
            for b in 0..N { if l.reach[0][b] < 0.005 { continue; } let (mut w, mut s) = (0.0, 0.0); for x in 0..N { if l.reach[1][x] < 0.005 { continue; } let k = cp[b * N + x] * l.reach[1][x]; w += k; s += k * share(b, x); } if w > 0.0 { v[0][b] = s / w * l.pot_bb; } }
            for x in 0..N { if l.reach[1][x] < 0.005 { continue; } let (mut w, mut s) = (0.0, 0.0); for b in 0..N { if l.reach[0][b] < 0.005 { continue; } let k = cp[x * N + b] * l.reach[0][b]; w += k; s += k * (1.0 - share(b, x)); } if w > 0.0 { v[1][x] = s / w * l.pot_bb; } }
            Ok((v, 1, 0.0))
        };
        let whole = solve_accurate(&spec, 4, 0.02, &mut eval, &mut |_, _| {}).unwrap();
        let mut saved: Option<String> = None;
        solve_accurate_from(&spec, 2, 0.02, &mut eval, &mut |_, _| {}, None, &mut |c| saved = Some(serde_json::to_string(c).unwrap())).unwrap();
        let c: Checkpoint = serde_json::from_str(&saved.unwrap()).unwrap();
        assert_eq!(c.rounds_done, 2);
        let mut rounds = vec![];
        let rest = solve_accurate_from(&spec, 4, 0.02, &mut eval, &mut |i, _| rounds.push(i.pass), Some(c), &mut |_| {}).unwrap();
        assert_eq!(rounds, vec![3, 4]);
        assert_eq!(rest.accurate.as_ref().unwrap().len(), 4);
        for (a, b) in rest.nodes.iter().zip(&whole.nodes) { for (x, y) in a.freqs.iter().zip(&b.freqs) { assert!((x - y).abs() < 1e-9, "{x} vs {y}"); } }
    }
}
