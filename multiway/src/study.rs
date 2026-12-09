//! App-facing layer for the three-way river solver: spec in, summary and node views out.
//! Mirrors the two-player "study" API so the interface can treat both the same way.
use crate::cards::*;
use crate::game::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;

#[derive(Default)]
pub struct Progress3 {
    /// 0 idle, 1 normal solve, 2 habit solve, 4 done, 5 error
    pub phase: AtomicU8,
    pub iter: AtomicU32,
    pub max_iter: AtomicU32,
    pub gain_milli_pct: AtomicU32,
    /// the step at which `gain_milli_pct` was measured: the measurement costs several steps, so it is taken
    /// at widening intervals and stands until the next one
    pub gain_iter: AtomicU32,
    pub cancel: AtomicBool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Leak3 {
    pub player: usize,  // 0 = first to act, 2 = last to act
    #[serde(default = "all_streets")]
    pub street: String, // "turn" | "river" | "all"
    pub effect: String, // fold_less | fold_more | raise_less | bet_more | bet_less | bluff_less
    pub strength: f32,  // 0..1
}

fn all_streets() -> String { "all".into() }

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Spec3 {
    pub ranges: [String; 3],
    pub board: String,
    pub pot: f64,
    pub stack: f64,
    /// the smallest legal opening bet, in the units of `pot` (the big blind); 0 = none
    #[serde(default)]
    pub min_bet: f64,
    /// earlier-street bet sizes and raise caps; default to the next street's settings
    #[serde(default)]
    pub flop_bet_sizes: String,
    #[serde(default)]
    pub flop_max_raises: usize,
    #[serde(default)]
    pub turn_bet_sizes: String,
    #[serde(default)]
    pub turn_max_raises: usize,
    /// cards per rank dealt on the turn / river: 0 = every card (exact), 1 or 2 = a balanced sample
    #[serde(default)]
    pub turn_cards: usize,
    #[serde(default)]
    pub river_cards: usize,
    pub bet_sizes: String,
    pub raise_sizes: String,
    pub max_raises: usize,
    /// solver threads; 0 = all cores
    #[serde(default)]
    pub threads: usize,
    /// stack behind per player (in acting order); default: everyone has `stack`
    #[serde(default)]
    pub stacks: Option<[f64; 3]>,
    /// players (in acting order) who folded before the spot starts; their chips stay in the pot
    #[serde(default)]
    pub folded: [bool; 3],
    /// rake as a share of the pot (0.05 = 5%) and its cap in chips (0 = no cap)
    #[serde(default)]
    pub rake_rate: f64,
    #[serde(default)]
    pub rake_cap: f64,
    /// raise sizes as multiples of the bet being raised, e.g. "2.5, 3"
    #[serde(default)]
    pub raise_mults: String,
    /// play for tournament prize money: the prizes, first place first (empty = play for chips)
    #[serde(default)]
    pub icm_payouts: Vec<f64>,
    /// stacks of players still in the tournament who are not in this hand, in the spot's chips
    #[serde(default)]
    pub icm_others: Vec<f64>,
    /// knockout bounties on the three players, in the units of the prizes (needs `icm_payouts`); empty = none
    #[serde(default)]
    pub icm_bounties: Vec<f64>,
    /// percent of a bounty paid at once (absent = 100; 50 for a progressive knockout)
    #[serde(default)]
    pub icm_bounty_paid_pct: Option<f64>,
    /// what the part added to the winner's own bounty is counted at, in percent (absent = 0)
    #[serde(default)]
    pub icm_bounty_added_pct: Option<f64>,
    /// stop after this many seconds and keep the result so far (0 = no limit)
    #[serde(default)]
    pub max_seconds: f64,
    /// player names in acting order, used in node paths and locks
    #[serde(default)]
    pub names: Option<[String; 3]>,
    #[serde(default)]
    pub node_locks: Vec<NodeLock3>,
    /// chips per unit when a path gives a size in big blinds (e.g. "bet1.5bb")
    #[serde(default)]
    pub chips_per_bb: f64,
    pub allin_spr: f64,
    pub accuracy_pct: f64,
    pub max_iter: u32,
    #[serde(default)]
    pub leaks: Vec<Leak3>,
    /// bets and raises to leave out of the tree, as `rare3` lists them (see `Extra::removed`)
    #[serde(default)]
    pub removed_lines: Vec<String>,
    /// bet or raise sizes to add at single decisions (see `Extra::added`): the line to the decision
    /// as `NodeView3::edit_line` gives it, "+", and the chips
    #[serde(default)]
    pub added_sizes: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Summary3 {
    /// the numbers of the lock sets whose solves are kept aside and can be shown again without solving
    #[serde(default, skip_deserializing)]
    pub shelf: Vec<u32>,
    pub base_ev: [f64; 3],
    pub base_gain_pct: [f64; 3],
    pub base_secs: f64,
    pub base_iters: u32,
    pub locked: bool,
    pub locked_ev: [f64; 3],
    pub locked_gain_pct: [f64; 3],
    pub locked_secs: f64,
    pub locked_iters: u32,
    pub locked_nodes: usize,
    pub combos: [usize; 3],
    pub nodes: usize,
    pub memory_mb: f64,
    pub cancelled: bool,
    pub error: Option<String>,
    /// present when the spot was played for prize money
    #[serde(default)]
    pub icm: Option<IcmSummary3>,
    /// the solver's working numbers are in memory, so the normal solve can be taken further
    #[serde(default)]
    pub can_continue: bool,
}

/// Each player's expected share of the prize pool (percent) after the spot: in the normal solve,
/// in the locked or habit solve (zeros without one), and if the pot were simply shared out.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct IcmSummary3 {
    pub base_share: [f64; 3], pub locked_share: [f64; 3], pub split: [f64; 3],
    /// what one of the solve's chips is worth, in percent of the prize pool (values and costs are in those chips)
    #[serde(default)]
    pub pct_per_chip: f64,
}

#[derive(Serialize, Default, Clone)]
pub struct Cell3 { /// combos of this class the board leaves possible
    pub full: f64, pub weight: f64, pub freqs: Vec<f64>, pub equity: f64, pub ev: f64 }
#[derive(Serialize, Default, Clone)]
pub struct Bucket3 { pub name: String, pub share: f64, pub freqs: Vec<f64> }
#[derive(Serialize, Default, Clone)]
pub struct Combo3 { pub hand: String, pub cell: usize, pub weight: f64, pub freqs: Vec<f64>, pub equity: f64, pub ev: f64 }

/// One exact hand followed through the tree: what it does, wins and is worth at the node on screen.
#[derive(Serialize, Default, Clone)]
pub struct Tracked3 {
    pub player: usize,
    /// one of the cards is on the board
    pub blocked: bool,
    /// the player holding it has folded on this line
    pub folded: bool,
    /// the hand still reaches this point (it is in the starting range and has not been played away)
    pub in_range: bool,
    /// how much of the hand is left here, 1 = all of it
    pub left: f64,
    /// it is this player's decision
    pub acting: bool,
    /// per action, when acting
    pub freqs: Vec<f64>,
    pub equity: f64,
    /// chips the hand ends with on average, counted like the players' EV figures; only when EVs were asked for
    pub ev: f64,
}

#[derive(Serialize, Default, Clone)]
pub struct NodeView3 {
    pub kind: String, // "player" | "chance" | "terminal"
    pub board: Vec<String>,
    pub street: String, // "turn" | "river"
    pub cards: Vec<(String, usize)>, // chance only: river cards that can come
    pub result: String, // terminal only: "fold" | "showdown"
    pub winner: usize,  // terminal fold only
    pub player: usize,
    pub pot: f64,
    pub invested: [f64; 3],
    pub folded: [bool; 3],
    pub stack: f64,
    pub actions: Vec<String>,
    pub action_amounts: Vec<f64>,
    pub action_freqs: Vec<f64>,
    pub grid: Vec<Cell3>,
    pub buckets: Vec<Bucket3>,
    pub combos: Vec<Combo3>,
    pub ev: [f64; 3],
    pub equity: [f64; 3],
    pub range_combos: [f64; 3],
    /// stack each player still has behind
    pub stacks: [f64; 3],
    /// short action names for paths: check, call, fold, allin, bet0.66, raise2.5
    pub action_names: Vec<String>,
    /// how often play reaches this node
    pub line_frequency: f64,
    /// true inside an exact turn re-solve
    pub exact: bool,
    pub locked: bool,
    /// false when EVs were skipped to answer quickly
    pub has_ev: bool,
    /// per player: (chance to win, weight) for every hand still in range, for equity graphs
    pub curves: Vec<Vec<[f32; 2]>>,
    /// chance only: how many cards could really come (more than `cards` when the solve used a sample)
    pub cards_possible: usize,
    /// the hand being followed, when one was asked for
    pub tracked: Option<Tracked3>,
    /// the betting line to this point as `Spec3::added_sizes` and `removed_lines` write it
    pub edit_line: String,
    /// chips in at the start of this street by the player who has most in (a raise "to" counts from here)
    pub street_base: f64,
}

#[derive(Default)]
pub struct State3 {
    pub base: Option<Game>,
    pub locked: Option<Game>,
    pub summary: Option<Summary3>,
    /// what was asked for, kept so a turn can be re-solved with the same settings
    pub spec: Option<Spec3>,
    /// an exact turn solve grafted onto a flop solve
    pub sub: Option<Sub>,
    /// set while the solves are put aside on disk to free memory: the file to read them back from
    pub parked: Option<PathBuf>,
    /// locked solves kept aside in memory so the page can switch between lock sets without solving again
    pub shelf: Vec<Shelved3>,
}

/// One locked solve kept aside, with its summary and any exact turn solve built on it.
pub struct Shelved3 { pub id: u32, pub game: Game, pub summary: Summary3, pub sub: Option<Sub> }
/// How many locked solves are kept aside for one three-player result.
pub const SHELF3_MAX: usize = 4;

/// Every three-player solve the app holds, one per result tab. Each is locked on its own.
#[derive(Default)]
pub struct Slots3 { map: Mutex<HashMap<u32, Arc<RwLock<State3>>>> }

impl Slots3 {
    pub fn get(&self, slot: Option<u32>) -> Arc<RwLock<State3>> {
        self.map.lock().unwrap().entry(slot.unwrap_or(0)).or_insert_with(|| Arc::new(RwLock::new(State3::default()))).clone()
    }
    /// The slot's state with its solves in memory: read back from disk first if they were put aside.
    pub fn awake(&self, slot: Option<u32>) -> Result<Arc<RwLock<State3>>, String> {
        let st = self.get(slot);
        if st.read().unwrap().parked.is_some() { st.write().unwrap().wake()?; }
        Ok(st)
    }
    /// Frees a slot's solve and its file on disk.
    pub fn drop_slot(&self, slot: u32) {
        let st = self.map.lock().unwrap().remove(&slot);
        if let Some(st) = st { st.write().unwrap().clear(); }
    }
    pub fn reset_all(&self) {
        let all: Vec<_> = self.map.lock().unwrap().drain().map(|(_, v)| v).collect();
        for st in all { st.write().unwrap().clear(); }
    }
    /// Memory held by every slot that is not busy right now.
    pub fn held_bytes(&self) -> u64 {
        let all: Vec<_> = self.map.lock().unwrap().values().cloned().collect();
        all.iter().map(|st| st.try_read().map(|s| s.held_bytes()).unwrap_or(0)).sum()
    }
    /// (slot, bytes held in memory, parked on disk) for every slot with a solve.
    pub fn status(&self) -> Vec<(u32, u64, bool)> {
        let all: Vec<_> = self.map.lock().unwrap().iter().map(|(k, v)| (*k, v.clone())).collect();
        let mut out: Vec<(u32, u64, bool)> = all.iter().filter_map(|(k, st)| st.try_read().ok().filter(|s| s.summary.is_some()).map(|s| (*k, s.held_bytes(), s.parked.is_some()))).collect();
        out.sort();
        out
    }
}

/// An exact turn + river solve started from one line and turn card of a flop solve.
pub struct Sub {
    /// whether it continues the habit solve (true) or the normal solve
    pub for_locked: bool,
    /// the flop line followed by the turn card
    pub prefix: Vec<usize>,
    pub base: Game,
    pub locked: Option<Game>,
    pub summary: Summary3,
}

/// A fixed strategy at one decision, by action name.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct NodeLock3 {
    pub node: String,
    #[serde(default)]
    pub player: Option<String>,
    /// range text for the hands the lock covers; none = every hand
    #[serde(default)]
    pub hands: Option<String>,
    pub action_freqs: std::collections::BTreeMap<String, f64>,
}

fn parse_mults(s: &str) -> Result<Vec<f64>, String> {
    let mut v = vec![];
    for t in s.split(',') {
        let t = t.trim().trim_end_matches('x');
        if t.is_empty() { continue; }
        let x: f64 = t.parse().map_err(|_| format!("bad raise size '{t}'"))?;
        if x <= 1.0 || x > 100.0 { return Err(format!("raise multiple '{t}' must be above 1")); }
        v.push(x);
    }
    Ok(v)
}

fn parse_sizes(s: &str) -> Result<Vec<f64>, String> {
    let mut v = vec![];
    for t in s.split(',') {
        let t = t.trim().trim_end_matches('%');
        if t.is_empty() { continue; }
        let x: f64 = t.parse().map_err(|_| format!("bad bet size '{t}'"))?;
        if x <= 0.0 || x > 1000.0 { return Err(format!("bet size '{t}' is out of range")); }
        v.push(x / 100.0);
    }
    Ok(v)
}

pub fn build_game(spec: &Spec3, allocate: bool) -> Result<Game, String> {
    let deck = Deck::new();
    let board = parse_board(&spec.board)?;
    for i in 0..board.len() { for j in 0..i { if board[i] == board[j] { return Err("the board repeats a card".into()); } } }
    if spec.pot <= 0.0 { return Err("the pot must be above zero".into()); }
    if spec.folded.iter().filter(|&&f| f).count() > 1 { return Err("at most one player can have folded already".into()); }
    if spec.stacks.map_or(spec.stack <= 0.0, |st| st.iter().any(|&x| x <= 0.0)) { return Err("every stack must be above zero".into()); }
    let ranges = [parse_range(&deck, &spec.ranges[0])?, parse_range(&deck, &spec.ranges[1])?, parse_range(&deck, &spec.ranges[2])?];
    let river_bets = parse_sizes(&spec.bet_sizes)?;
    let turn_bets = if spec.turn_bet_sizes.trim().is_empty() { river_bets.clone() } else { parse_sizes(&spec.turn_bet_sizes)? };
    let flop_bets = if spec.flop_bet_sizes.trim().is_empty() { turn_bets.clone() } else { parse_sizes(&spec.flop_bet_sizes)? };
    let max_raises = spec.max_raises.clamp(1, 4);
    let turn_max = if spec.turn_max_raises == 0 { max_raises } else { spec.turn_max_raises.clamp(1, 4) };
    Game::new(Config {
        board, pot: spec.pot, stack: spec.stack, ranges,
        flop_bet_sizes: flop_bets, turn_bet_sizes: turn_bets, bet_sizes: river_bets, raise_sizes: parse_sizes(&spec.raise_sizes)?,
        flop_max_raises: if spec.flop_max_raises == 0 { turn_max } else { spec.flop_max_raises.clamp(1, 4) },
        turn_max_raises: turn_max, max_raises, allin_spr: spec.allin_spr.max(0.0),
        turn_cards: spec.turn_cards, river_cards: spec.river_cards,
        extra: Extra { min_bet: spec.min_bet.max(0.0), stacks: spec.stacks, folded: spec.folded, rake_rate: spec.rake_rate.max(0.0), rake_cap: spec.rake_cap.max(0.0), raise_mults: parse_mults(&spec.raise_mults)?, removed: spec.removed_lines.clone(), removed_start: 0, added: spec.added_sizes.clone(),
            icm: if spec.icm_payouts.is_empty() { None } else { Some(crate::icm3::IcmCfg { payouts: spec.icm_payouts.clone(), others: spec.icm_others.clone(), bounties: spec.icm_bounties.clone(), bounty_paid_pct: spec.icm_bounty_paid_pct, bounty_added_pct: spec.icm_bounty_added_pct }) } },
    }, allocate)
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Estimate3 {
    pub nodes: usize,
    pub memory_mb: f64,
    pub combos: [usize; 3],
    /// rough seconds per solver step on this machine with the chosen thread count
    pub secs_per_iter: f64,
    pub turn: bool,
    /// 3 = flop, 4 = turn, 5 = river
    pub start: usize,
}

fn thread_count(spec: &Spec3) -> usize {
    let all = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    if spec.threads == 0 { all } else { spec.threads.min(all).max(1) }
}

/// Size and speed estimate for a spec; reserves no solver memory.
pub fn estimate(spec: &Spec3) -> Result<Estimate3, String> {
    let g = build_game(spec, false)?;
    let solves = if spec.leaks.is_empty() { 1.0 } else { 2.0 };
    let threads = if g.start_len() < 5 { thread_count(spec) as f64 } else { 1.0 };
    Ok(Estimate3 {
        nodes: g.nodes.len(), memory_mb: g.memory_bytes() as f64 * solves / 1e6 + 10.0,
        combos: [g.hands[0].len(), g.hands[1].len(), g.hands[2].len()],
        secs_per_iter: (g.work_units() * SECS_PER_WORK_UNIT + g.nodes.len() as f64 * SECS_PER_NODE) / speedup(threads), turn: g.start_len() < 5, start: g.start_len(),
    })
}

/// Seconds per million (showdown x hand) evaluations per step on one core. Measured on 2026-12-02 at a fixed number of
/// steps on an 8-core, 16-thread laptop (a 100 bb three-player turn: 2.04 s a step on one thread, 0.31 s on sixteen; a
/// flop: 5.0 s on sixteen) and on a two-core cloud machine (the same turn: 2.6 s and 1.4 s). The earlier figure (0.028)
/// was more than twice too low and assumed every thread added 0.8 of a core.
const SECS_PER_WORK_UNIT: f64 = 0.062;
/// How many times faster `threads` threads are than one, as measured on that laptop: 4 give about 3, 8 about 5,
/// 16 about 7. Half of a laptop's threads share a core with another, and the cards dealt set how much can run side by side.
fn speedup(threads: f64) -> f64 { let t = threads.max(1.0); t / (1.0 + 0.09 * (t - 1.0)) }
/// Fixed cost of visiting a tree node three times per step.
const SECS_PER_NODE: f64 = 1.0e-6;

fn gains(game: &Game) -> ([f64; 3], [f64; 3]) {
    let e = game.evaluate();
    let pot = game.cfg.pot;
    ([e[0].0, e[1].0, e[2].0], [100.0 * (e[0].1 - e[0].0) / pot, 100.0 * (e[1].1 - e[1].0) / pot, 100.0 * (e[2].1 - e[2].0) / pot])
}

fn run(game: &Game, spec: &Spec3, prog: &Progress3) -> (u32, [f64; 3], [f64; 3], bool) { run_from(game, spec, prog, 0) }

/// Runs solver steps after step `start` (0 for a new solve; a continued solve passes the steps
/// already done, since the step number sets how much weight later steps get).
fn run_from(game: &Game, spec: &Spec3, prog: &Progress3, start: u32) -> (u32, [f64; 3], [f64; 3], bool) {
    let max_iter = spec.max_iter.max(start + 20);
    prog.iter.store(start, Ordering::Relaxed);
    prog.max_iter.store(max_iter, Ordering::Relaxed);
    prog.gain_milli_pct.store(100_000, Ordering::Relaxed); prog.gain_iter.store(0, Ordering::Relaxed);
    let started = Instant::now();
    let every = if game.start_len() == 3 { 20 } else { 10 };
    // A step on a big spot can take a long time, so a watcher stops one part-way when the time
    // limit passes or the solve is cancelled; what was learned before that moment is kept.
    game.stop.store(false, Ordering::Relaxed);
    let done = std::sync::atomic::AtomicBool::new(false);
    let out = std::thread::scope(|sc| {
        sc.spawn(|| {
            while !done.load(Ordering::Relaxed) {
                if prog.cancel.load(Ordering::Relaxed) || (spec.max_seconds > 0.0 && started.elapsed().as_secs_f64() >= spec.max_seconds) { game.stop.store(true, Ordering::Relaxed); }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        });
        let r = run_steps(game, spec, prog, start, max_iter, every, started);
        done.store(true, Ordering::Relaxed);
        r
    });
    game.stop.store(false, Ordering::Relaxed);
    out
}

fn run_steps(game: &Game, spec: &Spec3, prog: &Progress3, start: u32, max_iter: u32, every: u32, started: Instant) -> (u32, [f64; 3], [f64; 3], bool) {
    let mut t = start;
    let (mut next_check, mut last): (u32, Option<(f64, f64)>) = (start + every, None);
    loop {
        t += 1;
        game.iterate(t);
        prog.iter.store(t, Ordering::Relaxed);
        let out_of_time = spec.max_seconds > 0.0 && started.elapsed().as_secs_f64() >= spec.max_seconds;
        let cancelled = prog.cancel.load(Ordering::Relaxed) || out_of_time || game.stop.load(Ordering::Relaxed);
        if t >= next_check || t >= max_iter || cancelled {
            let (ev, g) = gains(game);
            let worst = g.iter().cloned().fold(0.0, f64::max);
            prog.gain_milli_pct.store((worst * 1000.0).clamp(0.0, 1e9) as u32, Ordering::Relaxed); prog.gain_iter.store(t, Ordering::Relaxed);
            if (worst <= spec.accuracy_pct && t >= 20) || t >= max_iter || cancelled { return (t, ev, g, cancelled); }
            // The check costs several steps' worth of time, so the next one is placed where the
            // target should be reached if the gap keeps closing at the pace seen so far (never
            // sooner than the usual spacing, never later than twice the steps done).
            let mut guess = 2.0 * t as f64;
            if let Some((t0, w0)) = last {
                let slope = (worst.max(1e-9) / w0).ln() / (t as f64 / t0).ln();
                if slope < -0.05 && spec.accuracy_pct > 0.0 { guess = guess.min(t as f64 * (spec.accuracy_pct / worst.max(1e-9)).powf(1.0 / slope)); }
            }
            last = Some((t as f64, worst.max(1e-9)));
            next_check = ((guess / every as f64).ceil() as u32 * every).clamp(t + every, 2 * t);
        }
    }
}

fn apply_leak(strat: &mut [f32], actions: &[Action], n: usize, leak: &Leak3, equity: Option<&[f32]>) {
    let x = leak.strength.clamp(0.0, 1.0);
    let pick = |pred: &dyn Fn(&Action) -> bool| -> Vec<usize> { actions.iter().enumerate().filter(|(_, a)| pred(a)).map(|(i, _)| i).collect() };
    let fold = pick(&|a| matches!(a, Action::Fold));
    let call = pick(&|a| matches!(a, Action::Call));
    let check = pick(&|a| matches!(a, Action::Check));
    let aggr = pick(&|a| matches!(a, Action::Bet(_) | Action::Raise(_) | Action::AllIn(_)));
    let (facing, first) = (!fold.is_empty(), !check.is_empty());
    for h in 0..n {
        let g = |a: usize| a * n + h;
        let mut drain = |from: &[usize], to: usize, strat: &mut [f32]| { for &a in from { let m = strat[g(a)] * x; strat[g(a)] -= m; strat[g(to)] += m; } };
        match leak.effect.as_str() {
            "fold_less" if facing && !call.is_empty() => drain(&fold, call[0], strat),
            "fold_more" if facing => { let from: Vec<usize> = call.iter().chain(aggr.iter()).cloned().collect(); drain(&from, fold[0], strat) }
            "raise_less" if facing && !call.is_empty() => drain(&aggr, call[0], strat),
            "bet_less" if first => drain(&aggr, check[0], strat),
            "bluff_less" if first => { if equity.map(|e| e[h] < 0.33).unwrap_or(false) { drain(&aggr, check[0], strat) } }
            "bet_more" if first && !aggr.is_empty() => {
                let moved = strat[g(check[0])] * x;
                let tot: f32 = aggr.iter().map(|&a| strat[g(a)]).sum();
                strat[g(check[0])] -= moved;
                if tot > 1e-6 { for &a in &aggr { let share = strat[g(a)] / tot; strat[g(a)] += moved * share; } } else { strat[g(aggr[0])] += moved; }
            }
            // a simplification of one's own play, not a habit: drop the actions this hand takes
            // less than `strength` of the time and play the rest in proportion
            "round" => {
                let na = actions.len();
                let best = (0..na).max_by(|&a, &b| strat[g(a)].total_cmp(&strat[g(b)])).unwrap_or(0);
                let mut kept = 0.0;
                for a in 0..na { if a != best && strat[g(a)] < x { strat[g(a)] = 0.0; } kept += strat[g(a)]; }
                if kept > 0.0 { for a in 0..na { strat[g(a)] /= kept; } }
            }
            _ => {}
        }
    }
}

/// Copies the habit players' solved strategies into `target` as fixed strategies, with the
/// habits applied on top ("a normal player plus this leak").
fn lock_walk(base: &Game, target: &mut Game, id: usize, r: &[Vec<f32>; 3], leaks: &[Leak3], count: &mut usize) {
    let node = &base.nodes[id];
    if node.kind == Kind::Chance {
        for (k, &card) in node.cards.iter().enumerate() {
            let nr = base.without_card([&r[0], &r[1], &r[2]], card);
            lock_walk(base, target, node.children[k], &nr, leaks, count);
        }
        return;
    }
    if node.kind != Kind::Decision { return; }
    let p = node.player; let na = node.actions.len(); let nh = base.hands[p].len();
    let sigma = base.avg_strategy(id);
    let street = match base.board_len(node) { 3 => "flop", 4 => "turn", _ => "river" };
    if leaks.iter().any(|l| l.player == p) {
        let mine: Vec<&Leak3> = leaks.iter().filter(|l| l.player == p && (l.street == "all" || l.street == street)).collect();
        let mut s = sigma.clone();
        let eq = if mine.iter().any(|l| l.effect == "bluff_less") { Some(base.equity(node.dealt, p, [&r[0], &r[1], &r[2]], node.folded)) } else { None };
        for l in mine { apply_leak(&mut s, &node.actions, nh, l, eq.as_deref()); }
        target.set_lock(id, s);
        *count += 1;
    }
    for a in 0..na {
        let mut nr = r.clone();
        let mut any = false;
        for (k, &h) in base.hands[p].iter().enumerate() { nr[p][h as usize] *= sigma[a * nh + k]; any |= nr[p][h as usize] > 0.0; }
        if !any && base.board_len(node) < 5 {
            // nobody takes this turn action: lock what lies below without walking every river
            freeze_below(base, target, node.children[a], leaks, count);
            continue;
        }
        lock_walk(base, target, node.children[a], &nr, leaks, count);
    }
}

/// Locks the habit players' decisions below `id` to their solved strategies, with no habit changes.
fn freeze_below(base: &Game, target: &mut Game, id: usize, leaks: &[Leak3], count: &mut usize) {
    let node = &base.nodes[id];
    if node.kind == Kind::Decision && leaks.iter().any(|l| l.player == node.player) {
        target.set_lock(id, base.avg_strategy(id));
        *count += 1;
    }
    for &c in &node.children { freeze_below(base, target, c, leaks, count); }
}

pub fn names_of(spec: &Spec3) -> [String; 3] {
    spec.names.clone().unwrap_or(["P1".to_string(), "P2".to_string(), "P3".to_string()])
}

/// Short, path-friendly names for the actions at a decision.
pub fn action_names(game: &Game, id: usize) -> Vec<String> {
    let node = &game.nodes[id];
    let maxinv = (0..3).filter(|&q| !node.folded[q]).map(|q| node.invested[q]).fold(0.0, f64::max);
    let pot = game.cfg.pot + node.invested.iter().sum::<f64>();
    let r = |x: f64, d: i32| { let m = 10f64.powi(d); (x * m).round() / m };
    let mut names: Vec<String> = node.actions.iter().map(|a| match a {
        Action::Fold => "fold".into(), Action::Check => "check".into(), Action::Call => "call".into(), Action::AllIn(_) => "allin".into(),
        Action::Bet(t) => format!("bet{}", r((t - maxinv) / pot, 2)),
        Action::Raise(t) => format!("raise{}", r((t - node.base) / (maxinv - node.base).max(1e-9), 1)),
    }).collect();
    for i in 0..names.len() {
        if names.iter().filter(|n| **n == names[i]).count() > 1 {
            if let Action::Bet(t) | Action::Raise(t) = node.actions[i] { names[i] = format!("{}={}", if matches!(node.actions[i], Action::Bet(_)) { "bet" } else { "raise" }, t); }
        }
    }
    names
}

/// Follows a path such as "flop/BB_check/CO_bet0.66/BTN_call/turn=7h" and returns the history
/// (action indexes, and card numbers at deals) plus the node reached.
pub fn resolve_path(game: &Game, names: &[String; 3], path: &str, chips_per_bb: f64) -> Result<(Vec<usize>, usize), String> {
    let mut id = 0usize;
    let mut hist = vec![];
    for tok in path.split('/').map(|t| t.trim()).filter(|t| !t.is_empty()) {
        let low = tok.to_ascii_lowercase();
        if ["flop", "turn", "river", "root"].contains(&low.as_str()) { continue; }
        let node = &game.nodes[id];
        match node.kind {
            Kind::FoldEnd | Kind::Showdown => return Err(format!("path '{path}': the hand is already over before '{tok}'")),
            Kind::Chance => {
                let cs = low.split(['=', ':']).last().unwrap_or("");
                let card = parse_card(cs).map_err(|_| format!("path '{path}': expected a card such as turn=7h, got '{tok}'"))?;
                let k = node.cards.iter().position(|&c| c == card).ok_or_else(|| format!("path '{path}': card {cs} is not part of this solve; it covers: {}",
                    node.cards.iter().map(|&c| card_str(c)).collect::<Vec<_>>().join(" ")))?;
                hist.push(card as usize); id = node.children[k];
            }
            Kind::Decision => {
                let me = node.player;
                let mut spec = tok;
                for (i, n) in names.iter().enumerate() {
                    if let Some(rest) = tok.strip_prefix(&format!("{n}_")) {
                        if i != me { return Err(format!("path '{path}': it is {}'s turn at '{tok}', not {n}'s", names[me])); }
                        spec = rest;
                    }
                }
                let spec = spec.to_ascii_lowercase();
                let canon = action_names(game, id);
                let maxinv = (0..3).filter(|&q| !node.folded[q]).map(|q| node.invested[q]).fold(0.0, f64::max);
                let pot = game.cfg.pot + node.invested.iter().sum::<f64>();
                let facing = maxinv > node.invested[me] + 1e-9;
                let idx = if let Some(i) = canon.iter().position(|c| *c == spec) { Some(i) }
                    else if let Some(n) = spec.strip_prefix('#') { n.parse::<usize>().ok().filter(|&i| i < canon.len()) }
                    else {
                        let kind = spec.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.' || c == '=' || c == 'b' || c == 'x' || c == '%');
                        let numtxt: String = spec.chars().filter(|c| c.is_ascii_digit() || *c == '.').collect();
                        let want: Option<f64> = numtxt.parse().ok();
                        let in_bb = spec.contains("bb") && chips_per_bb > 0.0;
                        let mut best: Option<(usize, f64)> = None;
                        for (i, a) in node.actions.iter().enumerate() {
                            let size = |t: f64| if in_bb { t / chips_per_bb } else if facing { (t - node.base) / (maxinv - node.base).max(1e-9) } else { (t - maxinv) / pot };
                            let val = match (kind, a) {
                                ("allin", Action::AllIn(_)) | ("jam", Action::AllIn(_)) | ("shove", Action::AllIn(_)) => f64::NAN,
                                ("bet", Action::Bet(t)) | ("raise", Action::Raise(t)) => size(*t),
                                ("bet", Action::AllIn(t)) if !facing => size(*t),
                                ("raise", Action::AllIn(t)) if facing => size(*t),
                                _ => continue,
                            };
                            if val.is_nan() { best = Some((i, 0.0)); break; }
                            let d = match want { Some(w) => { let d = (w - val).abs(); if d > 0.25 * w.max(0.01) { continue; } d } None => i as f64 * 1e-9 + if matches!(a, Action::AllIn(_)) { 1.0 } else { 0.0 } };
                            if best.map_or(true, |b| d < b.1) { best = Some((i, d)); }
                        }
                        best.map(|b| b.0)
                    };
                let i = idx.ok_or_else(|| format!("path '{path}': '{tok}' is not available here; choices are: {}", canon.join(", ")))?;
                hist.push(i); id = node.children[i];
            }
        }
    }
    Ok((hist, id))
}

/// The frequency a lock fixes for each action at a node (None = not listed).
fn fixed_actions(game: &Game, id: usize, lock: &NodeLock3) -> Result<Vec<Option<f64>>, String> {
    let node = &game.nodes[id];
    let canon = action_names(game, id);
    let mut fixed: Vec<Option<f64>> = vec![None; canon.len()];
    for (k, &f) in &lock.action_freqs {
        if !(0.0..=1.0).contains(&f) { return Err("node_locks: frequencies must be between 0 and 1".into()); }
        let key = k.to_ascii_lowercase();
        let idx: Vec<usize> = (0..canon.len()).filter(|&a| canon[a] == key || match (&node.actions[a], key.as_str()) {
            (Action::Bet(_), "bet") | (Action::Raise(_), "raise") | (Action::AllIn(_), "jam") | (Action::AllIn(_), "shove") => true,
            (Action::Bet(_) | Action::Raise(_) | Action::AllIn(_), "aggressive") => true,
            _ => false,
        }).collect();
        if idx.is_empty() { return Err(format!("node_locks: '{k}' is not an action at '{}'; choices are: {} (or bet, raise, aggressive)", lock.node, canon.join(", "))); }
        for &a in &idx { fixed[a] = Some(f / idx.len() as f64); }
    }
    let named: f64 = fixed.iter().flatten().sum();
    if named > 1.0 + 1e-6 { return Err("node_locks: the given frequencies add up to more than 1".into()); }
    if fixed.iter().all(|f| f.is_some()) && (named - 1.0).abs() > 0.01 { return Err("node_locks: when every action is listed the frequencies must add up to 1".into()); }
    Ok(fixed)
}

/// The strategy a lock fixes (action * hands + hand); hands it does not cover are left at zero (free).
/// Unlisted actions share what is left in the proportions of `baseline` when given, else equally.
fn lock_strategy(game: &Game, id: usize, lock: &NodeLock3, baseline: Option<&[f32]>) -> Result<Vec<f32>, String> {
    let node = &game.nodes[id];
    let p = node.player; let nh = game.hands[p].len(); let na = node.actions.len();
    let fixed = fixed_actions(game, id, lock)?;
    let selected: Vec<bool> = match lock.hands.as_deref() {
        None | Some("") | Some("all") => vec![true; nh],
        Some(r) => { let w = parse_range(&game.deck, r).map_err(|e| format!("node_locks hands: {e}"))?; game.hands[p].iter().map(|&h| w[h as usize] > 0.0).collect() }
    };
    let named: f64 = fixed.iter().flatten().sum();
    let free: Vec<usize> = (0..na).filter(|&a| fixed[a].is_none()).collect();
    let mut out = vec![0f32; na * nh];
    for h in 0..nh {
        if !selected[h] { continue; }
        let base: Vec<f64> = free.iter().map(|&a| baseline.map(|b| b[a * nh + h] as f64).unwrap_or(1.0)).collect();
        let bs: f64 = base.iter().sum();
        for a in 0..na { if let Some(f) = fixed[a] { out[a * nh + h] = f as f32; } }
        for (j, &a) in free.iter().enumerate() { out[a * nh + h] = ((1.0 - named) * if bs > 1e-9 { base[j] / bs } else { 1.0 / free.len() as f64 }) as f32; }
        if (0..na).all(|a| out[a * nh + h] <= 0.0) { out[h] = 1e-6; }
    }
    Ok(out)
}

/// Lays `over` on top of an existing lock at a node, hand by hand.
fn merge_lock(game: &mut Game, id: usize, over: Vec<f32>) {
    let nh = game.hands[game.nodes[id].player].len(); let na = game.nodes[id].actions.len();
    let mut cur = game.nodes[id].locked.clone().unwrap_or_else(|| vec![0f32; na * nh]);
    for h in 0..nh { if (0..na).any(|a| over[a * nh + h] > 0.0) { for a in 0..na { cur[a * nh + h] = over[a * nh + h]; } } }
    game.set_lock(id, cur);
}

/// Solves `cfg`. With habits, or locks that leave actions unlisted, a normal solve runs first and
/// the returned pair is (normal, Some(locked)); otherwise (the one solve, None).
fn solve_cfg(cfg: &Config, spec: &Spec3, leaks: &[Leak3], locks: &[NodeLock3], prog: &Progress3, pool: &rayon::ThreadPool) -> Result<(Game, Option<Game>, Summary3), String> {
    let names = names_of(spec);
    let mut base = Game::new(cfg.clone(), true)?;
    let mut sum = Summary3 { nodes: base.nodes.len(), combos: [base.hands[0].len(), base.hands[1].len(), base.hands[2].len()], ..Default::default() };
    // where each lock sits, and whether any of them needs the normal solve
    let mut placed: Vec<(usize, &NodeLock3)> = vec![];
    let mut two_pass = !leaks.is_empty();
    for l in locks {
        let (_, id) = resolve_path(&base, &names, &l.node, spec.chips_per_bb)?;
        if base.nodes[id].kind != Kind::Decision { return Err(format!("node_locks: '{}' is not a decision", l.node)); }
        if let Some(p) = &l.player { if *p != names[base.nodes[id].player] { return Err(format!("node_locks: at '{}' it is {}'s decision, not {p}'s", l.node, names[base.nodes[id].player])); } }
        if fixed_actions(&base, id, l)?.iter().any(|f| f.is_none()) { two_pass = true; }
        placed.push((id, l));
    }
    if !two_pass {
        for (id, l) in &placed { let st = lock_strategy(&base, *id, l, None)?; merge_lock(&mut base, *id, st); }
        sum.locked_nodes = placed.len();
    }
    prog.phase.store(1, Ordering::Relaxed);
    prog.iter.store(0, Ordering::Relaxed);
    let t0 = Instant::now();
    let (it, ev, g, cancelled) = pool.install(|| run(&base, spec, prog));
    sum.base_iters = it; sum.base_ev = ev; sum.base_gain_pct = g; sum.base_secs = t0.elapsed().as_secs_f64();
    sum.memory_mb = base.memory_bytes() as f64 / 1e6;
    sum.cancelled = cancelled;
    let mut locked = None;
    if two_pass && !cancelled {
        prog.phase.store(2, Ordering::Relaxed);
        prog.iter.store(0, Ordering::Relaxed);
        let mut lg = Game::new(cfg.clone(), true)?;
        let r = base.cfg.ranges.clone();
        let mut count = 0;
        if !leaks.is_empty() { pool.install(|| lock_walk(&base, &mut lg, 0, &r, leaks, &mut count)); }
        for (id, l) in &placed {
            let st = lock_strategy(&base, *id, l, Some(&base.avg_strategy(*id)))?;
            if lg.nodes[*id].locked.is_none() { count += 1; }
            merge_lock(&mut lg, *id, st);
        }
        let t1 = Instant::now();
        let (it, ev, g, cancelled) = pool.install(|| run(&lg, spec, prog));
        sum.locked = true; sum.locked_iters = it; sum.locked_ev = ev; sum.locked_gain_pct = g;
        sum.locked_secs = t1.elapsed().as_secs_f64(); sum.locked_nodes = count; sum.cancelled = cancelled;
        sum.memory_mb += lg.memory_bytes() as f64 / 1e6;
        locked = Some(lg);
    }
    if let Some(icm) = &base.icm {
        let of = |ev: &[f64; 3]| [icm.share_pct(0, ev[0]), icm.share_pct(1, ev[1]), icm.share_pct(2, ev[2])];
        sum.icm = Some(IcmSummary3 { base_share: of(&sum.base_ev), locked_share: if sum.locked { of(&sum.locked_ev) } else { [0.0; 3] }, split: [icm.split_pct(0), icm.split_pct(1), icm.split_pct(2)], pct_per_chip: icm.per_chip / icm.prize * 100.0 });
    }
    Ok((base, locked, sum))
}

pub fn solve3(spec: &Spec3, prog: &Progress3) -> Result<State3, String> {
    prog.cancel.store(false, Ordering::Relaxed);
    for l in &spec.leaks { if l.player > 2 { return Err("habit player must be 0, 1 or 2".into()); } }
    let pool = rayon::ThreadPoolBuilder::new().num_threads(thread_count(spec)).build().map_err(|e| e.to_string())?;
    let cfg = build_game(spec, false)?.cfg;
    let (base, locked, sum) = solve_cfg(&cfg, spec, &spec.leaks, &spec.node_locks, prog, &pool)?;
    let mut sum = sum;
    sum.can_continue = true;
    Ok(State3 { base: Some(base), locked, summary: Some(sum), spec: Some(spec.clone()), sub: None, parked: None, shelf: vec![] })
}

/// Walks a history and returns the node reached and everyone's reach there.
fn reach_at(game: &Game, history: &[usize]) -> Result<(usize, [Vec<f32>; 3]), String> {
    let mut r = game.cfg.ranges.clone();
    let mut id = 0usize;
    for &a in history {
        let node = &game.nodes[id];
        match node.kind {
            Kind::Chance => {
                let k = node.cards.iter().position(|&c| c as usize == a).ok_or("that card is not part of this solve")?;
                r = game.without_card([&r[0], &r[1], &r[2]], a as u8);
                id = node.children[k];
            }
            Kind::Decision if a < node.actions.len() => {
                let p = node.player; let nh = game.hands[p].len();
                let s = game.avg_strategy(id);
                for (k, &h) in game.hands[p].iter().enumerate() { r[p][h as usize] *= s[a * nh + k]; }
                id = node.children[a];
            }
            _ => return Err("that line does not exist in this tree".into()),
        }
    }
    Ok((id, r))
}

/// A strategy fixed by hand at one decision: the line that leads there (action numbers, and card
/// ids at deals), the chart squares it covers (none = every hand) and a frequency per action.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ManualLock3 {
    pub history: Vec<usize>,
    #[serde(default)]
    pub cells: Vec<usize>,
    /// exact hands ("AhKd") the lock covers, for a group that splits a chart square (flush draws,
    /// say). When given, it is used and `cells` is not.
    #[serde(default)]
    pub hands: Vec<String>,
    pub freqs: Vec<f32>,
}

/// Solves the spot again with hand-made locks in place (on top of the spot's habits and path
/// locks), starting from the normal solve already held in `st`, which is only read. Works on a
/// solve reopened from a file. Returns the locked tree and the updated summary.
pub fn relock3(st: &State3, locks: &[ManualLock3], prog: &Progress3) -> Result<(Game, Summary3), String> { relock3_with(st, locks, prog, true) }

/// As `relock3`, with a say over the habit from the first solve: with `use_habit` false the habit
/// is left out, so the locks are solved on their own against otherwise balanced play.
pub fn relock3_with(st: &State3, locks: &[ManualLock3], prog: &Progress3, use_habit: bool) -> Result<(Game, Summary3), String> { relock3_full(st, locks, prog, use_habit, None) }

/// As `relock3_with`, and with `round = (player, share)` that player's own play is simplified at
/// every decision: each hand drops the actions it takes less than `share` of the time. The others
/// are then solved against it, which prices the simplification.
pub fn relock3_full(st: &State3, locks: &[ManualLock3], prog: &Progress3, use_habit: bool, round: Option<(usize, f32)>) -> Result<(Game, Summary3), String> {
    let (Some(base), Some(spec), Some(old)) = (st.base.as_ref(), st.spec.as_ref(), st.summary.as_ref()) else { return Err("solve a spot first".into()) };
    let mut walk_leaks: Vec<Leak3> = if use_habit { spec.leaks.clone() } else { vec![] };
    if let Some((p, x)) = round { if p > 2 { return Err("the player to simplify must be 0, 1 or 2".into()); } walk_leaks.push(Leak3 { player: p, street: "all".into(), effect: "round".into(), strength: x }); }
    let habit = !walk_leaks.is_empty();
    if locks.is_empty() && !habit && spec.node_locks.is_empty() { return Err("add a lock first".into()); }
    let names = names_of(spec);
    let pool = rayon::ThreadPoolBuilder::new().num_threads(thread_count(spec)).build().map_err(|e| e.to_string())?;
    prog.cancel.store(false, Ordering::Relaxed);
    prog.phase.store(2, Ordering::Relaxed); prog.iter.store(0, Ordering::Relaxed);
    let mut lg = Game::new(base.cfg.clone(), true)?;
    let mut count = 0;
    if habit { let r = base.cfg.ranges.clone(); pool.install(|| lock_walk(base, &mut lg, 0, &r, &walk_leaks, &mut count)); }
    for l in &spec.node_locks {
        let (_, id) = resolve_path(base, &names, &l.node, spec.chips_per_bb)?;
        if base.nodes[id].kind != Kind::Decision { return Err(format!("node_locks: '{}' is not a decision", l.node)); }
        let strat = lock_strategy(base, id, l, Some(&base.avg_strategy(id)))?;
        if lg.nodes[id].locked.is_none() { count += 1; }
        merge_lock(&mut lg, id, strat);
    }
    for l in locks {
        let (id, _) = reach_at(base, &l.history)?;
        let node = &base.nodes[id];
        if node.kind != Kind::Decision { return Err("A lock points at a place where nobody acts.".into()); }
        let (na, nh) = (node.actions.len(), base.hands[node.player].len());
        if l.freqs.len() != na { return Err("A lock has the wrong number of actions for its decision.".into()); }
        let total: f32 = l.freqs.iter().sum();
        if l.freqs.iter().any(|f| !(0.0..=1.0001).contains(f)) || (total - 1.0).abs() > 0.02 { return Err("The percentages in a lock must add up to 100.".into()); }
        let mut strat = vec![0f32; na * nh];
        for (h, &hand) in base.hands[node.player].iter().enumerate() {
            let cards = base.deck.cards[hand as usize];
            let covered = if !l.hands.is_empty() { let name = hand_name(cards); l.hands.iter().any(|x| *x == name) } else { l.cells.is_empty() || l.cells.contains(&grid_index(cards)) };
            if covered {
                for a in 0..na { strat[a * nh + h] = l.freqs[a] / total; }
            }
        }
        if lg.nodes[id].locked.is_none() { count += 1; }
        merge_lock(&mut lg, id, strat);
    }
    let t1 = Instant::now();
    let (it, ev, g, cancelled) = pool.install(|| run(&lg, spec, prog));
    if cancelled && prog.cancel.load(Ordering::Relaxed) { return Err("Solve cancelled".into()); }
    let mut sum = old.clone();
    sum.locked = true; sum.locked_iters = it; sum.locked_ev = ev; sum.locked_gain_pct = g; sum.locked_secs = t1.elapsed().as_secs_f64();
    sum.locked_nodes = count; sum.cancelled = cancelled; sum.error = None;
    sum.memory_mb = (base.memory_bytes() + lg.memory_bytes()) as f64 / 1e6;
    if let (Some(icm), Some(i)) = (&base.icm, sum.icm.as_mut()) { i.locked_share = [icm.share_pct(0, ev[0]), icm.share_pct(1, ev[1]), icm.share_pct(2, ev[2])]; }
    Ok((lg, sum))
}

/// After a flop solve: solves the turn and river exactly (every river card) for one flop line and
/// any turn card, starting from the ranges that reach it. Works when a player has already folded.
pub fn resolve_turn(st: &State3, for_locked: bool, history: &[usize], card: u8, prog: &Progress3) -> Result<Sub, String> {
    let spec = st.spec.as_ref().ok_or("solve a spot first")?;
    let g = if for_locked { st.locked.as_ref() } else { st.base.as_ref() }.ok_or("solve a spot first")?;
    let (id, r) = reach_at(g, history)?;
    let node = &g.nodes[id];
    if node.kind != Kind::Chance || g.board_len(node) != 3 { return Err("an exact turn solve starts where the flop betting ends".into()); }
    if g.cfg.board.contains(&card) { return Err("that card is already on the board".into()); }
    let nr = g.without_card([&r[0], &r[1], &r[2]], card);
    for p in 0..3 { if !node.folded[p] && nr[p].iter().all(|&x| x <= 0.0) { return Err("this line is never played in the flop solve, so there are no ranges to continue from".into()); } }
    let mut cfg = g.cfg.clone();
    cfg.board.push(card);
    cfg.pot = g.cfg.pot + node.invested.iter().sum::<f64>();
    let mut stacks = [0.0; 3];
    for p in 0..3 { stacks[p] = (g.stacks[p] - node.invested[p]).max(0.0); }
    cfg.extra.stacks = Some(stacks);
    cfg.extra.folded = node.folded;
    // the removed lines carry on from where this point sits among them
    if node.cuts_at == NO_CUTS { cfg.extra.removed.clear(); cfg.extra.added.clear(); cfg.extra.removed_start = 0; } else { cfg.extra.removed_start = node.cuts_at; }
    cfg.river_cards = 0;
    cfg.ranges = nr;
    let mut sp = spec.clone();
    sp.accuracy_pct = sp.accuracy_pct.min(0.3); sp.max_iter = 300; sp.max_seconds = 0.0;
    prog.cancel.store(false, Ordering::Relaxed);
    prog.phase.store(1, Ordering::Relaxed); prog.iter.store(0, Ordering::Relaxed); prog.max_iter.store(sp.max_iter as u32, Ordering::Relaxed); prog.gain_milli_pct.store(100_000, Ordering::Relaxed);
    let pool = rayon::ThreadPoolBuilder::new().num_threads(thread_count(spec)).build().map_err(|e| e.to_string())?;
    // habits carry on into the turn and river when continuing the habit solve
    let leaks: Vec<Leak3> = if for_locked { spec.leaks.clone() } else { vec![] };
    let (base, locked, summary) = solve_cfg(&cfg, &sp, &leaks, &[], prog, &pool)?;
    let mut prefix = history.to_vec(); prefix.push(card as usize);
    Ok(Sub { for_locked, prefix, base, locked, summary })
}

// ---------- reviewing a hand that was played ----------

/// One thing that happened after the start of the solve in the hand being reviewed.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct Review3Step {
    /// "action" or "card"
    pub kind: String,
    /// who acted: the player's number in the solve, 0 to 2
    #[serde(default)]
    pub who: usize,
    /// fold | check | call | bet | raise
    #[serde(default)]
    pub verb: String,
    /// bets and raises: the player's total on this street after the action, in the solve's chips
    #[serde(default)]
    pub to: f64,
    /// cards: "7h"
    #[serde(default)]
    pub card: String,
}

/// One decision of the hand set against the solve. The same shape as the two-player review's row.
#[derive(Serialize, Clone, Debug, Default)]
pub struct Review3Row {
    /// the line that leads to this decision (for jumping there on the result page)
    pub history: Vec<usize>,
    pub street: String,
    pub board: Vec<String>,
    pub pot: f64,
    pub player: usize,
    /// whether this was the reviewed player's decision
    pub hero: bool,
    pub actions: Vec<String>,
    /// the action in the solve that stands for what was done
    pub chosen: usize,
    /// what was done, as the hand history has it, when the solve has no action of exactly that size
    pub played_as: Option<String>,
    /// hero rows: how often the solve takes each action with this exact hand, and what each is worth
    pub freqs: Vec<f64>,
    pub evs: Vec<f64>,
    pub best: usize,
    /// what the action taken gives up against the best one, in the solve's chips (0 when it is the best or tied)
    pub loss: f64,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Review3 {
    pub rows: Vec<Review3Row>,
    pub total_loss: f64,
    /// set when the hand leaves what the solve covers before its end, with the reason
    pub stopped: Option<String>,
    /// set when it stopped at a turn card the flop solve did not deal: solving that card exactly lets the review go on
    pub needs_turn: Option<NeedsTurn>,
    /// rows from this one on come from an exact turn solve
    pub exact_from: Option<usize>,
}

/// Where a review stopped for want of a turn card, and what solving that card needs.
#[derive(Serialize, Clone, Debug, Default)]
pub struct NeedsTurn {
    /// the flop line that leads to the card
    pub history: Vec<usize>,
    pub card: usize,
    pub card_text: String,
    /// which of the steps given was the card
    pub step: usize,
    /// what each player had put in by then
    pub invested: [f64; 3],
}

/// Follows a played hand through a three-player solve and prices each of `hero`'s decisions for
/// the exact hand held: what every action is worth, how often the solve takes it, and what the
/// action actually taken gave up. An action's worth is the hand's value just after taking it,
/// against the other two players' ranges as they stand at the decision.
pub fn review3(game: &Game, hero: usize, hand: &str, steps: &[Review3Step]) -> Result<Review3, String> {
    if hero > 2 { return Err("no such player".into()); }
    let (c1, c2) = parse_hand(hand).map_err(|_| "The review needs the two cards that were held, like AsKd.".to_string())?;
    let mut out = Review3::default();
    let mut r = game.cfg.ranges.clone();
    let mut id = 0usize;
    let mut history: Vec<usize> = vec![];
    let mut board: Vec<String> = game.cfg.board.iter().map(|&c| card_str(c)).collect();
    let k = game.hands[hero].iter().position(|&h| { let c = game.deck.cards[h as usize]; (c.0 == c1 && c.1 == c2) || (c.0 == c2 && c.1 == c1) });
    for (step_no, st) in steps.iter().enumerate() {
        let node = &game.nodes[id];
        if matches!(node.kind, Kind::FoldEnd | Kind::Showdown) { out.stopped = Some("The solve ends the hand before the hand history does (a fold or an all-in call in the solve).".into()); break; }
        if st.kind == "card" {
            let card = parse_card(st.card.trim()).map_err(|_| format!("'{}' is not a card", st.card))?;
            if node.kind != Kind::Chance { out.stopped = Some("The hand history deals a card where the solve still has betting to do: the two disagree on the bets before it.".into()); break; }
            if card == c1 || card == c2 || board.contains(&card_str(card)) { out.stopped = Some(format!("The {} cannot come in this solve (it is in a hand or on the board).", st.card)); break; }
            let Some(n) = node.cards.iter().position(|&c| c == card) else {
                if board.len() == 3 {
                    out.stopped = Some(format!("The {} was not one of the turn cards this flop solve dealt (a three-player flop solve deals a sample of them). Solving that turn exactly lets the review go on.", st.card));
                    out.needs_turn = Some(NeedsTurn { history: history.clone(), card: card as usize, card_text: st.card.trim().to_string(), step: step_no, invested: node.invested });
                } else {
                    out.stopped = Some(format!("The {} was not one of the river cards this solve dealt. To review the river, start the spot on the river with that card on the board.", st.card));
                }
                break;
            };
            r = game.without_card([&r[0], &r[1], &r[2]], card);
            board.push(card_str(card)); history.push(card as usize); id = node.children[n];
            continue;
        }
        if node.kind == Kind::Chance { out.stopped = Some("The hand history has more betting where the solve deals the next card: the two disagree on the bets before it.".into()); break; }
        let player = node.player;
        if player != st.who { out.stopped = Some("The hand history and the solve disagree about whose turn it is. This happens when a bet in the hand was much smaller or larger than any size in the solve, or when a player the solve has all-in still had chips.".into()); break; }
        let acts = &node.actions;
        let find = |want: &dyn Fn(&Action) -> bool| acts.iter().position(|a| want(a));
        // the solve counts chips from its start; the hand history counts them within the street
        let target = st.to + node.base;
        let (chosen, played_as) = match st.verb.as_str() {
            "fold" => (find(&|a| matches!(a, Action::Fold)), None),
            "check" => (find(&|a| matches!(a, Action::Check)), None),
            "call" => (find(&|a| matches!(a, Action::Call)), None),
            _ => {
                let mut best: Option<(usize, f64)> = None;
                for (i, a) in acts.iter().enumerate() {
                    let amt = match a { Action::Bet(x) | Action::Raise(x) | Action::AllIn(x) => *x, _ => continue };
                    let d = (amt - target).abs();
                    if best.map_or(true, |b| d < b.1) { best = Some((i, d)); }
                }
                match best {
                    Some((i, d)) => (Some(i), if d > 0.5 + 0.02 * st.to.abs() { Some(format!("{} to {}", if st.verb == "raise" { "raise" } else { "bet" }, st.to)) } else { None }),
                    None => (None, None),
                }
            }
        };
        let Some(chosen) = chosen else { out.stopped = Some(format!("The solve has no way to {} at this point, so the review stops here.", if st.verb == "bet" || st.verb == "raise" { "bet or raise" } else { st.verb.as_str() })); break };
        let nh = game.hands[player].len(); let na = acts.len();
        let s = game.avg_strategy(id);
        let mut row = Review3Row {
            history: history.clone(), street: match board.len() { 3 => "flop".into(), 4 => "turn".into(), _ => "river".into() }, board: board.clone(),
            pot: game.cfg.pot + node.invested.iter().sum::<f64>(), player, hero: player == hero,
            actions: acts.iter().map(|a| a.label()).collect(), chosen, played_as, ..Default::default()
        };
        if player == hero {
            let Some(k) = k else { out.stopped = Some("This hand is not in the range the solve gives this player, so its decisions cannot be priced. Widen the range in the setup to include it.".into()); break };
            let h = game.hands[hero][k] as usize;
            if game.cfg.ranges[hero][h] <= 0.0 { out.stopped = Some("This hand is not in the range the solve gives this player, so its decisions cannot be priced. Widen the range in the setup to include it.".into()); break; }
            if !game.hands[hero].iter().any(|&x| r[hero][x as usize] > 0.0) { out.stopped = Some("The solve never gets to this point: an action before it is one the solve never takes, so there is nothing sound to compare with from here on.".into()); break; }
            if r[hero][h] <= 1e-6 { out.stopped = Some("From here on the solve no longer holds this hand: at an earlier decision it always plays it another way, and a solve cannot price a hand it never has. To study this line anyway, lock that earlier decision to what was done and solve again.".into()); break; }
            let z = game.reach_sum(hero, &r[(hero + 1) % 3], &r[(hero + 2) % 3]);
            if z[k] <= 0.0 { out.stopped = Some("The other players' ranges leave no hands that can be held alongside this one here, so it cannot be priced.".into()); break; }
            row.freqs = (0..na).map(|a| s[a * nh + k] as f64).collect();
            row.evs = (0..na).map(|a| {
                // best play from there on: the solve has no sound later strategy for a hand it never brings down a line
                let cfv = game.walk(node.children[a], hero, [&r[0], &r[1], &r[2]], Mode::BestResponse);
                cfv[k] as f64 / z[k] as f64 + node.invested[hero]
            }).collect();
            row.best = (0..na).max_by(|&a, &b| row.evs[a].partial_cmp(&row.evs[b]).unwrap_or(std::cmp::Ordering::Equal)).unwrap_or(0);
            row.loss = (row.evs[row.best] - row.evs[chosen]).max(0.0);
            out.total_loss += row.loss;
        }
        out.rows.push(row);
        for (i, &h) in game.hands[player].iter().enumerate() { r[player][h as usize] *= s[chosen * nh + i]; }
        history.push(chosen); id = node.children[chosen];
    }
    Ok(out)
}

/// A bet or raise the solve hardly uses, found by `rare3`.
#[derive(Serialize, Clone, Debug)]
pub struct RareLine3 {
    /// the line to give `Spec3::removed_lines` to solve without it
    pub edit: String,
    /// the same line in words ("Check, Bet 20")
    pub label: String,
    pub player: usize,
    pub street: String,
    /// how often the action is taken when its decision is reached, over all cards, 0 to 1
    pub used: f64,
    /// how often its decision is reached at all, 0 to 1
    pub reached: f64,
}

/// Every bet, raise and all-in the solved game takes less than `threshold` of the time at its
/// decision, counted over every turn and river card in the tree. An action below a removed one
/// is not listed separately. Lines are numbered against the full tree, so a list found on a tree
/// that already has lines removed can be added to the earlier list.
pub fn rare3(game: &Game, threshold: f64) -> Vec<RareLine3> {
    struct Seen { reach: f64, used: Vec<f64>, actions: Vec<Action>, nums: Vec<usize>, player: usize, board_len: usize, words: Vec<String> }
    fn go(game: &Game, id: usize, r: [Vec<f32>; 3], reach: f64, line: Vec<usize>, words: Vec<String>, seen: &mut HashMap<Vec<usize>, Seen>) {
        let node = &game.nodes[id];
        match node.kind {
            Kind::FoldEnd | Kind::Showdown => {}
            Kind::Chance => {
                let total: f64 = node.weights.iter().map(|&w| w as f64).sum();
                for (k, &c) in node.cards.iter().enumerate() {
                    let share = if total > 0.0 { node.weights[k] as f64 / total } else { 0.0 };
                    if reach * share < 1e-7 { continue; }
                    go(game, node.children[k], game.without_card([&r[0], &r[1], &r[2]], c), reach * share, line.clone(), words.clone(), seen);
                }
            }
            Kind::Decision => {
                let p = node.player; let nh = game.hands[p].len(); let na = node.actions.len();
                let s = game.avg_strategy(id);
                let z = game.reach_sum(p, &r[(p + 1) % 3], &r[(p + 2) % 3]);
                let (mut total, mut freq) = (0f64, vec![0f64; na]);
                for (k, &h) in game.hands[p].iter().enumerate() {
                    let w = r[p][h as usize] as f64 * z[k];
                    total += w;
                    for a in 0..na { freq[a] += w * s[a * nh + k] as f64; }
                }
                if total > 0.0 { for f in freq.iter_mut() { *f /= total; } }
                let nums = game.full_numbers(id);
                let e = seen.entry(line.clone()).or_insert_with(|| Seen { reach: 0.0, used: vec![0.0; na], actions: node.actions.clone(), nums: nums.clone(), player: p, board_len: game.board_len(node), words: words.clone() });
                e.reach += reach;
                for a in 0..na { e.used[a] += reach * freq[a]; }
                for a in 0..na {
                    if reach * freq[a] < 1e-7 { continue; } // a branch nobody takes adds nothing to any count
                    let mut nr = r.clone();
                    for (k, &h) in game.hands[p].iter().enumerate() { nr[p][h as usize] *= s[a * nh + k]; }
                    let mut l = line.clone(); l.push(nums[a]);
                    let mut w = words.clone(); w.push(node.actions[a].label());
                    go(game, node.children[a], nr, reach * freq[a], l, w, seen);
                }
            }
        }
    }
    let mut seen: HashMap<Vec<usize>, Seen> = HashMap::new();
    go(game, 0, game.cfg.ranges.clone(), 1.0, vec![], vec![], &mut seen);
    let mut out: Vec<(Vec<usize>, RareLine3)> = vec![];
    for (line, e) in &seen {
        if e.reach <= 0.0 { continue; }
        for (a, act) in e.actions.iter().enumerate() {
            if !matches!(act, Action::Bet(_) | Action::Raise(_) | Action::AllIn(_)) { continue; }
            let share = e.used[a] / e.reach;
            if share >= threshold { continue; }
            let mut full = line.clone(); full.push(e.nums[a]);
            let mut words = e.words.clone(); words.push(act.label());
            out.push((full.clone(), RareLine3 { edit: full.iter().map(|n| n.to_string()).collect::<Vec<_>>().join("-"), label: words.join(", "), player: e.player,
                street: match e.board_len { 3 => "flop".into(), 4 => "turn".into(), _ => "river".into() }, used: share, reached: e.reach }));
        }
    }
    // shortest first, and drop any line that sits below another one being removed
    out.sort_by(|a, b| a.0.len().cmp(&b.0.len()).then(a.0.cmp(&b.0)));
    let mut kept: Vec<(Vec<usize>, RareLine3)> = vec![];
    for (line, r) in out { if !kept.iter().any(|(k, _)| line.len() > k.len() && line[..k.len()] == k[..]) { kept.push((line, r)); } }
    kept.into_iter().map(|(_, r)| r).collect()
}

pub fn grid_index(cards: (u8, u8)) -> usize {
    let (a, b) = cards;
    let (ra, rb) = ((a / 4) as usize, (b / 4) as usize);
    let (hi, lo) = if ra >= rb { (ra, rb) } else { (rb, ra) };
    let (r_hi, r_lo) = (12 - hi, 12 - lo);
    if hi == lo { r_hi * 13 + r_hi } else if a % 4 == b % 4 { r_hi * 13 + r_lo } else { r_lo * 13 + r_hi }
}

/// 169-cell chart (AA top-left) of how much of each hand class a range text contains.
pub fn range_grid(range: &str) -> Result<Vec<f32>, String> {
    let deck = Deck::new();
    let w = parse_range(&deck, range)?;
    let mut sum = vec![0f32; 169]; let mut cnt = vec![0f32; 169];
    for (i, &c) in deck.cards.iter().enumerate() { let g = grid_index(c); sum[g] += w[i]; cnt[g] += 1.0; }
    Ok(sum.iter().zip(cnt.iter()).map(|(s, c)| s / c).collect())
}

fn hand_name(c: (u8, u8)) -> String { format!("{}{}", card_str(c.1), card_str(c.0)) }

/// Reads a hand such as "AsKd" for following through a result.
pub fn parse_hand(hand: &str) -> Result<(u8, u8), String> {
    let h = hand.trim();
    if h.len() != 4 || !h.is_ascii() { return Err("Enter a hand like AsKd".into()); }
    let (a, b) = (parse_card(&h[..2]).map_err(|_| "Enter a hand like AsKd".to_string())?, parse_card(&h[2..]).map_err(|_| "Enter a hand like AsKd".to_string())?);
    if a == b { return Err("Pick two different cards".into()); }
    Ok((a, b))
}

pub fn node_view(game: &Game, history: &[usize], with_ev: bool) -> Result<NodeView3, String> { node_view_tracked(game, history, with_ev, None) }

/// The node view, with one exact hand of one player followed as well.
pub fn node_view_tracked(game: &Game, history: &[usize], with_ev: bool, track: Option<(usize, (u8, u8))>) -> Result<NodeView3, String> {
    let mut r = game.cfg.ranges.clone();
    let mut id = 0usize;
    let mut board: Vec<String> = game.cfg.board.iter().map(|&c| card_str(c)).collect();
    let mut line_freq = 1.0f64;
    let mut edit_line: Vec<String> = vec![];
    for &a in history {
        let node = &game.nodes[id];
        if node.kind == Kind::Decision && a < node.actions.len() { edit_line.push(game.full_numbers(id)[a].to_string()); }
        if node.kind == Kind::Chance {
            let k = node.cards.iter().position(|&c| c as usize == a).ok_or("that card is not part of this solve")?;
            r = game.without_card([&r[0], &r[1], &r[2]], a as u8);
            board.push(card_str(a as u8));
            id = node.children[k];
            continue;
        }
        if node.kind != Kind::Decision || a >= node.actions.len() { return Err("that line does not exist in this tree".into()); }
        let p = node.player; let nh = game.hands[p].len();
        let s = game.avg_strategy(id);
        let (mut before, mut after) = (0f64, 0f64);
        for (k, &h) in game.hands[p].iter().enumerate() { before += r[p][h as usize] as f64; r[p][h as usize] *= s[a * nh + k]; after += r[p][h as usize] as f64; }
        line_freq *= if before > 0.0 { after / before } else { 0.0 };
        id = game.nodes[id].children[a];
    }
    let (kind, inv, folded, player, dealt, blen) = { let n = &game.nodes[id]; (n.kind, n.invested, n.folded, n.player, n.dealt, game.board_len(n)) };
    let mut v = NodeView3 { curves: vec![vec![]; 3], pot: game.cfg.pot + inv.iter().sum::<f64>(), invested: inv, folded, stack: game.cfg.stack, board, has_ev: with_ev, line_frequency: line_freq, edit_line: edit_line.join("-"), street_base: game.nodes[id].base,
        stacks: [(game.stacks[0] - inv[0]).max(0.0), (game.stacks[1] - inv[1]).max(0.0), (game.stacks[2] - inv[2]).max(0.0)],
        street: match blen { 3 => "flop".into(), 4 => "turn".into(), _ => "river".into() }, ..Default::default() };
    let mut per_hand: Vec<(Vec<f64>, Vec<f32>, Vec<f32>)> = vec![]; // (weight, ev, equity) per player
    for p in 0..3 {
        v.range_combos[p] = r[p].iter().map(|&x| x as f64).sum();
        let z = game.reach_sum(p, &r[(p + 1) % 3], &r[(p + 2) % 3]);
        let cfv = if with_ev { game.walk(id, p, [&r[0], &r[1], &r[2]], Mode::Average) } else { vec![0.0; game.hands[p].len()] };
        let eq = game.equity(dealt, p, [&r[0], &r[1], &r[2]], folded);
        v.curves[p] = game.hands[p].iter().enumerate().filter_map(|(k, &h)| { let wt = r[p][h as usize] as f64 * z[k] as f64; if wt > 1e-9 { Some([eq[k] as f32, wt as f32]) } else { None } }).collect();
        let nh = game.hands[p].len();
        let mut w = vec![0f64; nh]; let mut evh = vec![0f32; nh];
        let (mut zs, mut es, mut qs) = (0f64, 0f64, 0f64);
        for (k, &h) in game.hands[p].iter().enumerate() {
            let rw = r[p][h as usize] as f64;
            w[k] = rw * z[k];
            evh[k] = if z[k] > 0.0 { (cfv[k] as f64 / z[k] + inv[p]) as f32 } else { 0.0 };
            zs += w[k]; es += rw * cfv[k] as f64; qs += w[k] * eq[k] as f64;
        }
        if zs > 0.0 && !folded[p] { v.ev[p] = es / zs + inv[p]; v.equity[p] = qs / zs; }
        // rescale weights so they add up to the number of combos still in the range
        let scale = if zs > 0.0 { v.range_combos[p] / zs } else { 0.0 };
        for x in w.iter_mut() { *x *= scale; }
        per_hand.push((w, evh, eq));
    }
    if let Some((tp, (c1, c2))) = track {
        if tp > 2 { return Err("no such player".into()); }
        let mut t = Tracked3 { player: tp, folded: folded[tp], ..Default::default() };
        let mut shown: Vec<u8> = game.cfg.board.clone(); for &c in &dealt { if c != 255 { shown.push(c); } }
        t.blocked = shown.contains(&c1) || shown.contains(&c2);
        let k = game.hands[tp].iter().position(|&h| { let c = game.deck.cards[h as usize]; (c.0 == c1 && c.1 == c2) || (c.0 == c2 && c.1 == c1) });
        if let (Some(k), false) = (k, t.blocked) {
            let h = game.hands[tp][k] as usize;
            let (now, start) = (r[tp][h] as f64, game.cfg.ranges[tp][h] as f64);
            if start > 0.0 { t.left = now / start; }
            t.in_range = now > 1e-6 && !t.folded;
            if t.in_range {
                t.equity = per_hand[tp].2[k] as f64;
                t.ev = per_hand[tp].1[k] as f64;
                if kind == Kind::Decision && player == tp {
                    t.acting = true;
                    let (na, nh) = (game.nodes[id].actions.len(), game.hands[tp].len());
                    let s = game.avg_strategy(id);
                    t.freqs = (0..na).map(|a| s[a * nh + k] as f64).collect();
                }
            }
        }
        v.tracked = Some(t);
    }
    match kind {
        Kind::FoldEnd => { v.kind = "terminal".into(); v.result = "fold".into(); v.winner = player; return Ok(v); }
        Kind::Showdown => { v.kind = "terminal".into(); v.result = "showdown".into(); return Ok(v); }
        Kind::Chance => {
            v.kind = "chance".into();
            v.cards = game.nodes[id].cards.iter().map(|&c| (card_str(c), c as usize)).collect();
            v.cards_possible = 52 - blen;
            return Ok(v);
        }
        Kind::Decision => {}
    }
    v.kind = "player".into();
    v.player = player;
    v.action_names = action_names(game, id);
    let node = &game.nodes[id];
    v.locked = node.locked.is_some();
    for a in &node.actions {
        v.actions.push(a.label());
        v.action_amounts.push(match a { Action::Bet(x) | Action::Raise(x) | Action::AllIn(x) => *x, _ => 0.0 });
    }
    let na = node.actions.len(); let nh = game.hands[player].len();
    let s = game.avg_strategy(id);
    let (w, evh, eq) = &per_hand[player];
    let total: f64 = w.iter().sum();
    let mut grid: Vec<Cell3> = (0..169).map(|_| Cell3 { freqs: vec![0.0; na], ..Default::default() }).collect();
    let names = ["Strong (65%+ equity)", "Medium (35-65%)", "Weak (under 35%)"];
    let mut buckets: Vec<Bucket3> = names.iter().map(|n| Bucket3 { name: n.to_string(), share: 0.0, freqs: vec![0.0; na] }).collect();
    v.action_freqs = vec![0.0; na];
    let mut shown: Vec<u8> = game.cfg.board.clone(); for &c in &dealt { if c != 255 { shown.push(c); } }
    for &c in game.deck.cards.iter() { if !shown.contains(&c.0) && !shown.contains(&c.1) { grid[grid_index(c)].full += 1.0; } }
    for k in 0..nh {
        let wt = w[k]; if wt <= 1e-9 { continue; }
        let cards = game.deck.cards[game.hands[player][k] as usize];
        let gi = grid_index(cards);
        let fr: Vec<f64> = (0..na).map(|a| s[a * nh + k] as f64).collect();
        let b = if eq[k] >= 0.65 { 0 } else if eq[k] >= 0.35 { 1 } else { 2 };
        let c = &mut grid[gi];
        c.weight += wt; c.equity += eq[k] as f64 * wt; c.ev += evh[k] as f64 * wt;
        buckets[b].share += wt;
        for a in 0..na { c.freqs[a] += fr[a] * wt; buckets[b].freqs[a] += fr[a] * wt; v.action_freqs[a] += fr[a] * wt; }
        if wt > 0.0005 { v.combos.push(Combo3 { hand: hand_name(cards), cell: gi, weight: wt, freqs: fr, equity: eq[k] as f64, ev: evh[k] as f64 }); }
    }
    for c in grid.iter_mut() { if c.weight > 0.0 { c.equity /= c.weight; c.ev /= c.weight; for f in c.freqs.iter_mut() { *f /= c.weight; } } }
    for b in buckets.iter_mut() { if b.share > 0.0 { for f in b.freqs.iter_mut() { *f /= b.share; } } b.share = if total > 0.0 { b.share / total } else { 0.0 }; }
    if total > 0.0 { for f in v.action_freqs.iter_mut() { *f /= total; } }
    v.grid = grid; v.buckets = buckets;
    Ok(v)
}

// What the app's commands do, kept here so the desktop app and the development server share it.
impl Slots3 {
    /// Solves `spec` into a slot, replacing what it held.
    pub fn solve(&self, slot: Option<u32>, spec: &Spec3, prog: &Progress3) -> Summary3 {
        let st = self.get(slot);
        st.write().unwrap().clear();
        match solve3(spec, prog) {
            Ok(out) => { let summary = out.summary.clone().unwrap_or_default(); *st.write().unwrap() = out; prog.phase.store(4, Ordering::Relaxed); summary }
            Err(e) => { prog.phase.store(5, Ordering::Relaxed); Summary3 { error: Some(e), ..Default::default() } }
        }
    }
    pub fn node(&self, slot: Option<u32>, locked: bool, history: &[usize], ev: bool) -> Result<NodeView3, String> {
        self.awake(slot)?.read().unwrap().view(locked, history, ev)
    }
    /// A played hand priced against the solve in a slot (see `review3`). Where the hand's turn card was
    /// not in the flop solve and that turn has been solved exactly, the review goes on inside the exact solve.
    pub fn review(&self, slot: Option<u32>, locked: bool, hero: usize, hand: &str, steps: &[Review3Step]) -> Result<Review3, String> {
        let st = self.awake(slot)?; let st = st.read().unwrap();
        st.review(locked, hero, hand, steps)
    }
    /// The trainer: see `drill::deal3`, `drill::step3`, `drill::price3`.
    pub fn drill_deal(&self, slot: Option<u32>, locked: bool, start: &[usize], hero: usize, seed: u64, fixed: &str) -> Result<crate::drill::Deal3, String> {
        let st = self.awake(slot)?; let st = st.read().unwrap();
        crate::drill::deal3(st.pick(locked)?, start, hero, seed, fixed)
    }
    pub fn drill_step(&self, slot: Option<u32>, locked: bool, history: &[usize], hero: usize, hands: &[String; 3], seed: u64) -> Result<crate::drill::Step3, String> {
        let st = self.awake(slot)?; let st = st.read().unwrap();
        crate::drill::step3(st.pick(locked)?, history, hero, hands, seed)
    }
    pub fn drill_price(&self, slot: Option<u32>, locked: bool, history: &[usize], hand: &str) -> Result<crate::drill::Price3, String> {
        let st = self.awake(slot)?; let st = st.read().unwrap();
        crate::drill::price3(st.pick(locked)?, history, hand)
    }
    /// The rarely used bets and raises of the normal solve in a slot.
    pub fn rare(&self, slot: Option<u32>, threshold: f64) -> Result<Vec<RareLine3>, String> {
        let st = self.awake(slot)?; let st = st.read().unwrap();
        Ok(rare3(st.base.as_ref().ok_or("solve a spot first")?, threshold.clamp(0.0, 0.99)))
    }
    /// The node view with one exact hand of `player` followed (see `Tracked3`). An empty hand follows nothing.
    pub fn node_with_hand(&self, slot: Option<u32>, locked: bool, history: &[usize], ev: bool, player: usize, hand: &str) -> Result<NodeView3, String> {
        let track = if hand.trim().is_empty() { None } else { Some((player, parse_hand(hand)?)) };
        self.awake(slot)?.read().unwrap().view_tracked(locked, history, ev, track)
    }
    /// After a flop solve: solves one turn card exactly from the ranges that reach it.
    pub fn resolve(&self, slot: Option<u32>, locked: bool, history: &[usize], card: u8, prog: &Progress3) -> Summary3 {
        let fail = |e: String| { prog.phase.store(5, Ordering::Relaxed); Summary3 { error: Some(e), ..Default::default() } };
        let st = match self.awake(slot) { Ok(s) => s, Err(e) => return fail(e) };
        st.write().unwrap().sub = None; // free the previous exact solve before starting the next one
        let out = { let g = st.read().unwrap(); resolve_turn(&g, locked, history, card, prog) };
        match out {
            Ok(sub) => { let summary = sub.summary.clone(); st.write().unwrap().sub = Some(sub); prog.phase.store(4, Ordering::Relaxed); summary }
            Err(e) => fail(e),
        }
    }
    /// Solves again with hand-made locks, with or without the first solve's habit, and optionally
    /// with one player's play simplified (`round`), reusing the normal solve.
    pub fn relock(&self, slot: Option<u32>, locks: &[ManualLock3], habit: bool, round: Option<(usize, f32)>, prog: &Progress3) -> Summary3 {
        let st = match self.awake(slot) { Ok(s) => s, Err(e) => { prog.phase.store(5, Ordering::Relaxed); return Summary3 { error: Some(e), ..Default::default() } } };
        {
            // free the previous locked solve (and any exact turn solve built on it) before making the next
            let mut g = st.write().unwrap();
            g.locked = None;
            if g.sub.as_ref().map_or(false, |s| s.for_locked) { g.sub = None; }
            if let Some(s) = g.summary.as_mut() { s.locked = false; }
        }
        let out = { let g = st.read().unwrap(); relock3_full(&g, locks, prog, habit, round) };
        match out {
            Ok((game, summary)) => { let mut g = st.write().unwrap(); g.locked = Some(game); g.summary = Some(summary.clone()); prog.phase.store(4, Ordering::Relaxed); summary }
            Err(e) => { prog.phase.store(5, Ordering::Relaxed); let mut s = st.read().unwrap().summary.clone().unwrap_or_default(); s.error = Some(e); s }
        }
    }
    /// Takes the slot's normal solve further (see `continue3`). On failure the old summary comes back with the reason.
    pub fn further(&self, slot: Option<u32>, accuracy_pct: f64, more_iters: u32, prog: &Progress3) -> Summary3 {
        let fail = |st: &State3, e: String| { prog.phase.store(5, Ordering::Relaxed); let mut s = st.summary.clone().unwrap_or_default(); s.error = Some(e); s };
        let st = match self.awake(slot) { Ok(s) => s, Err(e) => return fail(&State3::default(), e) };
        let mut g = st.write().unwrap();
        match continue3(&mut g, accuracy_pct, more_iters, prog) {
            Ok(s) => { prog.phase.store(4, Ordering::Relaxed); s }
            Err(e) => fail(&g, e),
        }
    }
    /// Puts a slot's solves aside in `path`.
    pub fn shelve(&self, slot: Option<u32>, id: u32, room: u64) -> Result<Summary3, String> { Ok(self.awake(slot)?.write().unwrap().shelve(id, room)) }
    pub fn unshelve(&self, slot: Option<u32>, id: u32, keep: Option<u32>, room: u64) -> Result<Summary3, String> { self.awake(slot)?.write().unwrap().unshelve(id, keep, room) }
    pub fn unshelf(&self, slot: Option<u32>, id: u32) -> Summary3 { self.get(slot).write().unwrap().unshelf(id) }
    pub fn park(&self, slot: u32, path: &Path) -> Result<(), String> { self.get(Some(slot)).write().unwrap().park(path) }
}

/// Takes the normal solve further: to `accuracy_pct`, or `more_iters` more steps, whichever comes
/// first. The solver's working numbers are still in memory after a solve, so this simply carries
/// on. Any locked solve and any exact turn solve were built on the old answer and are dropped.
pub fn continue3(st: &mut State3, accuracy_pct: f64, more_iters: u32, prog: &Progress3) -> Result<Summary3, String> {
    let (Some(base), Some(spec), Some(old)) = (st.base.as_ref(), st.spec.as_ref(), st.summary.as_ref()) else { return Err("solve a spot first".into()) };
    if !base.allocated { return Err("This solve was opened from a file, which keeps the answer but not the solver's working numbers, so it cannot be taken further. Solve the spot again from Study a spot.".into()); }
    let mut sp = spec.clone();
    sp.accuracy_pct = accuracy_pct; sp.max_iter = old.base_iters.saturating_add(more_iters.max(1)); sp.max_seconds = 0.0;
    let pool = rayon::ThreadPoolBuilder::new().num_threads(thread_count(spec)).build().map_err(|e| e.to_string())?;
    prog.cancel.store(false, Ordering::Relaxed);
    prog.phase.store(1, Ordering::Relaxed);
    let t0 = Instant::now();
    let (it, ev, g, cancelled) = pool.install(|| run_from(base, &sp, prog, old.base_iters));
    let mut sum = old.clone();
    sum.base_iters = it; sum.base_ev = ev; sum.base_gain_pct = g; sum.base_secs += t0.elapsed().as_secs_f64();
    sum.cancelled = cancelled; sum.locked = false; sum.locked_nodes = 0; sum.error = None; sum.can_continue = true;
    sum.memory_mb = base.memory_bytes() as f64 / 1e6;
    if let (Some(icm), Some(i)) = (&base.icm, sum.icm.as_mut()) { i.base_share = [icm.share_pct(0, ev[0]), icm.share_pct(1, ev[1]), icm.share_pct(2, ev[2])]; i.locked_share = [0.0; 3]; }
    st.locked = None; st.sub = None; st.shelf.clear();
    let mut sum = sum; sum.shelf.clear();
    st.summary = Some(sum.clone());
    Ok(sum)
}

impl State3 {
    /// Writes the solves to `path` and frees their memory; `wake` reads them back. The working
    /// numbers go too, so a solve put aside can still be taken further afterwards.
    pub fn park(&mut self, path: &Path) -> Result<(), String> {
        if self.base.is_none() || self.parked.is_some() { return Ok(()); }
        crate::save::park_file(self, path)?;
        self.base = None; self.locked = None; self.sub = None;
        // sets kept aside are not written to disk: they are solved again when asked for
        self.shelf.clear(); if let Some(s) = self.summary.as_mut() { s.shelf.clear(); }
        self.parked = Some(path.to_path_buf());
        Ok(())
    }
    pub fn wake(&mut self) -> Result<(), String> {
        let Some(path) = self.parked.clone() else { return Ok(()) };
        let back = crate::save::unpark_file(&path)?;
        self.base = back.base; self.locked = back.locked; self.sub = back.sub;
        self.parked = None;
        let _ = std::fs::remove_file(&path); // the next put-aside writes a fresh one
        Ok(())
    }
    /// Keeps the locked solve on screen aside under `id` and leaves the normal solve alone on screen.
    /// `room` is the memory free on the machine: with too little for another solve beside it, the
    /// locked solve is dropped instead and its set has to be solved again when it is wanted.
    pub fn shelve(&mut self, id: u32, room: u64) -> Summary3 {
        let Some(mut summary) = self.summary.clone() else { return Summary3::default() };
        if let Some(game) = self.locked.take() {
            let sub = if self.sub.as_ref().map_or(false, |s| s.for_locked) { self.sub.take() } else { None };
            self.shelf.retain(|x| x.id != id);
            if room >= 2 * game.memory_bytes() as u64 {
                self.shelf.push(Shelved3 { id, game, summary: summary.clone(), sub });
                while self.shelf.len() > SHELF3_MAX { self.shelf.remove(0); }
            }
        }
        summary.locked = false; summary.locked_nodes = 0; summary.error = None;
        summary.shelf = self.shelf.iter().map(|x| x.id).collect();
        self.summary = Some(summary.clone());
        summary
    }
    /// Shows a locked solve that was kept aside. `keep` keeps the one on screen aside under that number first.
    pub fn unshelve(&mut self, id: u32, keep: Option<u32>, room: u64) -> Result<Summary3, String> {
        let at = self.shelf.iter().position(|x| x.id == id).ok_or("That set of locks has to be solved again: its solve was not kept.")?;
        let x = self.shelf.remove(at);
        match keep { Some(k) if k != id => { self.shelve(k, room.saturating_add(x.game.memory_bytes() as u64)); } _ => { self.locked = None; if self.sub.as_ref().map_or(false, |s| s.for_locked) { self.sub = None; } } }
        let mut summary = x.summary;
        if let Some(now) = self.summary.as_ref() { summary.base_ev = now.base_ev; summary.base_gain_pct = now.base_gain_pct; summary.base_secs = now.base_secs; summary.base_iters = now.base_iters; }
        summary.shelf = self.shelf.iter().map(|x| x.id).collect();
        summary.error = None;
        self.locked = Some(x.game);
        if x.sub.is_some() { self.sub = x.sub; }
        self.summary = Some(summary.clone());
        Ok(summary)
    }
    /// Drops one locked solve that was kept aside.
    pub fn unshelf(&mut self, id: u32) -> Summary3 {
        self.shelf.retain(|x| x.id != id);
        if let Some(s) = self.summary.as_mut() { s.shelf = self.shelf.iter().map(|x| x.id).collect(); }
        self.summary.clone().unwrap_or_default()
    }
    /// Frees everything, including a file on disk.
    pub fn clear(&mut self) {
        if let Some(p) = self.parked.take() { let _ = std::fs::remove_file(p); }
        *self = State3::default();
    }

    /// Memory held by the solves kept for browsing (released when the next solve starts).
    pub fn held_bytes(&self) -> u64 {
        let sub = self.sub.as_ref().map_or(0, |s| s.base.memory_bytes() + s.locked.as_ref().map_or(0, |g| g.memory_bytes())) as u64;
        [self.base.as_ref(), self.locked.as_ref()].iter().flatten().map(|g| g.memory_bytes() as u64).sum::<u64>() + sub + self.shelf.iter().map(|x| x.game.memory_bytes() as u64).sum::<u64>()
    }

    pub fn view(&self, locked: bool, history: &[usize], with_ev: bool) -> Result<NodeView3, String> { self.view_tracked(locked, history, with_ev, None) }
    /// The normal solve, or the locked one when asked for and there is one.
    pub fn pick(&self, locked: bool) -> Result<&Game, String> {
        (if locked { self.locked.as_ref().or(self.base.as_ref()) } else { self.base.as_ref() }).ok_or_else(|| "solve a spot first".to_string())
    }

    /// A played hand priced against this solve; see `Slots3::review`.
    pub fn review(&self, locked: bool, hero: usize, hand: &str, steps: &[Review3Step]) -> Result<Review3, String> {
        let g = if locked { self.locked.as_ref().or(self.base.as_ref()) } else { self.base.as_ref() };
        let mut out = review3(g.ok_or("solve a spot first")?, hero, hand, steps)?;
        let (Some(need), Some(sub)) = (out.needs_turn.clone(), self.sub.as_ref()) else { return Ok(out) };
        let mut prefix = need.history.clone(); prefix.push(need.card);
        if sub.for_locked != locked || sub.prefix != prefix { return Ok(out); }
        let sg = if locked { sub.locked.as_ref().unwrap_or(&sub.base) } else { &sub.base };
        let rest = review3(sg, hero, hand, &steps[need.step + 1..])?;
        out.exact_from = Some(out.rows.len());
        for mut row in rest.rows {
            // values need no shift: in both solves an action's worth is what the hand takes out of the whole pot
            let mut h = prefix.clone(); h.extend(row.history); row.history = h;
            out.rows.push(row);
        }
        out.total_loss += rest.total_loss; out.stopped = rest.stopped; out.needs_turn = None;
        Ok(out)
    }

    pub fn view_tracked(&self, locked: bool, history: &[usize], with_ev: bool, track: Option<(usize, (u8, u8))>) -> Result<NodeView3, String> {
        // inside an exact turn re-solve, answer from it
        if let Some(sub) = &self.sub {
            let n = sub.prefix.len();
            if sub.for_locked == locked && history.len() >= n && history[..n] == sub.prefix[..] {
                let g = if locked { sub.locked.as_ref().unwrap_or(&sub.base) } else { &sub.base };
                let mut v = node_view_tracked(g, &history[n..], with_ev, track)?;
                v.exact = true;
                return Ok(v);
            }
        }
        let g = if locked { self.locked.as_ref() } else { self.base.as_ref() };
        node_view_tracked(g.ok_or("solve a spot first")?, history, with_ev, track)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The followed hand reports the same numbers as that hand's row in the full list, at its own
    /// decision; away from its decision it has a value and no frequencies; cards on the board,
    /// hands outside the range and bad text are told apart.
    #[test]
    fn a_followed_hand_matches_its_row_in_the_full_list() {
        let spec = Spec3 {
            ranges: ["99-22,A9s-A2s,KTs+,QTs+,ATo+,KQo".into(), "TT-22,AJs-A2s,KTs+,QJs,AQo+".into(), "AA-22,AKs-A2s,K9s+,QTs+,AKo-ATo,KJo+".into()],
            board: "Kh9s6d4c2s".into(), pot: 30.0, stack: 60.0, bet_sizes: "66%".into(), raise_sizes: "60%".into(), max_raises: 1, allin_spr: 1.0, threads: 1,
            accuracy_pct: 0.0, max_iter: 60, ..Default::default()
        };
        let st = solve3(&spec, &Progress3::default()).unwrap();
        let root = st.view(false, &[], true).unwrap();
        assert_eq!(root.kind, "player");
        assert!(root.tracked.is_none());
        let p = root.player;
        // every hand in the list, followed one at a time
        let mut seen = 0;
        for c in root.combos.iter().step_by(7) {
            let t = st.view_tracked(false, &[], true, Some((p, parse_hand(&c.hand).unwrap()))).unwrap().tracked.unwrap();
            assert!(t.in_range && t.acting && !t.blocked && !t.folded, "{}", c.hand);
            assert_eq!(t.freqs, c.freqs, "{}", c.hand);
            assert!((t.equity - c.equity).abs() < 1e-6 && (t.ev - c.ev).abs() < 1e-4, "{}", c.hand);
            assert!((t.left - 1.0).abs() < 1e-6);
            seen += 1;
        }
        assert!(seen > 5);
        // the cards the other way round are the same hand
        let name = &root.combos[0].hand; let flipped = format!("{}{}", &name[2..], &name[..2]);
        let (a, b) = (st.view_tracked(false, &[], false, Some((p, parse_hand(name).unwrap()))).unwrap().tracked.unwrap(), st.view_tracked(false, &[], false, Some((p, parse_hand(&flipped).unwrap()))).unwrap().tracked.unwrap());
        assert_eq!(a.freqs, b.freqs);
        // another player's hand at this node: a value, no decision
        let after = st.view(false, &[0], true).unwrap();
        assert_eq!(after.kind, "player");
        let other = &after.combos[0];
        let seat = after.player;
        let t = st.view_tracked(false, &[], true, Some((seat, parse_hand(&other.hand).unwrap()))).unwrap().tracked.unwrap();
        assert!(seat != p && t.in_range && !t.acting && t.freqs.is_empty() && t.equity > 0.0);
        // one step on, a hand has as much left as it played that action
        let c = root.combos.iter().find(|c| c.freqs[0] > 0.2 && c.freqs[0] < 0.8).or(root.combos.first()).unwrap();
        let t = st.view_tracked(false, &[0], false, Some((p, parse_hand(&c.hand).unwrap()))).unwrap().tracked.unwrap();
        assert!((t.left - c.freqs[0]).abs() < 1e-5, "{} left against {} played", t.left, c.freqs[0]);
        // a card on the board, a hand outside the range, text that is not a hand
        let t = st.view_tracked(false, &[], false, Some((p, parse_hand("KhAs").unwrap()))).unwrap().tracked.unwrap();
        assert!(t.blocked && !t.in_range);
        let t = st.view_tracked(false, &[], false, Some((p, parse_hand("7c3h").unwrap()))).unwrap().tracked.unwrap();
        assert!(!t.blocked && !t.in_range && t.left == 0.0);
        assert!(parse_hand("AsAs").is_err() && parse_hand("Ax").is_err() && parse_hand("AsK").is_err() && parse_hand("Zs2d").is_err());
        assert!(st.view_tracked(false, &[], false, Some((3, (0, 1)))).is_err());
    }

    /// Every betting line of a tree as words, cards left out.
    fn lines_of(g: &Game) -> std::collections::BTreeSet<String> {
        fn go(g: &Game, id: usize, line: String, out: &mut std::collections::BTreeSet<String>) {
            let n = &g.nodes[id];
            match n.kind {
                Kind::Chance => for &c in &n.children { go(g, c, line.clone(), out) },
                Kind::Decision => for (a, &c) in n.children.iter().enumerate() { let l = format!("{line}/{}", n.actions[a].label()); out.insert(l.clone()); go(g, c, l, out); },
                _ => {}
            }
        }
        let mut out = Default::default(); go(g, 0, String::new(), &mut out); out
    }

    /// A size added at one decision appears there and nowhere else, keeps every other action's
    /// number, has the usual replies below it, and survives saving and removing other lines.
    #[test]
    fn a_size_added_at_one_decision_changes_only_that_decision() {
        let spec = |removed: Vec<&str>, added: Vec<&str>| Spec3 {
            ranges: ["99-22,A9s-A2s,KTs+,QTs+,ATo+,KQo".into(), "TT-22,AJs-A2s,KTs+,QJs,AQo+".into(), "AA-22,AKs-A2s,K9s+,QTs+,AKo-ATo,KJo+".into()],
            board: "Kh9s6d4c".into(), pot: 30.0, stack: 200.0, bet_sizes: "33%,75%".into(), raise_sizes: "60%".into(), max_raises: 1, allin_spr: 0.0, threads: 1,
            turn_cards: 1, river_cards: 1, accuracy_pct: 0.0, max_iter: 6, removed_lines: removed.iter().map(|x| x.to_string()).collect(), added_sizes: added.iter().map(|x| x.to_string()).collect(), ..Default::default()
        };
        let plain = build_game(&spec(vec![], vec![]), true).unwrap();
        // after a check, the second player gets a bet of 45
        let v = node_view(&plain, &[0], false).unwrap();
        assert_eq!(v.edit_line, "0");
        let more = build_game(&spec(vec![], vec!["0+45"]), true).unwrap();
        let (a, b) = (lines_of(&plain), lines_of(&more));
        assert!(a.is_subset(&b), "nothing that was there goes away");
        let new: Vec<&String> = b.difference(&a).collect();
        assert!(!new.is_empty() && new.iter().all(|l| l.starts_with("/Check/Bet 45")));
        // it sits in size order, is numbered 200, and the usual actions keep their numbers
        let id = more.nodes[0].children[0];
        let labels: Vec<String> = more.nodes[id].actions.iter().map(|x| x.label()).collect();
        assert_eq!(labels, vec!["Check", "Bet 10", "Bet 23", "Bet 45"], "{labels:?}");
        assert_eq!(more.full_numbers(id), vec![0, 1, 2, 200]);
        assert_eq!(node_view(&more, &[0, 3], false).unwrap().edit_line, "0-200");
        // a line below the added bet can take a size of its own, and a usual bet can still be removed by its old number
        let both = build_game(&spec(vec!["0-1"], vec!["0+45", "0-200+150"]), false).unwrap();
        let l = lines_of(&both);
        assert!(l.contains("/Check/Bet 45/Raise to 150") && !l.iter().any(|x| x.starts_with("/Check/Bet 10")) && l.contains("/Check/Bet 23"));
        // a size that is already there, or more than the stack, adds nothing new
        assert_eq!(lines_of(&build_game(&spec(vec![], vec!["0+23"]), false).unwrap()), a);
        let shove = build_game(&spec(vec![], vec!["0+5000"]), false).unwrap();
        assert!(lines_of(&shove).contains("/Check/All-in 200"));
        // text that is not a size is refused
        for bad in ["0", "0+", "0+x", "x+5", "0+-4"] { assert!(build_game(&spec(vec![], vec![bad]), false).is_err(), "{bad}"); }
        // a saved tree comes back the same, and it solves
        let cfg: Config = serde_json::from_slice(&serde_json::to_vec(&both.cfg).unwrap()).unwrap();
        assert_eq!(lines_of(&Game::new(cfg, false).unwrap()), l);
        let st = solve3(&spec(vec![], vec!["0+45"]), &Progress3::default()).unwrap();
        let v = node_view(st.base.as_ref().unwrap(), &[0], true).unwrap();
        assert_eq!(v.actions.len(), 4);
        assert!((v.action_freqs.iter().sum::<f64>() - 1.0).abs() < 1e-3);
    }

    /// Removing the rarely used bets gives the same tree without exactly those lines and what
    /// lies below them, on every card; a second list found on the smaller tree adds to the first;
    /// and an exact turn solve cut out of a flop tree leaves the same lines out.
    #[test]
    fn removed_lines_leave_the_tree_and_nothing_else() {
        let spec = |board: &str, removed: Vec<String>| Spec3 {
            ranges: ["99-22,A9s-A2s,KTs+,QTs+,ATo+,KQo".into(), "TT-22,AJs-A2s,KTs+,QJs,AQo+".into(), "AA-22,AKs-A2s,K9s+,QTs+,AKo-ATo,KJo+".into()],
            board: board.into(), pot: 30.0, stack: 100.0, bet_sizes: "33%,75%".into(), raise_sizes: "60%".into(), max_raises: 1, allin_spr: 1.0, threads: 1,
            turn_cards: 1, river_cards: 1, accuracy_pct: 0.0, max_iter: 20, removed_lines: removed, ..Default::default()
        };
        let prog = Progress3::default();
        // a turn start, so each line exists on many river cards
        let st = solve3(&spec("Kh9s6d4c", vec![]), &prog).unwrap();
        let full = st.base.as_ref().unwrap();
        assert!(rare3(full, 0.0).is_empty(), "nothing is used less than never");
        let rare = rare3(full, 0.2);
        assert!(!rare.is_empty(), "a 30-step solve of two sizes should leave something under 20%");
        for r in &rare { assert!(r.used < 0.2 && r.reached > 0.0 && !r.label.is_empty()); }
        // no listed line sits below another
        for a in &rare { for b in &rare { assert!(a.edit == b.edit || !b.edit.starts_with(&format!("{}-", a.edit))); } }
        let edits: Vec<String> = rare.iter().map(|r| r.edit.clone()).collect();
        let small = build_game(&spec("Kh9s6d4c", edits.clone()), false).unwrap();
        let gone: Vec<String> = rare.iter().map(|r| format!("/{}", r.label.replace(", ", "/"))).collect();
        let want: std::collections::BTreeSet<String> = lines_of(full).into_iter().filter(|l| !gone.iter().any(|g| l == g || l.starts_with(&format!("{g}/")))).collect();
        assert_eq!(lines_of(&small), want);
        assert!(small.nodes.len() < full.nodes.len());
        // the smaller tree solves, and what it lists next is numbered against the full tree
        let st2 = solve3(&spec("Kh9s6d4c", edits.clone()), &prog).unwrap();
        let more = rare3(st2.base.as_ref().unwrap(), 0.35);
        if let Some(m) = more.first() {
            let mut both = edits.clone(); both.push(m.edit.clone());
            let smaller = build_game(&spec("Kh9s6d4c", both), false).unwrap();
            let gone2 = format!("/{}", m.label.replace(", ", "/"));
            let want2: std::collections::BTreeSet<String> = lines_of(&small).into_iter().filter(|l| *l != gone2 && !l.starts_with(&format!("{gone2}/"))).collect();
            assert_eq!(lines_of(&smaller), want2);
        }
        // text that is not a line is refused
        assert!(build_game(&spec("Kh9s6d4c", vec!["x-1".into()]), false).is_err());
        assert!(build_game(&spec("Kh9s6d4c", vec!["".into()]), false).is_err());
        // a saved tree comes back the same
        let cfg: Config = serde_json::from_slice(&serde_json::to_vec(&small.cfg).unwrap()).unwrap();
        assert_eq!(lines_of(&Game::new(cfg, false).unwrap()), lines_of(&small));
        // a flop tree: remove a turn bet, then cut an exact turn solve out of it after check, check, check
        let spec = |board: &str, removed: Vec<String>| Spec3 {
            ranges: ["AA-JJ,AKs".into(), "TT-88,AQs".into(), "KK-QQ,AKo".into()],
            board: board.into(), pot: 30.0, stack: 40.0, bet_sizes: "50%".into(), raise_sizes: "60%".into(), max_raises: 1, allin_spr: 0.0, threads: 1,
            turn_cards: 1, river_cards: 1, accuracy_pct: 0.0, max_iter: 3, removed_lines: removed, ..Default::default()
        };
        let flop = solve3(&spec("Kh9s6d", vec![]), &prog).unwrap();
        let fg = flop.base.as_ref().unwrap();
        let turn_id = { let mut id = 0; for _ in 0..3 { id = fg.nodes[id].children[0]; } assert!(fg.nodes[id].kind == Kind::Chance); fg.nodes[id].children[0] };
        let tn = &fg.nodes[turn_id];
        let bet = tn.actions.iter().position(|a| matches!(a, Action::Bet(_))).unwrap();
        let label = tn.actions[bet].label();
        let cut = solve3(&spec("Kh9s6d", vec![format!("0-0-0-{bet}")]), &prog).unwrap();
        let cg = cut.base.as_ref().unwrap();
        assert!(!lines_of(cg).contains(&format!("/Check/Check/Check/{label}")) && lines_of(fg).contains(&format!("/Check/Check/Check/{label}")));
        let card = cg.nodes[{ let mut id = 0; for _ in 0..3 { id = cg.nodes[id].children[0]; } id }].cards[0];
        let sub = resolve_turn(&cut, false, &[0, 0, 0], card, &prog).unwrap();
        let first: Vec<String> = sub.base.nodes[0].actions.iter().map(|a| a.label()).collect();
        let whole = resolve_turn(&flop, false, &[0, 0, 0], card, &prog).unwrap();
        let first_whole: Vec<String> = whole.base.nodes[0].actions.iter().map(|a| a.label()).collect();
        assert_eq!(first.len() + 1, first_whole.len(), "{first:?} against {first_whole:?}");
    }

    /// The review prices a hand's actions so that they add up: weighted by how often the solve
    /// takes each, the actions' values give the hand's value at that decision; folding is worth
    /// nothing; the best action gives up nothing. It follows bets by nearest size and says so,
    /// and it stops with a reason when the hand leaves the solve.
    #[test]
    fn a_reviewed_hand_is_priced_consistently() {
        let spec = Spec3 {
            ranges: ["99-22,A9s-A2s,KTs+,QTs+,ATo+,KQo".into(), "TT-22,AJs-A2s,KTs+,QJs,AQo+".into(), "AA-22,AKs-A2s,K9s+,QTs+,AKo-ATo,KJo+".into()],
            board: "Kh9s6d4c2s".into(), pot: 30.0, stack: 60.0, bet_sizes: "66%".into(), raise_sizes: "60%".into(), max_raises: 1, allin_spr: 1.0, threads: 1,
            accuracy_pct: 0.0, max_iter: 80, ..Default::default()
        };
        let st = solve3(&spec, &Progress3::default()).unwrap();
        let g = st.base.as_ref().unwrap();
        let root = st.view(false, &[], true).unwrap();
        let first = root.player;
        let bet = g.nodes[0].actions.iter().position(|a| matches!(a, Action::Bet(_))).unwrap();
        let bet_to = match g.nodes[0].actions[bet] { Action::Bet(x) => x, _ => unreachable!() };
        let step = |who: usize, verb: &str, to: f64| Review3Step { kind: "action".into(), who, verb: verb.into(), to, ..Default::default() };
        // the first player bets; the next player is the one reviewed, with each of several hands
        let facing = st.view(false, &[bet], true).unwrap();
        let hero = facing.player;
        assert!(hero != first && facing.kind == "player");
        let mut checked = 0;
        for c in facing.combos.iter().filter(|c| c.weight > 0.01).step_by(5) {
            let call = facing.actions.iter().position(|a| a == "Call").unwrap();
            let rv = review3(g, hero, &c.hand, &[step(first, "bet", bet_to), step(hero, "call", 0.0)]).unwrap();
            assert!(rv.stopped.is_none(), "{:?}", rv.stopped);
            assert_eq!(rv.rows.len(), 2);
            assert!(!rv.rows[0].hero && rv.rows[0].chosen == bet && rv.rows[0].played_as.is_none() && rv.rows[0].freqs.is_empty());
            let row = &rv.rows[1];
            assert!(row.hero && row.chosen == call && row.history == vec![bet] && row.street == "river");
            assert_eq!(row.freqs, c.freqs, "{}", c.hand);
            // the actions' values, weighted by how often each is taken, are the hand's value here
            let mixed: f64 = row.freqs.iter().zip(&row.evs).map(|(f, e)| f * e).sum();
            assert!((mixed - c.ev).abs() < 0.02 + 0.002 * c.ev.abs(), "{}: {} against {}", c.hand, mixed, c.ev);
            let fold = facing.actions.iter().position(|a| a == "Fold").unwrap();
            assert!(row.evs[fold].abs() < 1e-3, "folding is worth {}", row.evs[fold]);
            assert!(row.loss >= 0.0 && (row.loss - (row.evs[row.best] - row.evs[call])).abs() < 1e-9 && (rv.total_loss - row.loss).abs() < 1e-9);
            let best = review3(g, hero, &c.hand, &[step(first, "bet", bet_to), step(hero, ["fold", "call", "raise"][row.best.min(2)], 1e9)]).unwrap();
            if best.rows.len() == 2 && best.rows[1].chosen == row.best { assert_eq!(best.total_loss, 0.0); }
            checked += 1;
        }
        assert!(checked >= 4);
        let hand = facing.combos.iter().find(|c| c.weight > 0.01).unwrap().hand.clone();
        // a bet of another size is read as the nearest one, and the row says what was really done
        let off = review3(g, hero, &hand, &[step(first, "bet", bet_to * 0.6), step(hero, "call", 0.0)]).unwrap();
        assert_eq!(off.rows[0].chosen, bet); assert!(off.rows[0].played_as.as_deref().unwrap().starts_with("bet to "));
        // the wrong player, a card where betting goes on, a hand outside the range: each stops with a reason
        let wrong = review3(g, hero, &hand, &[step(hero, "check", 0.0)]).unwrap();
        assert!(wrong.rows.is_empty() && wrong.stopped.as_deref().unwrap().contains("whose turn"));
        let card = review3(g, hero, &hand, &[Review3Step { kind: "card".into(), card: "7c".into(), ..Default::default() }]).unwrap();
        assert!(card.stopped.as_deref().unwrap().contains("still has betting"));
        let out_of_range = review3(g, hero, "7c3h", &[step(first, "bet", bet_to), step(hero, "call", 0.0)]).unwrap();
        assert!(out_of_range.rows.len() == 1 && out_of_range.stopped.as_deref().unwrap().contains("not in the range"));
        assert!(review3(g, hero, "zz", &[]).is_err() && review3(g, 3, &hand, &[]).is_err());
        // a hand the solve always folds to the bet is not priced after a call it never makes
        if let Some(f) = facing.combos.iter().find(|c| c.weight > 0.01 && c.freqs[facing.actions.iter().position(|a| a == "Call").unwrap()] < 1e-7 && c.freqs.iter().skip(2).all(|&x| x < 1e-7)) {
            let third = st.view(false, &[bet, 1], false).unwrap();
            if third.kind == "player" && third.player != hero {
                let rv = review3(g, hero, &f.hand, &[step(first, "bet", bet_to), step(hero, "call", 0.0), step(third.player, "call", 0.0)]).unwrap();
                assert!(rv.stopped.is_none() && rv.rows.len() == 3 && rv.rows[1].loss >= 0.0);
            }
        }
    }

    /// A review that stops at a turn card the flop solve did not deal goes on once that turn is solved exactly.
    #[test]
    fn a_review_goes_on_inside_an_exact_turn_solve() {
        let spec = Spec3 {
            ranges: ["AA-JJ,AKs".into(), "TT-88,AQs".into(), "KK-QQ,AKo".into()],
            board: "Kh9s6d".into(), pot: 30.0, stack: 40.0, bet_sizes: "50%".into(), raise_sizes: "60%".into(), max_raises: 1, allin_spr: 0.0, threads: 1,
            turn_cards: 1, river_cards: 1, accuracy_pct: 0.0, max_iter: 3, ..Default::default()
        };
        let prog = Progress3::default();
        let mut st = solve3(&spec, &prog).unwrap();
        let g = st.base.as_ref().unwrap();
        let order: Vec<usize> = { let mut id = 0; let mut v = vec![]; for _ in 0..3 { v.push(g.nodes[id].player); id = g.nodes[id].children[0]; } v };
        let chance = { let mut id = 0; for _ in 0..3 { id = g.nodes[id].children[0]; } id };
        assert!(g.nodes[chance].kind == Kind::Chance);
        let missing = (0u8..52).find(|c| !g.cfg.board.contains(c) && !g.nodes[chance].cards.contains(c) && card_str(*c) != "As" && card_str(*c) != "Ad").expect("a sampled flop solve leaves some turn cards out");
        let step = |who: usize, verb: &str| Review3Step { kind: "action".into(), who, verb: verb.into(), ..Default::default() };
        let hero = order[0];
        let hand = { let v = st.view(false, &[], false).unwrap(); v.combos.iter().find(|c| c.freqs[0] > 0.5 && !c.hand.contains(&card_str(missing))).unwrap().hand.clone() };
        let steps = vec![step(order[0], "check"), step(order[1], "check"), step(order[2], "check"), Review3Step { kind: "card".into(), card: card_str(missing), ..Default::default() }, step(order[0], "check")];
        let before = st.review(false, hero, &hand, &steps).unwrap();
        let need = before.needs_turn.clone().expect("the card is outside the sample");
        assert_eq!((need.history.clone(), need.card, need.step), (vec![0, 0, 0], missing as usize, 3));
        assert!(before.rows.len() == 3 && before.exact_from.is_none());
        let sub = resolve_turn(&st, false, &[0, 0, 0], missing, &prog).unwrap();
        st.sub = Some(sub);
        let after = st.review(false, hero, &hand, &steps).unwrap();
        assert!(after.needs_turn.is_none() && after.exact_from == Some(3), "{:?}", after.stopped);
        assert_eq!(after.rows.len(), 4);
        let row = &after.rows[3];
        assert!(row.hero && row.street == "turn" && row.history == vec![0, 0, 0, missing as usize] && !row.evs.is_empty());
        // the same figures as the node view of the exact solve at that point
        let v = st.view_tracked(false, &row.history, true, Some((hero, parse_hand(&hand).unwrap()))).unwrap();
        assert!(v.exact);
        let t = v.tracked.unwrap();
        assert_eq!(t.freqs, row.freqs);
        let mixed: f64 = row.freqs.iter().zip(&row.evs).map(|(f, e)| f * e).sum();
        assert!((mixed - t.ev).abs() < 0.05, "{} against {}", mixed, t.ev);
        let fold = row.actions.iter().position(|a| a == "Fold");
        if let Some(f) = fold { assert!(row.evs[f].abs() < 1e-3); }
        assert!((after.total_loss - (before.total_loss + row.loss)).abs() < 1e-9);
    }
}
