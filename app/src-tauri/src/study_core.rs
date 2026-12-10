// Guided "Study" backend: one-call solve of a baseline spot, optional
// leak profile applied as node locks across the whole tree, and simple
// beginner-friendly node views (action mix, 13x13 grid, strength buckets).
//
// Copyright (C) 2026 contributors. Licensed under AGPL-3.0-or-later,
// same as the upstream desktop-postflop / postflop-solver projects.

use postflop_solver::*;
use plib::Solved;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use std::time::Instant;
use std::collections::HashMap;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

#[cfg(feature = "zstd")]
const SAVE_LEVEL: Option<i32> = Some(3);
#[cfg(not(feature = "zstd"))]
const SAVE_LEVEL: Option<i32> = None;

#[derive(Default)]
pub struct StudyProgress {
    pub phase: AtomicU8, // 0 idle, 1 baseline, 2 building locks, 3 locked solve, 4 done, 5 error/cancelled
    pub iter: AtomicU32,
    pub max_iter: AtomicU32,
    pub expl_milli_pct: AtomicU32, // exploitability in 1/1000 of a percent of the pot
    pub cancel: AtomicBool,
}

#[derive(Default)]
pub struct StudyState {
    pub base: Option<PostFlopGame>,
    pub locked: Option<PostFlopGame>,
    pub summary: Option<StudySummary>,
    pub base_file: Option<PathBuf>,
    pub locked_file: Option<PathBuf>,
    pub swap_mode: bool,
    pub cache: HashMap<(bool, Vec<usize>), NodeView>,
    pub confidence: f32,
    /// a library file on screen: the flop read from the file, turns solved when asked for
    pub lib: Option<plib::LibGame>,
    /// which result tab this solve belongs to; its files on disk live in a folder of their own
    pub slot: u32,
    /// locked solves put aside so the page can switch between several lock sets without solving again
    pub shelf: Vec<Shelved>,
}

/// One locked solve put aside on disk, with what the summary said about it.
pub struct Shelved { pub id: u32, pub file: PathBuf, pub summary: StudySummary, pub weight: f32 }
/// How many locked solves are kept aside for one result; the oldest goes when another is added.
pub const SHELF_MAX: usize = 6;

/// Every two-player solve the app holds: one per result tab, plus slot 0 for work that is not
/// shown (the flop report, quick estimates). Each slot is locked on its own, so reading one result
/// never waits on another being solved.
#[derive(Default)]
pub struct Slots { map: Mutex<HashMap<u32, Arc<Mutex<StudyState>>>> }

impl Slots {
    pub fn get(&self, slot: Option<u32>) -> Arc<Mutex<StudyState>> {
        let n = slot.unwrap_or(0);
        self.map.lock().unwrap().entry(n).or_insert_with(|| Arc::new(Mutex::new(StudyState { slot: n, ..Default::default() }))).clone()
    }
    /// Frees a slot's solve and its files.
    pub fn drop_slot(&self, slot: u32) {
        let st = self.map.lock().unwrap().remove(&slot);
        if let Some(st) = st { st.lock().unwrap().reset(); }
    }
    pub fn reset_all(&self) {
        let all: Vec<_> = self.map.lock().unwrap().drain().map(|(_, v)| v).collect();
        for st in all { st.lock().unwrap().reset(); }
    }
    /// Memory held by every slot that is not busy right now.
    pub fn held_bytes(&self) -> u64 {
        let all: Vec<_> = self.map.lock().unwrap().values().cloned().collect();
        all.iter().map(|st| st.try_lock().map(|s| s.held_bytes()).unwrap_or(0)).sum()
    }
    /// (slot, bytes held in memory, parked on disk) for every slot with a solve.
    pub fn status(&self) -> Vec<(u32, u64, bool)> {
        let all: Vec<_> = self.map.lock().unwrap().iter().map(|(k, v)| (*k, v.clone())).collect();
        let mut out: Vec<(u32, u64, bool)> = all.iter().filter_map(|(k, st)| st.try_lock().ok().filter(|s| s.summary.is_some()).map(|s| (*k, s.held_bytes(), s.parked()))).collect();
        out.sort();
        out
    }
}

/// The folder for one slot's files on disk (a parked solve, the working numbers for continuing).
pub fn slot_dir(slot: u32) -> PathBuf {
    let d = work_dir().join(format!("slot-{slot}"));
    let _ = std::fs::create_dir_all(&d);
    d
}

/// What `view` answers when a library file's turn card has not been solved yet. The screen then
/// asks for that turn to be solved (`solve_turn`) and looks again.
pub const TURN_NOT_SOLVED: &str = "TURN_NOT_SOLVED";

/// Per-process scratch folder for parked solves, so two open copies never collide.
/// Folders left behind by copies that are no longer running are removed after a day.
pub fn work_dir() -> PathBuf {
    let root = std::env::temp_dir().join("pontiac-solver");
    let d = root.join(format!("run-{}", std::process::id()));
    if !d.exists() {
        if let Ok(rd) = std::fs::read_dir(&root) {
            for e in rd.flatten() {
                let old = e
                    .metadata()
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .map(|age| age.as_secs() > 24 * 3600)
                    .unwrap_or(false);
                if old {
                    let _ = std::fs::remove_dir_all(e.path());
                }
            }
        }
    }
    let _ = std::fs::create_dir_all(&d);
    d
}

impl StudyState {
    /// Memory held by the solves kept for browsing (released when the next solve starts).
    pub fn held_bytes(&self) -> u64 {
        [self.base.as_ref(), self.locked.as_ref()].iter().flatten().map(|g| g.memory_usage().1).sum::<u64>() + self.lib.as_ref().map_or(0, |l| l.held_bytes())
    }

    /// Forgets every locked solve put aside (they belong to the normal solve that is about to change).
    pub fn clear_shelf(&mut self) {
        for x in self.shelf.drain(..) { let _ = std::fs::remove_file(&x.file); }
        if let Some(s) = self.summary.as_mut() { s.shelf.clear(); }
    }
    /// Puts the locked solve on screen aside under `id`, leaving the normal solve alone on screen.
    pub fn shelve(&mut self, id: u32) -> Result<StudySummary, String> {
        let mut summary = self.summary.clone().ok_or("No solved game yet")?;
        if self.lib.is_some() { return Err("A library file keeps one set of locks at a time.".into()); }
        if !summary.locked || (self.locked.is_none() && self.locked_file.is_none()) { return Ok(summary); }
        let path = slot_dir(self.slot).join(format!("set-{id}.bin"));
        match (self.locked.take(), self.locked_file.take()) {
            (g, Some(f)) => { drop(g); if f != path { let _ = std::fs::remove_file(&path); std::fs::rename(&f, &path).map_err(|e| format!("Could not put the locked solve aside: {e}"))?; } }
            (Some(g), None) => { if let Err(e) = save_data_to_file(&g, "", &path, None) { self.locked = Some(g); return Err(format!("Could not put the locked solve aside on disk: {e}")); } }
            (None, None) => unreachable!(),
        }
        self.shelf.retain(|x| x.id != id);
        self.shelf.push(Shelved { id, file: path, summary: summary.clone(), weight: self.confidence });
        while self.shelf.len() > SHELF_MAX { let old = self.shelf.remove(0); let _ = std::fs::remove_file(&old.file); }
        self.cache.retain(|k, _| !k.0);
        summary.locked = false; summary.locked_nodes = 0; summary.turn_lock = None; summary.error = None;
        summary.shelf = self.shelf.iter().map(|x| x.id).collect();
        self.summary = Some(summary.clone());
        Ok(summary)
    }
    /// Brings a locked solve that was put aside back on screen. `keep` puts the one on screen aside
    /// under that number first; without it the one on screen is dropped.
    pub fn unshelve(&mut self, id: u32, keep: Option<u32>) -> Result<StudySummary, String> {
        if !self.shelf.iter().any(|x| x.id == id) { return Err("That set of locks has to be solved again: its solve was not kept.".into()); }
        if let Some(k) = keep { if k != id { self.shelve(k)?; } }
        let at = self.shelf.iter().position(|x| x.id == id).ok_or("That set of locks has to be solved again: its solve was not kept.")?;
        let x = self.shelf.remove(at);
        self.locked = None;
        if let Some(f) = self.locked_file.take() { let _ = std::fs::remove_file(f); }
        self.cache.retain(|k, _| !k.0);
        let mut summary = x.summary;
        // the normal solve's own figures are the ones in hand now
        if let Some(now) = self.summary.as_ref() { summary.base_ev = now.base_ev; summary.base_expl_pct = now.base_expl_pct; summary.base_secs = now.base_secs; summary.swap_mode = now.swap_mode; summary.can_continue = now.can_continue; }
        summary.shelf = self.shelf.iter().map(|x| x.id).collect();
        summary.error = None;
        self.locked_file = Some(x.file);
        self.confidence = x.weight;
        self.summary = Some(summary.clone());
        if let Err(e) = self.game(true) {
            // the file could not be read: the set has to be solved again
            if let Some(f) = self.locked_file.take() { let _ = std::fs::remove_file(f); }
            let s = self.summary.as_mut().unwrap(); s.locked = false; s.locked_nodes = 0;
            return Err(e);
        }
        Ok(summary)
    }
    /// Drops one locked solve that was put aside.
    pub fn unshelf(&mut self, id: u32) -> StudySummary {
        if let Some(at) = self.shelf.iter().position(|x| x.id == id) { let x = self.shelf.remove(at); let _ = std::fs::remove_file(&x.file); }
        if let Some(s) = self.summary.as_mut() { s.shelf = self.shelf.iter().map(|x| x.id).collect(); }
        self.summary.clone().unwrap_or_default()
    }

    pub fn reset(&mut self) {
        self.shelf.clear();
        self.base = None;
        self.locked = None;
        self.summary = None;
        self.base_file = None;
        self.locked_file = None;
        self.swap_mode = false;
        self.lib = None;
        self.cache.clear();
        if let Ok(rd) = std::fs::read_dir(slot_dir(self.slot)) {
            for e in rd.flatten() {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }

    /// Whether the solve is on disk and not in memory (a hidden tab put aside to free memory).
    pub fn parked(&self) -> bool { self.summary.is_some() && self.lib.is_none() && self.base.is_none() && self.base_file.is_some() && !self.swap_mode }

    /// Writes the solves held in memory to this slot's folder and frees them. They come back by
    /// themselves the next time the slot is read. A library file is small and stays in memory.
    pub fn park(&mut self) -> Result<(), String> {
        if self.lib.is_some() || self.summary.is_none() { return Ok(()); }
        let dir = slot_dir(self.slot);
        if let Some(g) = self.base.take() {
            if self.base_file.is_none() {
                let path = dir.join("base.bin");
                if let Err(e) = save_data_to_file(&g, "", &path, None) { self.base = Some(g); return Err(format!("Could not put the solve aside on disk: {e}")); }
                self.base_file = Some(path);
            }
        }
        if let Some(g) = self.locked.take() {
            if self.locked_file.is_none() {
                let path = dir.join("locked.bin");
                if let Err(e) = save_data_to_file(&g, "", &path, None) { self.locked = Some(g); return Err(format!("Could not put the solve aside on disk: {e}")); }
                self.locked_file = Some(path);
            }
        }
        self.cache.clear();
        Ok(())
    }

    pub fn install(&mut self, out: SolveOutcome) {
        self.clear_shelf();
        self.base = out.base;
        self.locked = out.locked;
        self.base_file = out.base_file;
        self.swap_mode = out.summary.swap_mode;
        self.confidence = out.confidence;
        self.summary = Some(out.summary);
        self.cache.clear();
    }

    /// Returns the requested game, loading it from disk if needed. In memory-saver
    /// mode only one game is kept in memory, the other is parked on disk.
    pub fn game(&mut self, locked: bool) -> Result<&mut PostFlopGame, String> {
        let have = if locked { self.locked.is_some() } else { self.base.is_some() };
        if !have {
            let file = if locked { self.locked_file.clone() } else { self.base_file.clone() };
            let file = file.ok_or("No solved game yet")?;
            if self.swap_mode {
                // park the other game first
                let other = if locked { self.base.take() } else { self.locked.take() };
                if let Some(g) = other {
                    let other_file = if locked { &mut self.base_file } else { &mut self.locked_file };
                    if other_file.is_none() {
                        let path = slot_dir(self.slot).join(if locked { "base.bin" } else { "locked.bin" });
                        save_data_to_file(&g, "", &path, None).map_err(|e| format!("Could not park a solve on disk: {e}"))?;
                        *other_file = Some(path);
                    }
                    drop(g);
                }
            }
            let (mut g, _): (PostFlopGame, String) =
                load_data_from_file(&file, None).map_err(|e| format!("Could not reload a solve from disk: {e}"))?;
            // prize-money payoffs are not saved to disk either
            if let Some(p) = self.summary.as_ref().filter(|x| !x.payoffs.is_empty()) { g.set_custom_payoffs(p.payoffs.clone())?; }
            if locked {
                // soft-lock weights are not saved to disk; restore them
                g.set_all_locking_weights(if self.confidence > 0.0 { self.confidence } else { 1.0 });
            }
            if locked { self.locked = Some(g) } else { self.base = Some(g) }
        }
        Ok(if locked { self.locked.as_mut().unwrap() } else { self.base.as_mut().unwrap() })
    }

    pub fn view(&mut self, locked: bool, history: &[usize]) -> Result<NodeView, String> {
        let key = (locked, history.to_vec());
        if let Some(v) = self.cache.get(&key) {
            return Ok(v.clone());
        }
        if let Some(lib) = self.lib.as_mut() {
            if lib.needs_turn(history)?.is_some() { return Err(TURN_NOT_SOLVED.into()); }
            lib.show_locked = locked;
            let v = node_view(lib, history);
            lib.show_locked = false;
            let v = v?;
            self.cache.insert(key, v.clone());
            return Ok(v);
        }
        let v = node_view(self.game(locked)?, history)?;
        self.cache.insert(key, v.clone());
        Ok(v)
    }
}

pub struct SolveOutcome {
    pub confidence: f32,
    pub base: Option<PostFlopGame>,
    pub locked: Option<PostFlopGame>,
    pub base_file: Option<PathBuf>,
    pub summary: StudySummary,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Leak {
    pub player: usize,  // 0 = OOP, 1 = IP
    pub street: String, // "flop" | "turn" | "river" | "all"
    pub effect: String, // fold_less | fold_more | raise_less | bet_more | bet_less | bluff_less
    pub strength: f32,  // 0..1, share of the targeted frequency that is moved
}

#[derive(Default, Deserialize, Clone, Debug)]
pub struct StudySpec {
    pub oop_range: String,
    pub ip_range: String,
    pub board: String,
    pub pot: i32,
    pub stack: i32,
    /// the smallest legal opening bet in chips (the big blind); 0 = none
    #[serde(default)]
    pub min_bet: i32,
    pub oop_flop_bet: String,
    pub ip_flop_bet: String,
    pub turn_bet: String,
    pub river_bet: String,
    pub raise: String,
    pub allin_threshold: f64,
    pub accuracy_pct: f32,
    pub max_iter: u32,
    pub leaks: Vec<Leak>,
    pub threads: usize,
    #[serde(default)]
    pub low_memory: bool,
    #[serde(default = "default_true")]
    pub freeze_rest: bool,
    /// How much the opponent sticks to the locked model (1 = always, a full exploit; lower values
    /// let them play well part of the time, giving a more robust "restricted Nash response").
    #[serde(default = "default_one")]
    pub confidence: f32,
    /// Play for tournament prize money instead of chips (two-player pot, other players sitting out).
    #[serde(default)]
    pub icm: Option<IcmSpec>,
    /// Sizes the first player may lead with on the turn / river after calling a bet on the street
    /// before ("donk" sizes). Empty: the ordinary bet sizes apply there too.
    #[serde(default)]
    pub turn_lead: String,
    #[serde(default)]
    pub river_lead: String,
    /// Hand-made changes to the bet tree, applied in order. "-X-B13" takes the line check, bet 13
    /// out of the tree; "+X-B20" adds a bet of 20 after a check. Actions: F fold, X check, C call,
    /// B bet, R raise (to), A all-in; amounts in chips for the street; card deals are left out.
    #[serde(default)]
    pub tree_edits: Vec<String>,
    /// Rake: percent of the pot taken, and the most that is taken (chips). 0 for none.
    #[serde(default)]
    pub rake_pct: f64,
    #[serde(default)]
    pub rake_cap: f64,
    /// Ranges of hands folded before the flop by players no longer in the hand (at most 4). The
    /// solve then counts which cards those players are likely to have taken out of the deck.
    #[serde(default)]
    pub folded_ranges: Vec<String>,
}

/// Prize-money setup, in the same chip units as `pot` and `stack`.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct IcmSpec {
    /// prizes, first place first (any unit)
    pub payouts: Vec<f64>,
    /// stacks behind at the start of the spot; 0 means the effective stack
    #[serde(default)]
    pub oop_stack: f64,
    #[serde(default)]
    pub ip_stack: f64,
    /// stacks of players still in the tournament who are not in this hand
    #[serde(default)]
    pub others: Vec<f64>,
    /// knockout bounties on [out of position, in position], in the units of the prizes; empty = none
    #[serde(default)]
    pub bounties: Vec<f64>,
    /// percent of a bounty paid at once (absent = 100; 50 for a progressive knockout)
    #[serde(default)]
    pub bounty_paid_pct: Option<f64>,
    /// what the part added to the winner's own bounty is counted at, in percent (absent = 0)
    #[serde(default)]
    pub bounty_added_pct: Option<f64>,
}

/// What the solve means in prize money: shares of the prize pool, in percent, [out of position, in position].
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct IcmView {
    pub base_share: [f64; 2],
    pub locked_share: [f64; 2],
    pub split: [f64; 2],
    pub give_up: [f64; 2],
    /// what one of the solve's chips is worth, in percent of the prize pool (values and costs are in those chips)
    #[serde(default)]
    pub pct_per_chip: f64,
}

pub fn pot_icm(spec: &StudySpec) -> Result<Option<pushfold::icm::PotIcm>, String> {
    let Some(i) = &spec.icm else { return Ok(None) };
    let eff = spec.stack as f64;
    let behind = [if i.oop_stack > 0.0 { i.oop_stack } else { eff }, if i.ip_stack > 0.0 { i.ip_stack } else { eff }];
    if (behind[0].min(behind[1]) - eff).abs() > 0.5 { return Err("Prize money: the smaller of the two players' stacks must equal the stack behind set for the spot.".into()); }
    pushfold::icm::PotIcm::new(behind, i.others.clone(), i.payouts.clone(), spec.pot as f64)?.with_bounties(&i.bounties, i.bounty_paid_pct, i.bounty_added_pct).map(Some)
}

fn default_one() -> f32 {
    1.0
}

fn default_true() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct StudySummary {
    /// the numbers of the lock sets whose solves are put aside and can be shown again without solving
    #[serde(default, skip_deserializing)]
    pub shelf: Vec<u32>,
    pub base_ev: [f64; 2],
    pub base_expl_pct: f64,
    pub base_secs: f64,
    pub locked: bool,
    pub locked_ev: [f64; 2],
    pub locked_expl_pct: f64,
    pub locked_secs: f64,
    pub locked_nodes: usize,
    pub memory_mb: f64,
    pub swap_mode: bool,
    pub error: Option<String>,
    /// prize-money payoffs in force (empty when playing for chips); kept so a reloaded game gets them back
    #[serde(default)]
    pub payoffs: Vec<(i32, [[f64; 3]; 2])>,
    #[serde(default)]
    pub icm: Option<IcmView>,
    /// set when the locks sit on one turn of a library file: that turn solved normally and with the locks
    #[serde(default)]
    pub turn_lock: Option<TurnLockNote>,
    /// iterations the normal solve has run
    #[serde(default)]
    pub base_iters: u32,
    /// the normal solve was stopped by the user before reaching its accuracy target
    #[serde(default)]
    pub stopped: bool,
    /// the solver's working numbers are on disk, so the normal solve can be taken further
    #[serde(default)]
    pub can_continue: bool,
}

/// A turn of a library file solved again with locks. Values are each player's average over their
/// range at the start of that turn, in the file's chips.
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct TurnLockNote {
    pub flop: Vec<usize>,
    pub card: String,
    pub pot: i32,
    pub base_ev: [f64; 2],
    pub locked_ev: [f64; 2],
    pub secs: f64,
    pub expl_pct: f64,
    /// how accurate the normal solve of that turn is, in percent of its pot
    pub base_expl_pct: f64,
}

#[derive(Serialize, Default, Clone)]
pub struct Cell {
    pub full: f64,         // combos of this class the board leaves possible
    pub reach: f64,        // combos of this class still in the range here
    pub weight: f64,       // reach-weighted combos in this class (0 = not in range)
    pub freqs: Vec<f64>,   // action mix (sum 1) for player nodes
    pub equity: f64,
    pub ev: f64,
}

#[derive(Serialize, Default, Clone)]
pub struct Bucket {
    pub name: String,
    pub share: f64,      // share of the acting range
    pub freqs: Vec<f64>, // action mix within the bucket
}

#[derive(Serialize, Default, Clone)]
pub struct NodeView {
    pub kind: String, // "player" | "chance" | "terminal"
    pub player: usize,
    pub board: Vec<String>,
    pub pot: i32,
    pub bets: [i32; 2],
    pub stack: i32,
    pub actions: Vec<String>,
    pub action_amounts: Vec<i32>,
    pub action_freqs: Vec<f64>,
    pub grid: Vec<Cell>, // 169 cells, row-major AA..22 like a standard chart
    pub buckets: Vec<Bucket>,
    pub ev: [f64; 2],
    pub equity: [f64; 2],
    pub cards: Vec<(String, usize)>, // chance node: dealable cards (label, id)
    pub locked: bool,
    pub range_combos: [f64; 2],
    /// per player: (chance to win, weight) for every hand still in range, for equity graphs
    pub curves: Vec<Vec<[f32; 2]>>,
    /// acting player's exact hands still in range
    pub combos: Vec<Combo>,
    /// the other player's range at a decision, as 169 chart squares (no action mix)
    pub other_grid: Vec<Cell>,
}

#[derive(Serialize, Default, Clone)]
pub struct Combo { pub hand: String, pub cell: usize, pub weight: f64, pub freqs: Vec<f64>, pub equity: f64, pub ev: f64 }

fn parse_board(board: &str) -> Result<(  [Card; 3], Card, Card, BoardState), String> {
    let s: String = board.chars().filter(|c| !c.is_whitespace()).collect();
    if s.len() < 6 || s.len() % 2 != 0 || s.len() > 10 {
        return Err("Board must have 3 to 5 cards, e.g. Ks7h2d".into());
    }
    let flop = flop_from_str(&s[..6]).map_err(|e| e.to_string())?;
    let turn = if s.len() >= 8 { card_from_str(&s[6..8]).map_err(|e| e.to_string())? } else { NOT_DEALT };
    let river = if s.len() == 10 { card_from_str(&s[8..10]).map_err(|e| e.to_string())? } else { NOT_DEALT };
    let state = match s.len() { 6 => BoardState::Flop, 8 => BoardState::Turn, _ => BoardState::River };
    Ok((flop, turn, river, state))
}

// ---------------------------------------------------------------- bet tree, with hand-made changes

fn line_code(a: &Action) -> String {
    match *a { Action::Fold => "F".into(), Action::Check => "X".into(), Action::Call => "C".into(), Action::Bet(x) => format!("B{x}"), Action::Raise(x) => format!("R{x}"), Action::AllIn(x) => format!("A{x}"), _ => "?".into() }
}
fn line_action(code: &str) -> Result<Action, String> {
    let bad = || format!("'{code}' is not an action");
    let amount = || code[1..].parse::<i32>().ok().filter(|x| *x > 0).ok_or_else(bad);
    Ok(match code.chars().next() { Some('F') if code.len() == 1 => Action::Fold, Some('X') if code.len() == 1 => Action::Check, Some('C') if code.len() == 1 => Action::Call,
        Some('B') => Action::Bet(amount()?), Some('R') => Action::Raise(amount()?), Some('A') => Action::AllIn(amount()?), _ => return Err(bad()) })
}
fn parse_line(line: &str) -> Result<Vec<Action>, String> { line.split('-').filter(|x| !x.is_empty()).map(line_action).collect() }
fn show_line(line: &[Action]) -> String { if line.is_empty() { "at the very start".into() } else { line.iter().map(line_code).collect::<Vec<_>>().join("-") } }

/// The bet tree of a spot: sizes, lead sizes, then the hand-made changes in order.
pub fn build_tree(spec: &StudySpec) -> Result<ActionTree, String> {
    let (_, _, _, state) = parse_board(&spec.board)?;
    let bs = |b: &str| BetSizeOptions::try_from((b, spec.raise.as_str())).map_err(|e| format!("Bet sizes '{b}': {e}"));
    let lead = |b: &str, street: &str| -> Result<Option<DonkSizeOptions>, String> {
        if b.trim().is_empty() { Ok(None) } else { DonkSizeOptions::try_from(b).map(Some).map_err(|e| format!("Lead sizes on the {street} '{b}': {e}")) }
    };
    let tree_config = TreeConfig {
        initial_state: state,
        starting_pot: spec.pot,
        effective_stack: spec.stack,
        rake_rate: (spec.rake_pct / 100.0).clamp(0.0, 1.0),
        rake_cap: if spec.rake_pct > 0.0 { if spec.rake_cap > 0.0 { spec.rake_cap } else { 1e12 } } else { 0.0 }, // no cap given: none
        flop_bet_sizes: [bs(&spec.oop_flop_bet)?, bs(&spec.ip_flop_bet)?],
        turn_bet_sizes: [bs(&spec.turn_bet)?, bs(&spec.turn_bet)?],
        river_bet_sizes: [bs(&spec.river_bet)?, bs(&spec.river_bet)?],
        turn_donk_sizes: lead(&spec.turn_lead, "turn")?,
        river_donk_sizes: lead(&spec.river_lead, "river")?,
        add_allin_threshold: spec.allin_threshold,
        force_allin_threshold: 0.15,
        merging_threshold: 0.1,
    };
    let mut tree = ActionTree::new_with_min_bet(tree_config, spec.min_bet)?;
    for (i, edit) in spec.tree_edits.iter().enumerate() {
        let (add, rest) = match edit.chars().next() { Some('+') => (true, &edit[1..]), Some('-') => (false, &edit[1..]), _ => return Err(format!("Tree change {} ('{edit}') must start with + or -", i + 1)) };
        let line = parse_line(rest).map_err(|e| format!("Tree change {} ('{edit}'): {e}", i + 1))?;
        if line.is_empty() { return Err(format!("Tree change {} is empty", i + 1)); }
        let r = if add { tree.add_line(&line) } else { tree.remove_line(&line) };
        r.map_err(|e| format!("Tree change {} ('{edit}') does not fit the tree any more: {e}. Undo it, or undo the change before it.", i + 1))?;
    }
    let dead = tree.invalid_terminals();
    if let Some(l) = dead.first() { return Err(format!("After your tree changes the line {} has no action left. Put one back or remove that line too.", show_line(l))); }
    Ok(tree)
}

/// One action open at a point of the bet tree.
#[derive(Serialize, Clone, Debug)]
pub struct TreeAction { pub code: String, pub kind: String, pub amount: i32, pub ends: bool }

/// A point of the bet tree, for the line-by-line editor.
#[derive(Serialize, Clone, Debug, Default)]
pub struct TreeLook {
    pub actions: Vec<TreeAction>,
    pub over: bool,
    /// "flop" | "turn" | "river"
    pub street: String,
    /// who acts: 0 first to act, 1 last to act
    pub player: usize,
    pub pot: i32,
    /// chips each has put in on this street, and since the start
    pub street_bets: [i32; 2],
    pub bets: [i32; 2],
    pub stack: i32,
    /// number of decision points in the whole tree, to show what a change does to its size
    pub lines: usize,
}

fn count_decisions(tree: &mut ActionTree, line: &mut Vec<Action>, cap: usize, n: &mut usize) {
    if *n >= cap || tree.apply_history(line).is_err() || tree.is_terminal_node() { return; }
    *n += 1;
    for a in tree.available_actions().to_vec() { line.push(a); count_decisions(tree, line, cap, n); line.pop(); }
}

/// Looks at one point of a spot's bet tree. `line` is the way there, as action codes.
pub fn tree_look(spec: &StudySpec, line: &[String]) -> Result<TreeLook, String> {
    let mut tree = build_tree(spec)?;
    let mut out = TreeLook { stack: spec.stack, ..Default::default() };
    let mut street = match spec.board.chars().filter(|c| !c.is_whitespace()).count() { 6 => 0, 8 => 1, _ => 2 };
    let mut start = [0i32; 2];
    for code in line {
        if tree.is_chance_node() { street += 1; start = tree.total_bet_amount(); }
        tree.play(line_action(code)?).map_err(|_| "That line is not in the tree any more.".to_string())?;
    }
    if tree.is_chance_node() { street += 1; start = tree.total_bet_amount(); }
    let tb = tree.total_bet_amount();
    out.bets = tb; out.street_bets = [tb[0] - start[0], tb[1] - start[1]];
    out.pot = spec.pot + tb[0] + tb[1];
    out.street = ["flop", "turn", "river"][street.min(2)].into();
    out.over = tree.is_terminal_node();
    // who acts: the first player opens a street; after that whoever has put in less, or the other one after a check
    let mut actor = 0usize; let mut probe = build_tree(spec)?;
    for code in line { if probe.is_chance_node() { actor = 0; } probe.play(line_action(code)?).ok(); actor = 1 - actor; }
    if probe.is_chance_node() { actor = 0; }
    out.player = actor;
    let here: Vec<Action> = line.iter().filter_map(|c| line_action(c).ok()).collect();
    for a in tree.available_actions().to_vec() {
        let mut next = here.clone(); next.push(a);
        let ends = tree.apply_history(&next).is_ok() && tree.is_terminal_node();
        tree.apply_history(&here).ok();
        let (kind, amount) = match a { Action::Fold => ("fold", 0), Action::Check => ("check", 0), Action::Call => ("call", 0), Action::Bet(x) => ("bet", x), Action::Raise(x) => ("raise", x), Action::AllIn(x) => ("allin", x), _ => ("", 0) };
        out.actions.push(TreeAction { code: line_code(&a), kind: kind.into(), amount, ends });
    }
    let mut n = 0; count_decisions(&mut tree, &mut vec![], 20000, &mut n); out.lines = n;
    Ok(out)
}

// ---------------------------------------------------------------- cards the folded players took

/// The last bunching table worked out, kept because it takes a while and a locked solve needs it again.
static BUNCHING: Mutex<Option<(String, BunchingData)>> = Mutex::new(None);

/// Makes the game count the cards the folded players are likely to hold.
fn apply_bunching(spec: &StudySpec, game: &mut PostFlopGame) -> Result<(), String> {
    let texts: Vec<&String> = spec.folded_ranges.iter().filter(|r| !r.trim().is_empty()).collect();
    if texts.is_empty() { return Ok(()); }
    if texts.len() > 4 { return Err("At most four folded players can be counted.".into()); }
    let (flop, _, _, _) = parse_board(&spec.board)?;
    let key = format!("{:?}|{:?}", texts, flop);
    let mut kept = BUNCHING.lock().unwrap();
    if kept.as_ref().map_or(true, |(k, _)| *k != key) {
        let mut ranges = vec![];
        for (i, t) in texts.iter().enumerate() { ranges.push(t.parse::<Range>().map_err(|e: String| format!("Folded player {}: {e}", i + 1))?); }
        let mut data = BunchingData::new(&ranges, flop)?;
        data.phase1_prepare(); while data.progress_percent() < 100 { data.phase1_proceed_by_percent(); }
        data.phase2_prepare(); while data.progress_percent() < 100 { data.phase2_proceed_by_percent(); }
        data.phase3_prepare(); while data.progress_percent() < 100 { data.phase3_proceed_by_percent(); }
        *kept = Some((key, data));
    }
    game.set_bunching_effect(&kept.as_ref().unwrap().1)
}

/// The game without the folded players' cards counted: enough to measure memory.
fn build_game_bare(spec: &StudySpec) -> Result<PostFlopGame, String> {
    let (flop, turn, river, _) = parse_board(&spec.board)?;
    let oop: Range = spec.oop_range.parse().map_err(|e: String| format!("Out-of-position range: {e}"))?;
    let ip: Range = spec.ip_range.parse().map_err(|e: String| format!("In-position range: {e}"))?;
    let card_config = CardConfig { range: [oop, ip], flop, turn, river };
    let mut game = PostFlopGame::with_config(card_config, build_tree(spec)?)?;
    if let Some(icm) = pot_icm(spec)? { game.set_custom_payoffs(icm.table(&game.terminal_amounts()))?; }
    Ok(game)
}

/// One player's side of a range-against-range equity count.
#[derive(Serialize, Default, Clone)]
pub struct EquitySide {
    /// chance to win at showdown over the whole range (ties count half), 0 to 1
    pub equity: f64,
    /// hands in the range that the board leaves possible
    pub combos: f64,
    /// every exact hand: name ("AhKd"), chart square, weight and chance to win
    pub hands: Vec<Combo>,
    /// (chance to win, weight) per hand, for the equity graph
    pub curve: Vec<[f32; 2]>,
}

/// Range against range on a board of three to five cards: each side's chance to win at showdown
/// with every later card counted. No solving and no betting: this is the plain equity count.
pub fn equity_calc(range_a: &str, range_b: &str, board: &str) -> Result<[EquitySide; 2], String> {
    let (flop, turn, river, state) = parse_board(board)?;
    let a: Range = range_a.parse().map_err(|e: String| format!("First range: {e}"))?;
    let b: Range = range_b.parse().map_err(|e: String| format!("Second range: {e}"))?;
    let tree = ActionTree::new(TreeConfig { initial_state: state, starting_pot: 100, effective_stack: 100, ..Default::default() }).map_err(|e| e.to_string())?;
    let mut game = PostFlopGame::with_config(CardConfig { range: [a, b], flop, turn, river }, tree)?;
    game.back_to_root();
    game.cache_normalized_weights();
    let mut out = [EquitySide::default(), EquitySide::default()];
    for p in 0..2 {
        let w = game.normalized_weights(p).to_vec();
        let eq = game.equity(p);
        let total: f64 = w.iter().map(|&x| x as f64).sum();
        if total <= 0.0 { return Err(format!("The {} range has no hand left on this board against the other range.", if p == 0 { "first" } else { "second" })); }
        out[p].combos = game.weights(p).iter().map(|&x| x as f64).sum(); // the hands themselves; `w` also counts how many of the other side's hands each one can meet
        out[p].equity = weighted_average_f(&eq, &w);
        out[p].curve = eq.iter().zip(&w).filter(|(_, &x)| x > 0.0).map(|(&e, &x)| [e, x]).collect();
        out[p].hands = game.private_cards(p).iter().enumerate().filter(|(h, _)| w[*h] > 0.0).map(|(h, &(c1, c2))| {
            let (hi, lo) = if c1 >= c2 { (c1, c2) } else { (c2, c1) };
            Combo { hand: format!("{}{}", card_to_string(hi).unwrap_or_default(), card_to_string(lo).unwrap_or_default()), cell: grid_index((c1, c2)), weight: w[h] as f64, freqs: vec![], equity: eq[h] as f64, ev: 0.0 }
        }).collect();
    }
    Ok(out)
}

pub fn build_game(spec: &StudySpec) -> Result<PostFlopGame, String> {
    let mut game = build_game_bare(spec)?;
    apply_bunching(spec, &mut game)?;
    Ok(game)
}

fn run_solve(game: &PostFlopGame, spec: &StudySpec, prog: &StudyProgress) -> f32 {
    run_solve_from(game, spec.pot, spec.accuracy_pct, 0, spec.max_iter, prog)
}

/// Runs iterations `start..end`, stopping early at the accuracy target or when asked to. The
/// iteration number matters to the solver's discounting, so a continued solve passes where it
/// stopped. Returns the last measured exploitability in chips (`f32::MAX` if never measured).
fn run_solve_from(game: &PostFlopGame, pot: i32, accuracy_pct: f32, start: u32, end: u32, prog: &StudyProgress) -> f32 {
    let target = pot as f32 * accuracy_pct / 100.0;
    prog.max_iter.store(end, Ordering::Relaxed);
    prog.expl_milli_pct.store(u32::MAX, Ordering::Relaxed); // "not measured yet"
    let mut expl = f32::MAX;
    for i in start..end {
        if prog.cancel.load(Ordering::Relaxed) {
            break;
        }
        solve_step(game, i);
        prog.iter.store(i + 1, Ordering::Relaxed);
        if (i + 1) % 10 == 0 || i + 1 == end {
            expl = compute_exploitability(game);
            prog.expl_milli_pct
                .store((expl / pot as f32 * 100_000.0).max(0.0) as u32, Ordering::Relaxed);
            if expl <= target {
                break;
            }
        }
    }
    expl
}

/// Name of the file holding a solve's working numbers, so it can be continued later.
const REGRET_FILE: &str = "base-regrets.bin";
/// Above this the working numbers are not kept: writing them would take too long and too much disk.
const REGRET_LIMIT: u64 = 12 << 30;

/// Writes the solver's working numbers for `game` (not yet finalized) to the run's work folder.
/// Returns whether they were kept; failing only means the solve cannot be continued later.
fn keep_regrets(game: &PostFlopGame, dir: &Path) -> bool {
    if game.regrets_bytes() > REGRET_LIMIT { return false; }
    let path = dir.join(REGRET_FILE);
    let ok = (|| -> std::io::Result<()> {
        let mut w = BufWriter::with_capacity(4 << 20, std::fs::File::create(&path)?);
        game.save_regrets(&mut w)?;
        w.flush()
    })().is_ok();
    if !ok { let _ = std::fs::remove_file(&path); }
    ok
}

fn root_ev(game: &mut PostFlopGame) -> [f64; 2] {
    game.back_to_root();
    game.cache_normalized_weights();
    let mut out = [0.0; 2];
    for p in 0..2 {
        let ev = game.expected_values(p);
        out[p] = weighted_average_f(&ev, game.normalized_weights(p));
    }
    out
}

fn weighted_average_f(v: &[f32], w: &[f32]) -> f64 {
    let (mut s, mut t) = (0.0f64, 0.0f64);
    for (&a, &b) in v.iter().zip(w) {
        s += a as f64 * b as f64;
        t += b as f64;
    }
    if t > 0.0 { s / t } else { 0.0 }
}

fn street_name(board_len: usize) -> &'static str {
    match board_len { 3 => "flop", 4 => "turn", _ => "river" }
}

/// Apply one leak to a per-hand strategy (layout action * n + hand). Returns true if changed.
pub fn apply_leak(strat: &mut [f32], actions: &[Action], n: usize, leak: &Leak, equity: Option<&[f32]>) -> bool {
    let x = leak.strength.clamp(0.0, 1.0);
    let facing_bet = actions.iter().any(|a| matches!(a, Action::Fold));
    let first = actions.iter().any(|a| matches!(a, Action::Check));
    let idx = |pred: &dyn Fn(&Action) -> bool| -> Vec<usize> {
        actions.iter().enumerate().filter(|(_, a)| pred(a)).map(|(i, _)| i).collect()
    };
    let fold = idx(&|a| matches!(a, Action::Fold));
    let call = idx(&|a| matches!(a, Action::Call));
    let check = idx(&|a| matches!(a, Action::Check));
    let aggr = idx(&|a| matches!(a, Action::Bet(_) | Action::Raise(_) | Action::AllIn(_)));
    let mut changed = false;
    for h in 0..n {
        let g = |a: usize| a * n + h;
        match leak.effect.as_str() {
            "fold_less" if facing_bet && !call.is_empty() => {
                let moved = strat[g(fold[0])] * x;
                strat[g(fold[0])] -= moved;
                strat[g(call[0])] += moved;
                changed |= moved > 0.0;
            }
            "fold_more" if facing_bet => {
                let mut moved = 0.0;
                for &a in call.iter().chain(aggr.iter()) {
                    let m = strat[g(a)] * x;
                    strat[g(a)] -= m;
                    moved += m;
                }
                strat[g(fold[0])] += moved;
                changed |= moved > 0.0;
            }
            "raise_less" if facing_bet && !call.is_empty() => {
                let mut moved = 0.0;
                for &a in &aggr {
                    let m = strat[g(a)] * x;
                    strat[g(a)] -= m;
                    moved += m;
                }
                strat[g(call[0])] += moved;
                changed |= moved > 0.0;
            }
            "bet_less" if first => {
                let mut moved = 0.0;
                for &a in &aggr {
                    let m = strat[g(a)] * x;
                    strat[g(a)] -= m;
                    moved += m;
                }
                strat[g(check[0])] += moved;
                changed |= moved > 0.0;
            }
            "bluff_less" if first => {
                // only hands that are behind (< 45% equity vs the opponent's current range)
                let behind = equity.map(|e| e[h] < 0.45).unwrap_or(false);
                if behind {
                    let mut moved = 0.0;
                    for &a in &aggr {
                        let m = strat[g(a)] * x;
                        strat[g(a)] -= m;
                        moved += m;
                    }
                    strat[g(check[0])] += moved;
                    changed |= moved > 0.0;
                }
            }
            "bet_more" if first && !aggr.is_empty() => {
                let moved = strat[g(check[0])] * x;
                if moved > 0.0 {
                    let bet_total: f32 = aggr.iter().map(|&a| strat[g(a)]).sum();
                    strat[g(check[0])] -= moved;
                    if bet_total > 1e-6 {
                        for &a in &aggr {
                            let share = strat[g(a)] / bet_total;
                            strat[g(a)] += moved * share;
                        }
                    } else {
                        strat[g(aggr[0])] += moved; // smallest size
                    }
                    changed = true;
                }
            }
            // Not a habit but a simplification of one's own play: each hand drops the actions it
            // takes less than `strength` of the time and plays the rest in proportion. At 0.5 and
            // above that leaves one action a hand.
            "round" => {
                let na = actions.len();
                let best = (0..na).max_by(|&a, &b| strat[g(a)].total_cmp(&strat[g(b)])).unwrap_or(0);
                let mut kept = 0.0;
                for a in 0..na { if a != best && strat[g(a)] < x && strat[g(a)] > 0.0 { strat[g(a)] = 0.0; changed = true; } kept += strat[g(a)]; }
                if kept > 0.0 { for a in 0..na { strat[g(a)] /= kept; } }
            }
            _ => {}
        }
    }
    changed
}

/// A bet or raise that the solve hardly uses, found by `rare_lines`.
#[derive(Serialize, Clone, Debug)]
pub struct RareLine {
    /// the tree change that removes it, in the form `tree_edits` takes ("-X-B20")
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
/// decision, counted over every turn and river card. Removing them and solving again gives a
/// strategy with fewer sizes to remember. An action below a removed one is not listed separately.
pub fn rare_lines(base: &mut PostFlopGame, threshold: f64) -> Vec<RareLine> {
    // per betting line (the cards do not matter to the tree): reach of the decision, use of each action
    let mut seen: HashMap<Vec<String>, (f64, Vec<f64>, Vec<Action>, usize, usize)> = HashMap::new();
    let mut stack: Vec<(Vec<usize>, Vec<String>, f64)> = vec![(vec![], vec![], 1.0)];
    while let Some((hist, line, reach)) = stack.pop() {
        base.apply_history(&hist);
        if base.is_terminal_node() { continue; }
        if base.is_chance_node() {
            let cards: Vec<usize> = base.available_actions().iter().filter_map(|a| if let Action::Chance(c) = a { Some(*c as usize) } else { None }).collect();
            for &c in &cards { let mut h = hist.clone(); h.push(c); stack.push((h, line.clone(), reach / cards.len() as f64)); }
            continue;
        }
        let player = base.current_player();
        let actions = base.available_actions();
        let n = base.private_cards(player).len();
        base.cache_normalized_weights();
        let w = base.normalized_weights(player).to_vec();
        let strat = base.strategy();
        let total: f64 = w.iter().map(|&x| x as f64).sum();
        let freq: Vec<f64> = (0..actions.len()).map(|a| if total > 0.0 { (0..n).map(|h| w[h] as f64 * strat[a * n + h] as f64).sum::<f64>() / total } else { 0.0 }).collect();
        let e = seen.entry(line.clone()).or_insert_with(|| (0.0, vec![0.0; actions.len()], actions.clone(), player, base.current_board().len()));
        e.0 += reach;
        for a in 0..actions.len() { e.1[a] += reach * freq[a]; }
        for a in 0..actions.len() {
            let r = reach * freq[a];
            if r < 1e-7 { continue; } // a branch nobody takes adds nothing to any count
            let mut h = hist.clone(); h.push(a);
            let mut l = line.clone(); l.push(line_code(&actions[a]));
            stack.push((h, l, r));
        }
    }
    base.back_to_root();
    let mut out: Vec<(Vec<String>, RareLine)> = vec![];
    for (line, (reach, used, actions, player, board_len)) in &seen {
        if *reach <= 0.0 { continue; }
        for (a, act) in actions.iter().enumerate() {
            if !matches!(act, Action::Bet(_) | Action::Raise(_) | Action::AllIn(_)) { continue; }
            let share = used[a] / reach;
            if share >= threshold { continue; }
            let mut full = line.clone(); full.push(line_code(act));
            let words = |c: &str| match c.chars().next() { Some('F') => "Fold".to_string(), Some('X') => "Check".into(), Some('C') => "Call".into(), Some('B') => format!("Bet {}", &c[1..]), Some('R') => format!("Raise to {}", &c[1..]), _ => format!("All-in {}", &c[1..]) };
            out.push((full.clone(), RareLine { edit: format!("-{}", full.join("-")), label: full.iter().map(|c| words(c)).collect::<Vec<_>>().join(", "), player: *player, street: street_name(*board_len).into(), used: share, reached: *reach }));
        }
    }
    // shortest first, and drop any line that sits below another one being removed
    out.sort_by(|a, b| a.0.len().cmp(&b.0.len()).then(a.0.cmp(&b.0)));
    let mut kept: Vec<(Vec<String>, RareLine)> = vec![];
    for (line, r) in out { if !kept.iter().any(|(k, _)| line.len() > k.len() && line[..k.len()] == k[..]) { kept.push((line, r)); } }
    kept.into_iter().map(|(_, r)| r).collect()
}

impl StudyState {
    /// The rarely used bets and raises of the normal solve on screen.
    pub fn rare(&mut self, threshold: f64) -> Result<Vec<RareLine>, String> {
        if self.lib.is_some() { return Err("A library file stores the flop only, so its lines cannot be counted. Solve the spot from Study a spot first.".into()); }
        Ok(rare_lines(self.game(false)?, threshold.clamp(0.0, 0.99)))
    }
}

/// Walk the solved baseline tree and compute lock targets for every node a leak touches.
/// Walks the solved baseline and emits a lock for every decision the habits touch. With
/// `freeze_rest`, every other decision of the habit player is locked to its baseline strategy,
/// so the opponent plays "normally plus the habit" instead of re-optimising around it.
pub fn collect_locks(base: &mut PostFlopGame, leaks: &[Leak], freeze_rest: bool, mut sink: impl FnMut(&[usize], &[f32])) -> usize {
    let mut count = 0usize;
    let mut stack: Vec<Vec<usize>> = vec![Vec::new()];
    let needs_equity = leaks.iter().any(|l| l.effect == "bluff_less");
    while let Some(hist) = stack.pop() {
        base.apply_history(&hist);
        if base.is_terminal_node() {
            continue;
        }
        if base.is_chance_node() {
            for a in base.available_actions() {
                if let Action::Chance(card) = a {
                    let mut h = hist.clone();
                    h.push(card as usize);
                    stack.push(h);
                }
            }
            continue;
        }
        let player = base.current_player();
        let street = street_name(base.current_board().len());
        let actions = base.available_actions();
        let relevant: Vec<&Leak> = leaks
            .iter()
            .filter(|l| l.player == player && (l.street == "all" || l.street == street))
            .collect();
        let is_leaker = leaks.iter().any(|l| l.player == player);
        if is_leaker && (freeze_rest || !relevant.is_empty()) {
            let n = base.private_cards(player).len();
            let mut strat = base.strategy();
            let equity = if needs_equity {
                base.cache_normalized_weights();
                Some(base.equity(player))
            } else {
                None
            };
            let mut changed = false;
            for l in relevant {
                changed |= apply_leak(&mut strat, &actions, n, l, equity.as_deref());
            }
            if changed || freeze_rest {
                // keep a tiny positive floor so every hand counts as locked
                for v in strat.iter_mut() {
                    if *v < 0.0 { *v = 0.0; }
                }
                for h in 0..n {
                    let s: f32 = (0..actions.len()).map(|a| strat[a * n + h]).sum();
                    if s <= 0.0 { strat[h] = 1.0; }
                }
                sink(&hist, &strat);
                count += 1;
            }
        }
        for i in 0..actions.len() {
            let mut h = hist.clone();
            h.push(i);
            stack.push(h);
        }
    }
    base.back_to_root();
    count
}

/// Rough peak memory need in MB: (normal mode, memory-saver mode).
pub fn memory_estimate(spec: &StudySpec) -> Result<(f64, f64), String> {
    let game = build_game_bare(spec)?;
    let (uncompressed, compressed) = game.memory_usage();
    let one = compressed as f64 / 1_048_576.0;
    if spec.leaks.is_empty() {
        return Ok((one * 1.1, one * 1.1));
    }
    // stored lock targets: f32 per hand/action at the villain's locked nodes
    let any_all = spec.leaks.iter().any(|l| l.street == "all");
    let lock_share = if any_all || spec.freeze_rest { 0.25 } else { 0.15 };
    let locks = uncompressed as f64 / 1_048_576.0 * lock_share;
    Ok(((2.0 * one + locks) * 1.15, (one + locks) * 1.15))
}

fn write_lock(w: &mut impl Write, hist: &[usize], strat: &[f32]) -> std::io::Result<()> {
    w.write_all(&(hist.len() as u16).to_le_bytes())?;
    for &h in hist {
        w.write_all(&[h as u8])?;
    }
    w.write_all(&(strat.len() as u32).to_le_bytes())?;
    for &x in strat {
        let q = (x.clamp(0.0, 1.0) * 65535.0).round() as u16;
        w.write_all(&q.to_le_bytes())?;
    }
    Ok(())
}

fn read_lock(r: &mut impl Read) -> std::io::Result<Option<(Vec<usize>, Vec<f32>)>> {
    let mut b2 = [0u8; 2];
    match r.read_exact(&mut b2) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    let n = u16::from_le_bytes(b2) as usize;
    let mut hb = vec![0u8; n];
    r.read_exact(&mut hb)?;
    let mut b4 = [0u8; 4];
    r.read_exact(&mut b4)?;
    let m = u32::from_le_bytes(b4) as usize;
    let mut sb = vec![0u8; 2 * m];
    r.read_exact(&mut sb)?;
    let strat = sb.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]]) as f32 / 65535.0).collect();
    Ok(Some((hb.into_iter().map(|x| x as usize).collect(), strat)))
}

/// Bet sizes chosen for a spot by `pick_sizes`.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct SizePick {
    /// "flop", "turn" or "river": the street the spot starts on, the only one sizes are chosen for
    pub street: String,
    /// the spec fields to overwrite with the chosen sizes, e.g. {"oop_flop_bet": "33%, 100%"}
    pub overrides: std::collections::BTreeMap<String, String>,
    /// per player [out of position, in position]: each offered size (percent of pot) and how often it was used
    pub used: [Vec<(f64, f64)>; 2],
    pub chosen: [Vec<f64>; 2],
    pub secs: f64,
    pub expl_pct: f64,
    pub memory_mb: f64,
}

fn pct_list(v: &[f64]) -> String { v.iter().map(|x| format!("{}%", (x * 10.0).round() / 10.0)).collect::<Vec<_>>().join(", ") }

/// Offers `offered` (percent of pot) as bet sizes on the spot's first street, solves that roughly with
/// one size on later streets, and keeps the `keep` sizes each player uses most the first time they can
/// bet. On the flop each player gets their own sizes; turn and river sizes are shared in a `StudySpec`,
/// so there the two players' use is added together.
pub fn pick_sizes(spec: &StudySpec, offered: &[f64], keep: usize, max_memory_mb: f64, prog: &StudyProgress) -> Result<SizePick, String> {
    if offered.len() <= keep { return Err("Give more sizes to try than sizes to keep.".into()); }
    prog.cancel.store(false, Ordering::Relaxed);
    prog.iter.store(0, Ordering::Relaxed);
    prog.phase.store(1, Ordering::Relaxed);
    let ncards = spec.board.chars().filter(|c| !c.is_whitespace()).count() / 2;
    let street = match ncards { 3 => "flop", 4 => "turn", _ => "river" };
    let one = |s: &str| -> String { let v: Vec<&str> = s.split(',').map(|x| x.trim()).filter(|x| !x.is_empty()).collect(); if v.is_empty() { String::new() } else { v[v.len() / 2].to_string() } };
    let mut scout = spec.clone();
    scout.leaks = vec![]; scout.low_memory = false;
    scout.accuracy_pct = (spec.accuracy_pct * 2.0).max(0.5);
    let menu = pct_list(offered);
    match street {
        "flop" => { scout.oop_flop_bet = menu.clone(); scout.ip_flop_bet = menu; scout.turn_bet = one(&spec.turn_bet); scout.river_bet = one(&spec.river_bet); }
        "turn" => { scout.turn_bet = menu; scout.river_bet = one(&spec.river_bet); }
        _ => { scout.river_bet = menu; }
    }
    let pool = rayon::ThreadPoolBuilder::new().num_threads(spec.threads).build().map_err(|e| e.to_string())?;
    pool.install(|| {
        let mut game = build_game(&scout)?;
        let (_, mem) = game.memory_usage();
        let memory_mb = mem as f64 / 1_048_576.0;
        if max_memory_mb > 0.0 && memory_mb > max_memory_mb {
            return Err(format!("Trying {} bet sizes on this spot needs about {:.1} GB of memory, more than is free. Untick \"Pick the bet sizes for me\", or use a shorter stack.", offered.len(), memory_mb / 1024.0));
        }
        game.allocate_memory(true);
        let t = Instant::now();
        let expl = run_solve(&game, &scout, prog);
        if prog.cancel.load(Ordering::Relaxed) { return Err("Solve cancelled".into()); }
        finalize(&mut game);
        let mut pick = SizePick { street: street.into(), secs: t.elapsed().as_secs_f64(), expl_pct: (expl / spec.pot as f32 * 100.0) as f64, memory_mb, ..Default::default() };
        // the first time each player can bet: first to act at the start, the other after a check
        let root = node_view(&mut game, &[])?;
        let check = root.actions.iter().position(|a| a.starts_with("Check"));
        let views = [Some(root), match check { Some(c) => Some(node_view(&mut game, &[c])?), None => None }];
        for (i, v) in views.iter().enumerate() {
            let Some(v) = v else { continue };
            if v.kind != "player" { continue; }
            for (a, f) in v.actions.iter().zip(&v.action_freqs) {
                let Some(x) = a.strip_prefix("Bet ").and_then(|x| x.trim().parse::<f64>().ok()) else { continue };
                let share = x / v.pot as f64 * 100.0;
                let near = offered.iter().copied().min_by(|p, q| (p - share).abs().total_cmp(&(q - share).abs())).unwrap();
                pick.used[i].push((if (near - share).abs() <= 3.0 { near } else { (share * 10.0).round() / 10.0 }, *f as f64));
            }
        }
        let choose = |used: &[(f64, f64)]| -> Vec<f64> {
            let mut u = used.to_vec();
            u.sort_by(|a, b| b.1.total_cmp(&a.1));
            let total: f64 = u.iter().map(|x| x.1).sum();
            // a size carrying under a twentieth of the betting is not worth its cost
            let mut kept: Vec<f64> = u.iter().enumerate().filter(|(k, x)| *k == 0 || (*k < keep && x.1 >= total * 0.05)).map(|(_, x)| x.0).collect();
            if kept.is_empty() { kept = vec![offered[offered.len() / 2]]; }
            kept.sort_by(|a, b| a.total_cmp(b));
            kept
        };
        if street == "flop" {
            pick.chosen = [choose(&pick.used[0]), choose(&pick.used[1])];
            pick.overrides.insert("oop_flop_bet".into(), pct_list(&pick.chosen[0]));
            pick.overrides.insert("ip_flop_bet".into(), pct_list(&pick.chosen[1]));
        } else {
            let mut both: Vec<(f64, f64)> = vec![];
            for u in pick.used.iter() { for (x, f) in u { match both.iter_mut().find(|b| b.0 == *x) { Some(b) => b.1 += f, None => both.push((*x, *f)) } } }
            let c = choose(&both);
            pick.overrides.insert(format!("{street}_bet"), pct_list(&c));
            pick.chosen = [c.clone(), c];
        }
        Ok(pick)
    })
}

pub fn solve_inner(spec: &StudySpec, prog: &StudyProgress) -> Result<SolveOutcome, String> { solve_inner_in(spec, prog, &slot_dir(0)) }

/// As `solve_inner`, keeping its files on disk in `dir` (the folder of the result tab it is for).
pub fn solve_inner_in(spec: &StudySpec, prog: &StudyProgress, dir: &Path) -> Result<SolveOutcome, String> {
    prog.cancel.store(false, Ordering::Relaxed);
    prog.iter.store(0, Ordering::Relaxed);
    prog.phase.store(1, Ordering::Relaxed);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(spec.threads)
        .build()
        .map_err(|e| e.to_string())?;
    pool.install(|| {
        let mut summary = StudySummary::default();
        let mut base = build_game(spec)?;
        let (_, mem) = base.memory_usage();
        summary.memory_mb = mem as f64 / 1_048_576.0;
        base.allocate_memory(true);
        let t = Instant::now();
        let mut expl = run_solve(&base, spec, prog);
        summary.base_iters = prog.iter.load(Ordering::Relaxed);
        // Stopped by the user: the work so far is a usable answer, so it is kept and its accuracy
        // measured, unless nothing was done yet.
        let stopped = prog.cancel.load(Ordering::Relaxed);
        if stopped {
            if summary.base_iters == 0 { return Err("Solve cancelled".into()); }
            if summary.base_iters % 10 != 0 { expl = compute_exploitability(&base); }
            summary.stopped = true;
        }
        // with a habit the first solve is only a step on the way, and memory is tighter
        summary.can_continue = spec.leaks.is_empty() && keep_regrets(&base, dir);
        finalize(&mut base);
        summary.base_secs = t.elapsed().as_secs_f64();
        summary.base_expl_pct = (expl / spec.pot as f32 * 100.0) as f64;
        summary.base_ev = root_ev(&mut base);
        if let Some(icm) = pot_icm(spec)? {
            summary.payoffs = icm.table(&base.terminal_amounts());
            let sh = [icm.share_pct(0, summary.base_ev[0]), icm.share_pct(1, summary.base_ev[1])];
            summary.icm = Some(IcmView { base_share: sh, locked_share: sh, split: [icm.split_pct(0), icm.split_pct(1)], give_up: [icm.give_up_pct(0), icm.give_up_pct(1)], pct_per_chip: icm.per_chip / icm.prize * 100.0 });
        }

        if spec.leaks.is_empty() || stopped {
            return Ok(SolveOutcome { confidence: 1.0, base: Some(base), locked: None, base_file: None, summary });
        }
        prog.phase.store(2, Ordering::Relaxed);
        let mut base_slot = Some(base);
        let mut base_file = None;
        let mut g;
        if spec.low_memory {
            // 1) stream the lock targets to disk, 2) park the baseline on disk and free it,
            // 3) build the exploit game and read the locks back in
            let lock_path = dir.join("locks.bin");
            let base_path = dir.join("base.bin");
            {
                let f = std::fs::File::create(&lock_path).map_err(|e| e.to_string())?;
                let mut w = BufWriter::new(f);
                let mut err = None;
                let b = base_slot.as_mut().unwrap();
                summary.locked_nodes = collect_locks(b, &spec.leaks, spec.freeze_rest, |hist, strat| {
                    if err.is_none() {
                        if let Err(e) = write_lock(&mut w, hist, strat) { err = Some(e.to_string()); }
                    }
                });
                if let Some(e) = err { return Err(format!("Could not write lock file: {e}")); }
                w.flush().map_err(|e| e.to_string())?;
            }
            save_data_to_file(base_slot.as_ref().unwrap(), "", &base_path, None)
                .map_err(|e| format!("Could not park the baseline on disk: {e}"))?;
            base_slot = None; // free the baseline
            base_file = Some(base_path);
            g = build_game(spec)?;
            g.allocate_memory(true);
            let f = std::fs::File::open(&lock_path).map_err(|e| e.to_string())?;
            let mut r = BufReader::new(f);
            while let Some((hist, strat)) = read_lock(&mut r).map_err(|e| e.to_string())? {
                g.apply_history(&hist);
                g.lock_current_strategy_with_weight(&strat, spec.confidence);
            }
            let _ = std::fs::remove_file(&lock_path);
            summary.swap_mode = true;
        } else {
            g = build_game(spec)?;
            g.allocate_memory(true);
            let b = base_slot.as_mut().unwrap();
            summary.locked_nodes = collect_locks(b, &spec.leaks, spec.freeze_rest, |hist, strat| {
                g.apply_history(hist);
                g.lock_current_strategy_with_weight(strat, spec.confidence);
            });
        }
        g.back_to_root();
        prog.phase.store(3, Ordering::Relaxed);
        prog.iter.store(0, Ordering::Relaxed);
        let t = Instant::now();
        let expl = run_solve(&g, spec, prog);
        if prog.cancel.load(Ordering::Relaxed) {
            return Err("Solve cancelled".into());
        }
        finalize(&mut g);
        summary.locked = true;
        summary.locked_secs = t.elapsed().as_secs_f64();
        summary.locked_expl_pct = (expl / spec.pot as f32 * 100.0) as f64;
        summary.locked_ev = root_ev(&mut g);
        if let (Some(icm), Some(v)) = (pot_icm(spec)?, summary.icm.as_mut()) { v.locked_share = [icm.share_pct(0, summary.locked_ev[0]), icm.share_pct(1, summary.locked_ev[1])]; }
        Ok(SolveOutcome { confidence: spec.confidence, base: base_slot, locked: Some(g), base_file, summary })
    })
}

const RANKS: &[u8] = b"23456789TJQKA";

fn grid_index(cards: (u8, u8)) -> usize {
    let (a, b) = cards;
    let (ra, rb) = ((a / 4) as usize, (b / 4) as usize);
    let (hi, lo) = if ra >= rb { (ra, rb) } else { (rb, ra) };
    let suited = a % 4 == b % 4;
    // row/col 0 = Ace
    let (r_hi, r_lo) = (12 - hi, 12 - lo);
    if hi == lo {
        r_hi * 13 + r_hi
    } else if suited {
        r_hi * 13 + r_lo
    } else {
        r_lo * 13 + r_hi
    }
}

fn action_label(a: &Action) -> (String, i32) {
    match a {
        Action::Fold => ("Fold".into(), 0),
        Action::Check => ("Check".into(), 0),
        Action::Call => ("Call".into(), 0),
        Action::Bet(x) => (format!("Bet {x}"), *x),
        Action::Raise(x) => (format!("Raise to {x}"), *x),
        Action::AllIn(x) => (format!("All-in {x}"), *x),
        Action::Chance(c) => (card_to_string(*c).unwrap_or_default(), 0),
        _ => ("?".into(), 0),
    }
}

pub fn node_view<G: Solved>(game: &mut G, history: &[usize]) -> Result<NodeView, String> {
    game.back_to_root();
    game.apply_history(history);
    let mut v = NodeView::default();
    v.board = game.current_board().iter().map(|&c| card_to_string(c).unwrap_or_default()).collect();
    let tb = game.total_bet_amount();
    v.bets = tb;
    let base_pot = game.starting_pot();
    v.pot = base_pot + 2 * tb[0].min(tb[1]);
    v.stack = game.effective_stack();
    if game.is_terminal_node() {
        v.kind = "terminal".into();
        return Ok(v);
    }
    game.cache_normalized_weights();
    for p in 0..2 {
        let w = game.normalized_weights(p).to_vec();
        v.range_combos[p] = w.iter().map(|&x| x as f64).sum();
        let eq = game.equity(p);
        let ev = game.expected_values(p);
        v.equity[p] = weighted_average_f(&eq, &w);
        v.ev[p] = weighted_average_f(&ev, &w);
        v.curves.push(eq.iter().zip(&w).filter(|(_, &x)| x > 0.0).map(|(&e, &x)| [e, x]).collect());
    }
    if game.is_chance_node() {
        v.kind = "chance".into();
        let mask = game.possible_cards();
        for c in 0..52u8 {
            if mask & (1u64 << c) != 0 {
                v.cards.push((card_to_string(c).unwrap_or_default(), c as usize));
            }
        }
        return Ok(v);
    }
    v.kind = "player".into();
    let p = game.current_player();
    v.player = p;
    v.locked = game.is_locked();
    let actions = game.available_actions();
    for a in &actions {
        let (l, amt) = action_label(a);
        v.actions.push(l);
        v.action_amounts.push(amt);
    }
    let n = game.private_cards(p).len();
    let cards = game.private_cards(p).to_vec();
    let strat = game.strategy();
    let w = game.normalized_weights(p).to_vec();
    let eq = game.equity(p);
    let ev = game.expected_values(p);
    let na = actions.len();
    let raw = game.weights(p).to_vec();
    let board_now = game.current_board();
    let total: f64 = w.iter().map(|&x| x as f64).sum();
    v.action_freqs = (0..na)
        .map(|a| if total > 0.0 { (0..n).map(|h| strat[a * n + h] as f64 * w[h] as f64).sum::<f64>() / total } else { 0.0 })
        .collect();
    let mut grid: Vec<Cell> = (0..169).map(|_| Cell { freqs: vec![0.0; na], ..Default::default() }).collect();
    let bucket_names = ["Strong (65%+ equity)", "Medium (40-65%)", "Weak (under 40%)"];
    let mut buckets: Vec<Bucket> = bucket_names
        .iter()
        .map(|s| Bucket { name: s.to_string(), share: 0.0, freqs: vec![0.0; na] })
        .collect();
    for h in 0..n {
        let wt = w[h] as f64;
        if wt <= 0.0 { continue; }
        let gi = grid_index(cards[h]);
        {
            let (lo, hi) = if cards[h].0 / 4 >= cards[h].1 / 4 { (cards[h].1, cards[h].0) } else { (cards[h].0, cards[h].1) };
            v.combos.push(Combo {
                hand: format!("{}{}", card_to_string(hi).unwrap_or_default(), card_to_string(lo).unwrap_or_default()),
                cell: gi, weight: raw[h] as f64, freqs: (0..na).map(|a| strat[a * n + h] as f64).collect(), equity: eq[h] as f64, ev: ev[h] as f64,
            });
        }
        let c = &mut grid[gi];
        c.weight += wt;
        c.reach += raw[h] as f64;
        c.equity += eq[h] as f64 * wt;
        c.ev += ev[h] as f64 * wt;
        let b = if eq[h] >= 0.65 { 0 } else if eq[h] >= 0.40 { 1 } else { 2 };
        buckets[b].share += wt;
        for a in 0..na {
            let s = strat[a * n + h] as f64 * wt;
            c.freqs[a] += s;
            buckets[b].freqs[a] += s;
        }
    }
    for a in 0..52u8 {
        for b in (a + 1)..52u8 {
            if !board_now.contains(&a) && !board_now.contains(&b) { grid[grid_index((a, b))].full += 1.0; }
        }
    }
    for c in grid.iter_mut() {
        if c.weight > 0.0 {
            c.equity /= c.weight;
            c.ev /= c.weight;
            for f in c.freqs.iter_mut() { *f /= c.weight; }
        }
    }
    for b in buckets.iter_mut() {
        if b.share > 0.0 {
            for f in b.freqs.iter_mut() { *f /= b.share; }
        }
        b.share = if total > 0.0 { b.share / total } else { 0.0 };
    }
    let _ = RANKS;
    v.grid = grid;
    {
        // the player who is not deciding: how much of each hand is left, its value and chance to win
        let o = 1 - p;
        let (oc, ow, oraw, oeq, oev) = (game.private_cards(o), game.normalized_weights(o), game.weights(o), game.equity(o), game.expected_values(o));
        let mut og: Vec<Cell> = (0..169).map(|_| Cell::default()).collect();
        for h in 0..oc.len() {
            let wt = ow[h] as f64;
            if wt <= 0.0 { continue; }
            let c = &mut og[grid_index(oc[h])];
            c.weight += wt; c.reach += oraw[h] as f64; c.equity += oeq[h] as f64 * wt; c.ev += oev[h] as f64 * wt;
        }
        for (i, c) in og.iter_mut().enumerate() {
            c.full = v.grid[i].full;
            if c.weight > 0.0 { c.equity /= c.weight; c.ev /= c.weight; }
        }
        v.other_grid = og;
    }
    v.buckets = buckets;
    Ok(v)
}

#[derive(Serialize, Default, Clone)]
pub struct HandView {
    pub player: usize,
    pub acting: bool,
    pub in_range: bool,
    pub blocked: bool,
    pub freqs: Vec<f64>,
    pub equity: f64,
    pub ev: f64,
}

/// Exact numbers for one specific hand (e.g. "AsKd") at a node.
pub fn hand_view<G: Solved>(game: &mut G, history: &[usize], player: usize, hand: &str) -> Result<HandView, String> {
    let h = hand.trim();
    if h.len() != 4 {
        return Err("Enter a hand like AsKd".into());
    }
    let c1 = card_from_str(&h[..2]).map_err(|e| e.to_string())?;
    let c2 = card_from_str(&h[2..]).map_err(|e| e.to_string())?;
    if c1 == c2 {
        return Err("Pick two different cards".into());
    }
    let key = if c1 < c2 { (c1, c2) } else { (c2, c1) };
    game.back_to_root();
    game.apply_history(history);
    let mut v = HandView { player, ..Default::default() };
    let board = game.current_board();
    if board.contains(&c1) || board.contains(&c2) {
        v.blocked = true;
        return Ok(v);
    }
    if game.is_terminal_node() {
        return Ok(v);
    }
    let idx = game.private_cards(player).iter().position(|&p| p == key || p == (key.1, key.0));
    let Some(i) = idx else { return Ok(v) };
    game.cache_normalized_weights();
    if game.normalized_weights(player)[i] <= 0.0 {
        return Ok(v);
    }
    v.in_range = true;
    v.equity = game.equity(player)[i] as f64;
    v.ev = game.expected_values(player)[i] as f64;
    if !game.is_chance_node() && game.current_player() == player {
        v.acting = true;
        let n = game.private_cards(player).len();
        let s = game.strategy();
        let na = game.available_actions().len();
        v.freqs = (0..na).map(|a| s[a * n + i] as f64).collect();
    }
    Ok(v)
}

// ---------- reviewing a hand that was played ----------

/// One thing that happened after the flop in the hand being reviewed.
#[derive(Deserialize, Clone, Debug)]
pub struct ReviewStep {
    /// "action" or "card"
    pub kind: String,
    /// who acted: 0 = out of position, 1 = in position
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

/// One decision of the hand set against the solve.
#[derive(Serialize, Clone, Debug, Default)]
pub struct ReviewRow {
    /// the line that leads to this decision (for jumping there on the result page)
    pub history: Vec<usize>,
    pub street: String,
    pub board: Vec<String>,
    pub pot: f64,
    /// whether this was the reviewed player's decision
    pub hero: bool,
    pub actions: Vec<String>,
    pub amounts: Vec<i32>,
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
pub struct Review {
    pub rows: Vec<ReviewRow>,
    pub total_loss: f64,
    /// set when the hand leaves what the solve covers before its end, with the reason
    pub stopped: Option<String>,
}

/// Follows a played hand through the solve and prices each of `hero`'s decisions for the exact
/// hand held: the value of every action available, how often the solve takes it, and what the
/// action actually taken gave up.
pub fn review<G: Solved>(game: &mut G, hero: usize, hand: &str, steps: &[ReviewStep]) -> Result<Review, String> {
    let h = hand.trim();
    if h.len() != 4 { return Err("The review needs the two cards that were held, like AsKd.".into()); }
    let c1 = card_from_str(&h[..2]).map_err(|e| e.to_string())?;
    let c2 = card_from_str(&h[2..]).map_err(|e| e.to_string())?;
    let key = if c1 < c2 { (c1, c2) } else { (c2, c1) };
    let mut out = Review::default();
    let mut history: Vec<usize> = vec![];
    game.back_to_root();
    for st in steps {
        if game.is_terminal_node() { out.stopped = Some("The solve ends the hand before the hand history does (a fold or an all-in call in the solve).".into()); break; }
        if st.kind == "card" {
            let card = card_from_str(st.card.trim()).map_err(|_| format!("'{}' is not a card", st.card))?;
            if !game.is_chance_node() { out.stopped = Some("The hand history deals a card where the solve still has betting to do: the two disagree on the bets before it.".into()); break; }
            if card == c1 || card == c2 || game.possible_cards() & (1u64 << card) == 0 { out.stopped = Some(format!("The {} cannot come in this solve (it is in a hand or on the board).", st.card)); break; }
            if let Err(e) = game.prepare_card(card as usize) { out.stopped = Some(e); break; }
            history.push(card as usize);
            game.play(card as usize);
            continue;
        }
        if game.is_chance_node() { out.stopped = Some("The hand history has more betting where the solve deals the next card: the two disagree on the bets before it.".into()); break; }
        let player = game.current_player();
        if player != st.who.min(1) { out.stopped = Some("The hand history and the solve disagree about whose turn it is. This happens when a bet in the hand was much smaller or larger than any size in the solve.".into()); break; }
        let acts = game.available_actions();
        let labels: Vec<(String, i32)> = acts.iter().map(action_label).collect();
        // which action in the solve stands for what was done
        let find = |want: &dyn Fn(&Action) -> bool| acts.iter().position(|a| want(a));
        let (chosen, played_as) = match st.verb.as_str() {
            "fold" => (find(&|a| matches!(a, Action::Fold)), None),
            "check" => (find(&|a| matches!(a, Action::Check)), None),
            "call" => (find(&|a| matches!(a, Action::Call)), None),
            _ => {
                let mut best: Option<(usize, f64)> = None;
                for (i, a) in acts.iter().enumerate() {
                    let amt = match a { Action::Bet(x) | Action::Raise(x) | Action::AllIn(x) => *x as f64, _ => continue };
                    let d = (amt - st.to).abs();
                    if best.map_or(true, |b| d < b.1) { best = Some((i, d)); }
                }
                match best {
                    Some((i, d)) => (Some(i), if d > 0.5 + 0.02 * st.to.abs() { Some(format!("{} to {}", if st.verb == "raise" { "raise" } else { "bet" }, st.to)) } else { None }),
                    None => (None, None),
                }
            }
        };
        let Some(chosen) = chosen else { out.stopped = Some(format!("The solve has no way to {} at this point, so the review stops here.", if st.verb == "bet" || st.verb == "raise" { "bet or raise" } else { st.verb.as_str() })); break };
        let mut row = ReviewRow {
            history: history.clone(), street: ["flop", "turn", "river"][game.current_board().len().clamp(3, 5) - 3].to_string(),
            board: game.current_board().iter().map(|&c| card_to_string(c).unwrap_or_default()).collect(),
            pot: (game.starting_pot() + game.total_bet_amount().iter().sum::<i32>()) as f64,
            hero: player == hero, actions: labels.iter().map(|l| l.0.clone()).collect(), amounts: labels.iter().map(|l| l.1).collect(),
            chosen, played_as, ..Default::default()
        };
        if player == hero {
            let idx = game.private_cards(player).iter().position(|&p| p == key || p == (key.1, key.0));
            game.cache_normalized_weights();
            let Some(i) = idx else {
                out.stopped = Some("This hand is not in the range the solve gives this player, so its decisions cannot be priced. Widen the range in the setup to include it.".into());
                break;
            };
            // The hand itself may have no weight left (the solve would have played it differently
            // earlier); its actions can still be priced as long as some of the player's hands get here.
            let w = game.normalized_weights(player);
            let w = &w[..];
            if !w.iter().any(|&x| x > 0.0) {
                out.stopped = Some("The solve never gets to this point: an action before it is one the solve never takes, so there is nothing sound to compare with from here on.".into());
                break;
            }
            if w[i] <= 0.0 {
                out.stopped = Some("From here on the solve no longer holds this hand: at an earlier decision it always plays it another way, and a solve cannot price a hand it never has. To study this line anyway, lock that earlier decision to what was done and solve again.".into());
                break;
            }
            let n = game.private_cards(player).len(); let na = acts.len();
            let s = game.strategy(); let ev = game.expected_values_detail(player);
            row.freqs = (0..na).map(|a| s[a * n + i] as f64).collect();
            row.evs = (0..na).map(|a| ev[a * n + i] as f64).collect();
            row.best = (0..na).max_by(|&a, &b| row.evs[a].partial_cmp(&row.evs[b]).unwrap_or(std::cmp::Ordering::Equal)).unwrap_or(0);
            row.loss = (row.evs[row.best] - row.evs[chosen]).max(0.0);
            out.total_loss += row.loss;
        }
        out.rows.push(row);
        history.push(chosen);
        game.play(chosen);
    }
    Ok(out)
}

/// 13x13 weights (0..1) for a range string, chart layout (row/col 0 = Ace, suited above the diagonal).
pub fn range_grid(range: &str) -> Result<Vec<f32>, String> {
    let r: Range = range.parse().map_err(|e: String| e)?;
    let mut w = vec![0.0; 169];
    for row in 0..13usize {
        for col in 0..13usize {
            let (r1, r2) = (12 - row as u8, 12 - col as u8);
            w[row * 13 + col] = match row.cmp(&col) {
                std::cmp::Ordering::Equal => r.get_weight_pair(r1),
                std::cmp::Ordering::Less => r.get_weight_suited(r1, r2),
                std::cmp::Ordering::Greater => r.get_weight_offsuit(r1, r2),
            };
        }
    }
    Ok(w)
}

impl StudyState {
    pub fn hand(&mut self, locked: bool, history: &[usize], player: usize, hand: &str) -> Result<HandView, String> {
        if let Some(lib) = self.lib.as_mut() {
            if lib.needs_turn(history)?.is_some() { return Err(TURN_NOT_SOLVED.into()); }
            lib.show_locked = locked;
            let v = hand_view(lib, history, player, hand);
            lib.show_locked = false;
            return v;
        }
        hand_view(self.game(locked)?, history, player, hand)
    }
    pub fn review(&mut self, locked: bool, hero: usize, hand: &str, steps: &[ReviewStep]) -> Result<Review, String> {
        // with a library file each turn the hand reaches is solved on the way
        if let Some(lib) = self.lib.as_mut() { return review(lib, hero, hand, steps); }
        review(self.game(locked)?, hero, hand, steps)
    }
}


// ---------- hand-made locks on top of a finished solve ----------

/// "This player does this here": a fixed action mix for the whole range at one decision, or for
/// some chart squares only (the other hands stay free to adjust).
#[derive(Deserialize, Clone, Debug)]
pub struct ManualLock {
    pub history: Vec<usize>,
    #[serde(default)]
    pub cells: Vec<usize>,
    /// exact hands ("AhKd") the lock covers, for a selection that splits a chart square (flush draws,
    /// say). When given, it is used and `cells` is not.
    #[serde(default)]
    pub hands: Vec<String>,
    pub freqs: Vec<f32>,
}

impl ManualLock {
    /// Does the lock cover this exact hand?
    fn covers(&self, cards: (u8, u8)) -> bool {
        if !self.hands.is_empty() {
            let (hi, lo) = if cards.0 >= cards.1 { cards } else { (cards.1, cards.0) };
            let name = format!("{}{}", card_to_string(hi).unwrap_or_default(), card_to_string(lo).unwrap_or_default());
            return self.hands.iter().any(|h| *h == name);
        }
        self.cells.is_empty() || self.cells.contains(&grid_index(cards))
    }
}

/// Solves the spot again with the given locks (and the spec's habits, if any) in place, reusing the
/// normal solve already in hand. The normal solve is handed back whatever happens.
pub fn relock(mut base: PostFlopGame, spec: &StudySpec, locks: &[ManualLock], prog: &StudyProgress, mut summary: StudySummary) -> (PostFlopGame, Result<(PostFlopGame, StudySummary, f32), String>) {
    let weight = if spec.leaks.is_empty() { 1.0 } else { spec.confidence };
    let pool = match rayon::ThreadPoolBuilder::new().num_threads(spec.threads).build() { Ok(p) => p, Err(e) => return (base, Err(e.to_string())) };
    let out = pool.install(|| -> Result<(PostFlopGame, StudySummary, f32), String> {
        prog.cancel.store(false, Ordering::Relaxed);
        prog.iter.store(0, Ordering::Relaxed);
        prog.phase.store(2, Ordering::Relaxed);
        let mut g = build_game(spec)?;
        g.allocate_memory(true);
        let mut n = 0;
        if !spec.leaks.is_empty() {
            n += collect_locks(&mut base, &spec.leaks, spec.freeze_rest, |hist, strat| {
                g.apply_history(hist);
                g.lock_current_strategy_with_weight(strat, weight);
            });
        }
        for l in locks {
            base.apply_history(&l.history);
            if base.is_terminal_node() || base.is_chance_node() { return Err("A lock points at a place where nobody acts.".into()); }
            let player = base.current_player();
            let hands = base.private_cards(player).to_vec();
            let na = base.available_actions().len();
            if l.freqs.len() != na { return Err("A lock has the wrong number of actions for its decision.".into()); }
            let total: f32 = l.freqs.iter().sum();
            if l.freqs.iter().any(|f| !(0.0..=1.0001).contains(f)) || (total - 1.0).abs() > 0.02 { return Err("The percentages in a lock must add up to 100.".into()); }
            let mut strat = vec![0.0f32; na * hands.len()];
            for (h, &cards) in hands.iter().enumerate() {
                if l.covers(cards) {
                    for a in 0..na { strat[a * hands.len() + h] = l.freqs[a] / total; }
                }
            }
            g.apply_history(&l.history);
            // a later lock at the same decision adds to an earlier one, hand by hand
            if let Some(prev) = g.current_locking_strategy() {
                for h in 0..hands.len() {
                    if (0..na).all(|a| strat[a * hands.len() + h] == 0.0) { for a in 0..na { strat[a * hands.len() + h] = prev[a * hands.len() + h]; } }
                }
            }
            g.lock_current_strategy_with_weight(&strat, weight);
            n += 1;
        }
        base.back_to_root();
        g.back_to_root();
        prog.phase.store(3, Ordering::Relaxed);
        let t = Instant::now();
        let expl = run_solve(&g, spec, prog);
        if prog.cancel.load(Ordering::Relaxed) { return Err("Solve cancelled".into()); }
        finalize(&mut g);
        summary.locked = true;
        summary.locked_secs = t.elapsed().as_secs_f64();
        summary.locked_expl_pct = (expl / spec.pot as f32 * 100.0) as f64;
        summary.locked_ev = root_ev(&mut g);
        if let (Some(icm), Some(v)) = (pot_icm(spec)?, summary.icm.as_mut()) { v.locked_share = [icm.share_pct(0, summary.locked_ev[0]), icm.share_pct(1, summary.locked_ev[1])]; }
        summary.locked_nodes = n;
        summary.swap_mode = false;
        Ok((g, summary, weight))
    });
    base.back_to_root();
    (base, out)
}

impl StudyState {
    /// Takes the normal solve out for a re-solve with locks; `finish_relock` puts things back.
    pub fn begin_relock(&mut self) -> Result<(PostFlopGame, StudySummary), String> {
        if self.lib.is_some() { return Err("A library file holds the flop only, so it cannot be solved again with a lock. Solve the spot yourself from Study a spot to lock it.".into()); }
        let summary = self.summary.clone().ok_or("No solved game yet")?;
        self.game(false)?;
        self.locked = None;
        self.locked_file = None;
        self.cache.clear();
        Ok((self.base.take().unwrap(), summary))
    }
    pub fn finish_relock(&mut self, base: PostFlopGame, out: Result<(PostFlopGame, StudySummary, f32), String>) -> StudySummary {
        self.base = Some(base);
        self.swap_mode = false;
        match out {
            Ok((g, summary, weight)) => { self.locked = Some(g); self.confidence = weight; self.summary = Some(summary.clone()); summary }
            Err(e) => {
                let mut s = self.summary.clone().unwrap_or_default();
                s.locked = false; s.locked_nodes = 0;
                self.summary = Some(s.clone());
                s.error = Some(e);
                s
            }
        }
    }
}

/// Solves one turn of the library file on screen again with hand-made locks. Every lock has to sit
/// after the same turn card; the flop itself is stored, not solved, so it cannot take a lock.
pub fn relock_lib(mut lib: plib::LibGame, spec: &StudySpec, locks: &[ManualLock], prog: &StudyProgress, mut summary: StudySummary) -> (plib::LibGame, Result<StudySummary, String>) {
    let out = (|| -> Result<StudySummary, String> {
        lib.show_locked = false;
        if locks.is_empty() { return Err("Set a lock first.".into()); }
        let mut at: Option<(Vec<usize>, u8)> = None;
        let mut rest = vec![];
        for l in locks {
            let Some((flop, card, after)) = lib.split_turn(&l.history)? else {
                return Err("A library file stores the flop instead of solving it, so a lock has to sit on the turn or river. Pick a turn card first, or solve the spot yourself from Study a spot to lock the flop.".into());
            };
            match &at {
                Some((f, c)) if *f != flop || *c != card => return Err("With a library file, every lock has to sit after the same flop line and the same turn card. Remove the locks from the other turn first.".into()),
                _ => at = Some((flop, card)),
            }
            rest.push(after);
        }
        let (flop, card) = at.unwrap();
        prog.cancel.store(false, Ordering::Relaxed);
        prog.iter.store(0, Ordering::Relaxed);
        prog.max_iter.store(1000, Ordering::Relaxed);
        prog.expl_milli_pct.store(u32::MAX, Ordering::Relaxed);
        prog.phase.store(3, Ordering::Relaxed);
        let opts = plib::ResolveOpts { accuracy_pct: 0.1, max_seconds: 120.0, max_iterations: 1000 };
        let report = |it: u32, pct: f32, _secs: f64| -> bool {
            prog.iter.store(it, Ordering::Relaxed);
            prog.expl_milli_pct.store((pct * 1000.0).max(0.0) as u32, Ordering::Relaxed);
            !prog.cancel.load(Ordering::Relaxed)
        };
        let pool = rayon::ThreadPoolBuilder::new().num_threads(spec.threads.max(1)).build().map_err(|e| e.to_string())?;
        pool.install(|| -> Result<StudySummary, String> {
            let base = lib.solve_turn(&flop, card, &opts, Some(&report))?;
            let mut turn_locks = vec![];
            for (l, after) in locks.iter().zip(&rest) {
                lib.apply_history(&l.history);
                if lib.is_terminal_node() || lib.is_chance_node() { return Err("A lock points at a place where nobody acts.".into()); }
                let hands = lib.private_cards(lib.current_player());
                let na = lib.available_actions().len();
                if l.freqs.len() != na { return Err("A lock has the wrong number of actions for its decision.".into()); }
                let total: f32 = l.freqs.iter().sum();
                if l.freqs.iter().any(|f| !(0.0..=1.0001).contains(f)) || (total - 1.0).abs() > 0.02 { return Err("The percentages in a lock must add up to 100.".into()); }
                let mut strat = vec![0.0f32; na * hands.len()];
                for (h, &cards) in hands.iter().enumerate() {
                    if l.covers(cards) {
                        for a in 0..na { strat[a * hands.len() + h] = l.freqs[a] / total; }
                    }
                }
                turn_locks.push(plib::TurnLock { history: after.clone(), strategy: strat });
            }
            prog.iter.store(0, Ordering::Relaxed);
            let t = Instant::now();
            let info = lib.lock_turn(&flop, card, &turn_locks, &opts, Some(&report))?.ok_or("No lock was set.")?;
            if prog.cancel.load(Ordering::Relaxed) { lib.clear_locks(); return Err("Solve cancelled".into()); }
            summary.locked = true;
            summary.locked_nodes = locks.len();
            summary.locked_secs = t.elapsed().as_secs_f64();
            summary.locked_expl_pct = info.accuracy_pct;
            summary.locked_ev = summary.base_ev; // the stored flop does not move; the turn's own values are in turn_lock
            summary.swap_mode = false;
            summary.turn_lock = Some(TurnLockNote { flop: flop.clone(), card: card_to_string(card).unwrap_or_default(), pot: info.pot, base_ev: base.ev, locked_ev: info.ev, secs: info.seconds, expl_pct: info.accuracy_pct, base_expl_pct: base.accuracy_pct });
            Ok(summary)
        })
    })();
    lib.back_to_root();
    (lib, out)
}

/// Solve again with hand-made locks, whichever kind of solve is on screen: a whole solve is solved
/// again from the flop; a library file has the locks' turn solved again.
pub fn relock_any(state: &Mutex<StudyState>, spec: &StudySpec, locks: &[ManualLock], prog: &StudyProgress) -> Result<StudySummary, String> {
    // No locks and no habit: nothing to solve. Drop the locked solve and show the normal one again.
    if locks.is_empty() && spec.leaks.is_empty() {
        let mut st = state.lock().unwrap();
        if let Some(l) = st.lib.as_mut() { l.clear_locks(); l.show_locked = false; }
        st.locked = None;
        st.locked_file = None;
        st.cache.clear();
        let mut s = st.summary.clone().ok_or("No solved game yet")?;
        s.locked = false; s.locked_nodes = 0; s.turn_lock = None; s.error = None;
        st.summary = Some(s.clone());
        return Ok(s);
    }
    let lib = state.lock().unwrap().lib.take();
    if let Some(lib) = lib {
        let summary = state.lock().unwrap().summary.clone().unwrap_or_default();
        let (lib, out) = relock_lib(lib, spec, locks, prog, summary);
        prog.phase.store(if out.is_ok() { 4 } else { 5 }, Ordering::Relaxed);
        let mut st = state.lock().unwrap();
        st.lib = Some(lib);
        st.cache.clear();
        return Ok(match out {
            Ok(s) => { st.summary = Some(s.clone()); s }
            Err(e) => {
                if let Some(l) = st.lib.as_mut() { l.clear_locks(); }
                let mut s = st.summary.clone().unwrap_or_default();
                s.locked = false; s.locked_nodes = 0; s.turn_lock = None;
                st.summary = Some(s.clone());
                s.error = Some(e);
                s
            }
        });
    }
    let (base, summary) = state.lock().unwrap().begin_relock()?;
    let (base, out) = relock(base, spec, locks, prog, summary);
    prog.phase.store(if out.is_ok() { 4 } else { 5 }, Ordering::Relaxed);
    Ok(state.lock().unwrap().finish_relock(base, out))
}

/// Takes the normal solve on screen further: to `accuracy_pct` of the pot, or `more_iters` more
/// iterations, whichever comes first. Needs the working numbers kept at the end of the last run
/// (`can_continue`). Any locked solve is dropped, since it was built on the answer being replaced.
pub fn continue_any(state: &Mutex<StudyState>, spec: &StudySpec, accuracy_pct: f32, more_iters: u32, prog: &StudyProgress) -> Result<StudySummary, String> {
    let dir = slot_dir(state.lock().unwrap().slot);
    let path = dir.join(REGRET_FILE);
    let (mut base, mut summary) = {
        let mut st = state.lock().unwrap();
        if st.parked() { st.game(false)?; } // a tab that was put aside comes back into memory first
        if st.lib.is_some() { return Err("A library file stores the flop only and cannot be solved further. Solve the spot from Study a spot to continue it.".into()); }
        let summary = st.summary.clone().ok_or("No solved game yet")?;
        if !summary.can_continue || !path.exists() { return Err("This solve's working numbers were not kept, so it cannot be taken further. Solve it again with a tighter accuracy.".into()); }
        if st.swap_mode || st.base.is_none() { return Err("The normal solve is parked on disk to save memory and cannot be taken further.".into()); }
        st.clear_shelf();
        let summary = st.summary.clone().unwrap_or(summary);
        st.locked = None; st.locked_file = None; st.base_file = None; st.cache.clear();
        (st.base.take().unwrap(), summary)
    };
    prog.cancel.store(false, Ordering::Relaxed);
    prog.iter.store(summary.base_iters, Ordering::Relaxed);
    prog.phase.store(1, Ordering::Relaxed);
    let out = (|| -> Result<(), String> {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(spec.threads.max(1)).build().map_err(|e| e.to_string())?;
        pool.install(|| -> Result<(), String> {
            let t = Instant::now();
            let read = (|| -> std::io::Result<()> { let mut r = BufReader::with_capacity(4 << 20, std::fs::File::open(&path)?); base.restore_regrets(&mut r) })();
            if let Err(e) = read {
                // the strategy is untouched: put the values back and keep the solve as it was
                if !base.is_solved() { finalize(&mut base); }
                let _ = std::fs::remove_file(&path);
                summary.can_continue = false;
                return Err(format!("Could not read the solve's working numbers back ({e}). The solve is unchanged."));
            }
            let start = summary.base_iters;
            let mut expl = run_solve_from(&base, spec.pot, accuracy_pct, start, start.saturating_add(more_iters.max(1)), prog);
            summary.base_iters = prog.iter.load(Ordering::Relaxed).max(start);
            summary.stopped = prog.cancel.load(Ordering::Relaxed);
            if expl == f32::MAX { expl = compute_exploitability(&base); }
            summary.can_continue = keep_regrets(&base, &dir);
            finalize(&mut base);
            summary.base_secs += t.elapsed().as_secs_f64();
            summary.base_expl_pct = (expl / spec.pot as f32 * 100.0) as f64;
            summary.base_ev = root_ev(&mut base);
            summary.locked = false; summary.locked_nodes = 0; summary.turn_lock = None; summary.error = None;
            if let (Some(icm), Some(v)) = (pot_icm(spec)?, summary.icm.as_mut()) {
                let sh = [icm.share_pct(0, summary.base_ev[0]), icm.share_pct(1, summary.base_ev[1])];
                v.base_share = sh; v.locked_share = sh;
            }
            Ok(())
        })
    })();
    let mut st = state.lock().unwrap();
    st.base = Some(base);
    st.cache.clear();
    st.summary = Some(summary.clone());
    prog.phase.store(if out.is_ok() { 4 } else { 5 }, Ordering::Relaxed);
    match out { Ok(()) => Ok(summary), Err(e) => { summary.error = Some(e); Ok(summary) } }
}

// ---------- saved solves ----------

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LibraryEntry {
    pub id: String,
    pub name: String,
    pub saved_at: u64,
    /// "two" or "three" players, or "flop": a small library file (two players, flop only).
    ///  Three-player entries made before 0.13.4 keep the spot only
    /// (`meta.solved` is absent or false) and are solved again when opened.
    pub kind: String,
    pub bytes: u64,
    #[serde(default)]
    pub summary: Option<StudySummary>,
    #[serde(default)]
    pub confidence: f32,
    /// whatever the screen needs to show the spot again
    pub meta: serde_json::Value,
}

pub fn library_dir() -> PathBuf {
    let root = std::env::var_os("PONTIAC_LIBRARY").map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("PontiacSolver").join("library")))
        .or_else(|| std::env::var_os("HOME").map(|d| PathBuf::from(d).join(".local/share/pontiac-solver/library")))
        .unwrap_or_else(|| std::env::temp_dir().join("pontiac-solver-library"));
    let _ = std::fs::create_dir_all(&root);
    root
}

fn safe_id(id: &str) -> Result<PathBuf, String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') { return Err("Unknown saved solve".into()); }
    Ok(library_dir().join(id))
}

pub fn library_list() -> Vec<LibraryEntry> {
    let mut out: Vec<LibraryEntry> = std::fs::read_dir(library_dir()).into_iter().flatten().flatten()
        .filter_map(|e| std::fs::read_to_string(e.path().join("entry.json")).ok())
        .filter_map(|t| serde_json::from_str(&t).ok()).collect();
    out.sort_by(|a, b| b.saved_at.cmp(&a.saved_at));
    out
}

pub fn library_delete(id: &str) -> Result<(), String> {
    std::fs::remove_dir_all(safe_id(id)?).map_err(|e| format!("Could not delete it: {e}"))
}

fn new_entry(name: &str, kind: &str, meta: serde_json::Value) -> Result<(LibraryEntry, PathBuf), String> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let id = format!("s{now}");
    let dir = safe_id(&id)?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create the library folder: {e}"))?;
    Ok((LibraryEntry { id, name: name.trim().chars().take(120).collect(), saved_at: (now / 1000) as u64, kind: kind.into(), bytes: 0, summary: None, confidence: 1.0, meta }, dir))
}

fn write_entry(e: &LibraryEntry, dir: &std::path::Path) -> Result<(), String> {
    std::fs::write(dir.join("entry.json"), serde_json::to_string(e).map_err(|x| x.to_string())?).map_err(|x| format!("Could not write to the library: {x}"))
}

/// Keeps a three-player spot. When a finished solve is given it is stored whole and reopens
/// without solving (`meta.solved` says so); otherwise only the spot is kept.
pub fn library_save_three(st: Option<&multiway::study::State3>, name: &str, mut meta: serde_json::Value) -> Result<LibraryEntry, String> {
    let solved = st.map_or(false, |s| s.base.is_some() && s.summary.is_some());
    if let Some(m) = meta.as_object_mut() { m.insert("solved".into(), serde_json::Value::Bool(solved)); }
    let (mut e, dir) = new_entry(name, "three", meta)?;
    let result = (|| -> Result<(), String> {
        if let (true, Some(st)) = (solved, st) {
            let target = dir.join("solve.p3");
            multiway::save::save_file(st, "", &target.to_string_lossy()).map_err(|x| format!("Could not save the solve: {x}"))?;
            e.bytes = std::fs::metadata(&target).map(|m| m.len()).unwrap_or(0);
        }
        write_entry(&e, &dir)
    })();
    if let Err(x) = result { let _ = std::fs::remove_dir_all(&dir); return Err(x); }
    Ok(e)
}

/// Reads a stored three-player solve back.
pub fn library_open_three(id: &str) -> Result<multiway::study::State3, String> {
    let file = safe_id(id)?.join("solve.p3");
    if !file.exists() { return Err("That entry keeps the spot only; it has to be solved again.".into()); }
    Ok(multiway::save::load_file(&file.to_string_lossy()).map_err(|x| format!("That saved solve could not be opened: {x}"))?.0)
}

/// What a library file's whole solve said about each card at a point where a card is dealt.
#[derive(Serialize, Clone, Debug)]
pub struct CardNote { pub id: usize, pub ev: [f32; 2], pub equity: [f32; 2], pub bet: f32 }

/// How a turn solved from a library file went, for the screen.
#[derive(Serialize, Clone, Debug, Default)]
pub struct TurnSolve { pub card: String, pub secs: f64, pub iterations: u32, pub expl_pct: f64, pub pot: i32, pub ev: [f64; 2], pub stored_ev: [f64; 2], pub bet: f64, pub stored_bet: f64 }

impl From<&plib::ResolveInfo> for TurnSolve {
    fn from(i: &plib::ResolveInfo) -> Self { TurnSolve { card: card_to_string(i.card).unwrap_or_default(), secs: i.seconds, iterations: i.iterations, expl_pct: i.accuracy_pct, pot: i.pot, ev: i.ev, stored_ev: i.stored_ev, bet: i.bet, stored_bet: i.stored_bet } }
}

/// Solves the turn a history needs from the library file on screen. The file is taken out of
/// `take` and handed back through `put`, so the screen's lock is not held while solving.
pub fn solve_turn(mut lib: plib::LibGame, history: &[usize], accuracy_pct: f32, max_seconds: f64, threads: usize, prog: &StudyProgress) -> (plib::LibGame, Result<Option<TurnSolve>, String>) {
    let out = (|| -> Result<Option<TurnSolve>, String> {
        let Some((flop, card)) = lib.needs_turn(history)? else { return Ok(None) };
        prog.cancel.store(false, Ordering::Relaxed);
        prog.iter.store(0, Ordering::Relaxed);
        prog.max_iter.store(1000, Ordering::Relaxed);
        prog.expl_milli_pct.store(u32::MAX, Ordering::Relaxed);
        prog.phase.store(1, Ordering::Relaxed);
        let opts = plib::ResolveOpts { accuracy_pct: if accuracy_pct > 0.0 { accuracy_pct } else { 0.1 }, max_seconds: if max_seconds > 0.0 { max_seconds } else { 60.0 }, max_iterations: 1000 };
        let report = |it: u32, pct: f32, _secs: f64| -> bool {
            prog.iter.store(it, Ordering::Relaxed);
            prog.expl_milli_pct.store((pct * 1000.0).max(0.0) as u32, Ordering::Relaxed);
            !prog.cancel.load(Ordering::Relaxed)
        };
        let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().map_err(|e| e.to_string())?;
        let info = pool.install(|| lib.solve_turn(&flop, card, &opts, Some(&report)))?;
        Ok(Some(TurnSolve::from(&info)))
    })();
    (lib, out)
}

impl StudyState {
    /// At a point of a library file where a card is dealt: what the whole solve said about each card.
    pub fn card_notes(&mut self, history: &[usize]) -> Result<Vec<CardNote>, String> {
        let Some(lib) = self.lib.as_mut() else { return Ok(vec![]) };
        if lib.needs_turn(history)?.is_some() { return Ok(vec![]); }
        lib.apply_history(history);
        Ok(lib.card_infos().iter().map(|c| CardNote { id: c.card as usize, ev: c.ev, equity: c.equity, bet: c.bet }).collect())
    }

    /// How the turn under a history was solved (None on the flop or with a whole solve).
    pub fn turn_note(&mut self, history: &[usize]) -> Result<Option<TurnSolve>, String> {
        let Some(lib) = self.lib.as_mut() else { return Ok(None) };
        if lib.needs_turn(history)?.is_some() { return Ok(None); }
        lib.apply_history(history);
        Ok(lib.turn_info().map(TurnSolve::from))
    }

    /// Keeps the flop of the normal solve on screen as a small library file: flop strategy and
    /// values only, turn and river solved again when it is opened.
    pub fn library_share(&mut self, name: &str, meta: serde_json::Value) -> Result<LibraryEntry, String> {
        let mut summary = self.summary.clone().ok_or("No solved game to save")?;
        summary.locked = false; summary.locked_nodes = 0; summary.swap_mode = false; summary.payoffs = vec![]; summary.icm = None;
        let (mut e, dir) = new_entry(name, "flop", meta.clone())?;
        let result = (|| -> Result<(), String> {
            let header = serde_json::json!({"made_by": format!("Pontiac Solver {}", env!("CARGO_PKG_VERSION")), "name": e.name, "app": meta, "summary": summary, "created": e.saved_at});
            let file = plib::pack(self.game(false)?, header)?;
            e.bytes = file.save(&dir.join("flop.plib").to_string_lossy(), 8)?;
            e.summary = Some(summary.clone());
            write_entry(&e, &dir)
        })();
        if let Err(x) = result { let _ = std::fs::remove_dir_all(&dir); return Err(x); }
        Ok(e)
    }
}

/// The bytes of a library file kept in the library, to hand to someone else.
pub fn library_export(id: &str) -> Result<Vec<u8>, String> {
    std::fs::read(safe_id(id)?.join("flop.plib")).map_err(|_| "That entry has no small file to share. Open it and use \"Save a small file to share\".".to_string())
}

/// Adds a library file from someone else (or from the headless program) to the library.
pub fn library_import(bytes: &[u8], file_name: &str) -> Result<LibraryEntry, String> { library_import_as(bytes, file_name, None, None) }

/// The same, with a name of the caller's choosing and a note of the pack the file came from.
fn library_import_as(bytes: &[u8], file_name: &str, name_as: Option<&str>, pack: Option<serde_json::Value>) -> Result<LibraryEntry, String> {
    let file = plib::LibFile::from_bytes(bytes)?;
    let h = &file.header;
    let fallback = std::path::Path::new(file_name).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let name = name_as.map(|s| s.to_string()).or_else(|| h.get("name").and_then(|x| x.as_str()).map(|s| s.to_string()).filter(|s| !s.trim().is_empty())).unwrap_or(fallback);
    // files from the app carry the screen's own description of the spot; files from the headless
    // program carry the spot file instead, which the screen turns into the same thing
    let meta = match h.get("app") { Some(m) if m.is_object() => m.clone(), _ => serde_json::json!({"headless": {"names": h.get("names"), "spot": h.get("spot"), "chips_per_bb": h.get("chips_per_bb"), "board": h.get("board"), "solve": h.get("solve"), "tree": h.get("tree")}}) };
    let summary: StudySummary = h.get("summary").and_then(|s| serde_json::from_value(s.clone()).ok()).unwrap_or_else(|| {
        let s = h.get("solve").cloned().unwrap_or_default();
        let names: Vec<String> = h.get("names").and_then(|n| serde_json::from_value(n.clone()).ok()).unwrap_or_default();
        let chips = h.get("chips_per_bb").and_then(|x| x.as_f64()).unwrap_or(100.0);
        let ev = |i: usize| names.get(i).and_then(|n| s.get("ev_bb").and_then(|e| e.get(n)).and_then(|x| x.as_f64())).unwrap_or(0.0) * chips;
        StudySummary { base_ev: [ev(0), ev(1)], base_expl_pct: s.get("exploitability_pct").and_then(|x| x.as_f64()).unwrap_or(0.0), base_secs: s.get("runtime_seconds").and_then(|x| x.as_f64()).unwrap_or(0.0), ..Default::default() }
    });
    let mut meta = meta;
    if let (Some(p), Some(m)) = (pack, meta.as_object_mut()) { m.insert("pack".into(), p); }
    let (mut e, dir) = new_entry(if name.is_empty() { "Library file" } else { &name }, "flop", meta)?;
    let result = (|| -> Result<(), String> {
        std::fs::write(dir.join("flop.plib"), bytes).map_err(|x| format!("Could not write to the library: {x}"))?;
        e.bytes = bytes.len() as u64;
        e.summary = Some(summary);
        write_entry(&e, &dir)
    })();
    if let Err(x) = result { let _ = std::fs::remove_dir_all(&dir); return Err(x); }
    Ok(e)
}

// ---------- packs: folders of library files made by a sweep (one spot over many flops) ----------

/// One flop of a pack, from the sweep's own table (`rows.jsonl`).
#[derive(Serialize, Clone, Debug, Default)]
pub struct PackFlop {
    pub flop: String, pub file: String, pub bytes: u64, pub accuracy_pct: f64, pub weight: f64,
    /// "ace high", "paired", "two tone" and so on, as the sweep wrote them
    pub height: String, pub pairing: String, pub suits: String, pub connected: String,
    /// how often the first player to act bets, and how often the other bets after a check
    pub first_bets: f64, pub second_bets: f64,
    /// who those two are
    pub first_player: String, pub second_player: String,
    /// each player's chance to win and what the range is worth in big blinds, in the spot's seat order
    pub equity: [f64; 2], pub ev_bb: [f64; 2],
    /// whether the file is there
    pub present: bool,
}
#[derive(Serialize, Clone, Debug, Default)]
pub struct Pack {
    pub id: String, pub path: String, pub name: String,
    /// what the spot is, when the sweep's spot file said (stack, the play before the flop, the bet sizes)
    pub title: String, pub detail: String,
    pub players: Vec<String>, pub flops: Vec<PackFlop>,
    /// false when the folder has gone (an unplugged drive, a moved folder)
    pub found: bool,
}

fn packs_file() -> PathBuf { library_dir().join("packs.json") }
fn pack_paths() -> Vec<String> { std::fs::read_to_string(packs_file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
fn pack_id(path: &str) -> String {
    // a short, stable name for a folder path
    let mut h: u64 = 1469598103934665603;
    for b in path.as_bytes() { h ^= *b as u64; h = h.wrapping_mul(1099511628211); }
    format!("p{h:016x}")
}
fn read_pack(path: &str) -> Pack {
    let dir = Path::new(path);
    let name = dir.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| path.to_string());
    let mut pack = Pack { id: pack_id(path), path: path.to_string(), name: name.clone(), title: name, ..Default::default() };
    let Ok(text) = std::fs::read_to_string(dir.join("rows.jsonl")) else { return pack };
    pack.found = true;
    let s = |v: &serde_json::Value, k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let n = |v: Option<&serde_json::Value>| v.and_then(|x| x.as_f64()).unwrap_or(0.0);
    for line in text.lines() {
        let Ok(r) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        if pack.players.is_empty() {
            let key: serde_json::Value = r.get("spot_key").and_then(|k| k.as_str()).and_then(|k| serde_json::from_str(k).ok()).unwrap_or_default();
            pack.players = key.get("players").and_then(|p| serde_json::from_value(p.clone()).ok()).unwrap_or_default();
            if let Some(m) = key.get("made_from") {
                let stack = n(m.get("stack_bb")); let ante = n(m.get("ante_bb_each"));
                let line = s(m, "preflop_line");
                if stack > 0.0 && !line.is_empty() { pack.title = format!("{stack} bb {}, {}", if ante > 0.0 { "with an ante" } else { "no ante" }, line.replace(" > ", ", ")); }
                pack.detail = [s(m, "bet_menu"), { let c = s(m, "chart"); if c.is_empty() { c } else { format!("ranges from the chart {c}") } }].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
            }
        }
        let file = s(&r, "file"); if file.is_empty() || file.contains(['/', '\\']) { continue; }
        let t = r.get("texture").cloned().unwrap_or_default();
        let pl = |i: usize, k: &str| pack.players.get(i).and_then(|p| r.get("players").and_then(|x| x.get(p)).and_then(|x| x.get(k))).and_then(|x| x.as_f64()).unwrap_or(0.0);
        pack.flops.push(PackFlop {
            flop: s(&r, "flop"), bytes: n(r.get("bytes")) as u64, accuracy_pct: n(r.get("exploitability_pct")), weight: n(r.get("weight")),
            height: s(&t, "height"), pairing: s(&t, "pairing"), suits: s(&t, "suits"), connected: s(&t, "connected"),
            first_bets: n(r.get("first_to_act").and_then(|x| x.get("bets"))), second_bets: n(r.get("after_a_check").and_then(|x| x.get("bets"))),
            first_player: r.get("first_to_act").map(|x| s(x, "player")).unwrap_or_default(), second_player: r.get("after_a_check").map(|x| s(x, "player")).unwrap_or_default(),
            equity: [pl(0, "equity"), pl(1, "equity")], ev_bb: [pl(0, "ev_bb"), pl(1, "ev_bb")],
            present: dir.join(&file).is_file(), file,
        });
    }
    pack
}
/// The packs the library knows about, each read fresh from its folder (a sweep still running adds flops as it goes).
pub fn library_packs() -> Vec<Pack> { pack_paths().iter().map(|p| read_pack(p)).collect() }
/// Adds a folder: either one sweep's output (it holds `rows.jsonl`), or a folder of such folders. Nothing is copied.
pub fn library_pack_add(path: &str) -> Result<Vec<Pack>, String> {
    let dir = Path::new(path.trim());
    if !dir.is_dir() { return Err("That folder was not found.".into()); }
    let mut found: Vec<String> = Vec::new();
    if dir.join("rows.jsonl").is_file() { found.push(dir.to_string_lossy().to_string()); }
    else {
        let mut subs: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.join("rows.jsonl").is_file()).collect();
        subs.sort();
        found.extend(subs.iter().map(|p| p.to_string_lossy().to_string()));
    }
    if found.is_empty() { return Err("No pack in that folder: a pack is a folder with a file named rows.jsonl and one .plib file for each flop, as the sweep writes them.".into()); }
    let mut all = pack_paths();
    for f in found { if !all.contains(&f) { all.push(f); } }
    std::fs::write(packs_file(), serde_json::to_string(&all).map_err(|e| e.to_string())?).map_err(|e| format!("Could not write to the library: {e}"))?;
    Ok(library_packs())
}
/// Takes a pack off the list. Its folder and files are left alone.
pub fn library_pack_remove(id: &str) -> Result<Vec<Pack>, String> {
    let all: Vec<String> = pack_paths().into_iter().filter(|p| pack_id(p) != id).collect();
    std::fs::write(packs_file(), serde_json::to_string(&all).map_err(|e| e.to_string())?).map_err(|e| format!("Could not write to the library: {e}"))?;
    Ok(library_packs())
}
/// One flop of a pack as a library entry, ready to open. The first time, the file is copied into the library
/// (tens of kilobytes); after that the same entry is handed back.
pub fn library_pack_entry(id: &str, file: &str) -> Result<LibraryEntry, String> {
    let path = pack_paths().into_iter().find(|p| pack_id(p) == id).ok_or("That pack is no longer on the list.")?;
    if file.is_empty() || file.contains(['/', '\\']) || !file.ends_with(".plib") { return Err("Unknown file".into()); }
    let mark = serde_json::json!({ "id": id, "file": file });
    if let Some(e) = library_list().into_iter().find(|e| e.meta.get("pack") == Some(&mark)) { return Ok(e); }
    let pack = read_pack(&path);
    let flop = pack.flops.iter().find(|f| f.file == file).map(|f| f.flop.clone()).unwrap_or_default();
    let bytes = std::fs::read(Path::new(&path).join(file)).map_err(|_| "That flop's file is not in the pack's folder.".to_string())?;
    library_import_as(&bytes, file, Some(&format!("{} · {}", pack.title, flop)), Some(mark))
}

impl StudyState {
    /// Writes the solve on screen (and its locked version, if any) to the library.
    pub fn library_save(&mut self, name: &str, meta: serde_json::Value) -> Result<LibraryEntry, String> {
        if self.lib.is_some() { return Err("This is a library file already; it is in the library.".into()); }
        let summary = self.summary.clone().ok_or("No solved game to save")?;
        let (mut e, dir) = new_entry(name, "two", meta)?;
        let result = (|| -> Result<(), String> {
            for locked in [false, true] {
                if locked && !summary.locked { continue; }
                let target = dir.join(if locked { "locked.bin" } else { "base.bin" });
                let (mem, file) = if locked { (self.locked.as_ref(), self.locked_file.as_ref()) } else { (self.base.as_ref(), self.base_file.as_ref()) };
                match (mem, file) {
                    (Some(g), _) => save_data_to_file(g, "", &target, SAVE_LEVEL).map_err(|x| format!("Could not save the solve: {x}"))?,
                    (None, Some(f)) => { std::fs::copy(f, &target).map_err(|x| format!("Could not save the solve: {x}"))?; }
                    (None, None) => return Err("No solved game to save".into()),
                }
                e.bytes += std::fs::metadata(&target).map(|m| m.len()).unwrap_or(0);
            }
            e.summary = Some(summary.clone());
            e.confidence = self.confidence;
            write_entry(&e, &dir)
        })();
        if let Err(x) = result { let _ = std::fs::remove_dir_all(&dir); return Err(x); }
        Ok(e)
    }

    /// Points this screen at a saved solve; the games are read from disk when first looked at.
    pub fn library_open(&mut self, id: &str) -> Result<LibraryEntry, String> {
        let dir = safe_id(id)?;
        let text = std::fs::read_to_string(dir.join("entry.json")).map_err(|_| "That saved solve is missing.".to_string())?;
        let mut e: LibraryEntry = serde_json::from_str(&text).map_err(|x| x.to_string())?;
        // a file holds the finished answer only, never the working numbers needed to solve further
        if let Some(s) = e.summary.as_mut() { s.can_continue = false; }
        let mut summary = e.summary.clone().ok_or("That entry has no solve stored.")?;
        if e.kind == "flop" {
            let lib = plib::LibGame::open(&dir.join("flop.plib").to_string_lossy()).map_err(|x| format!("That library file could not be opened: {x}"))?;
            self.reset();
            summary.swap_mode = false; summary.locked = false;
            self.confidence = 1.0;
            self.summary = Some(summary);
            self.lib = Some(lib);
            return Ok(e);
        }
        if !dir.join("base.bin").exists() { return Err("That saved solve is missing its file.".into()); }
        self.reset();
        summary.swap_mode = false;
        self.base_file = Some(dir.join("base.bin"));
        self.locked_file = if summary.locked { Some(dir.join("locked.bin")) } else { None };
        self.confidence = e.confidence;
        self.summary = Some(summary);
        self.game(false)?; // fail now, not later, if the file cannot be read
        Ok(e)
    }
}


/// Solves one spot and returns, per hand class (AA, AKs ... 22 chart order), the chips each
/// player wins from the pot on average at the start: [out of position, in position], plus the
/// accuracy reached as a percent of the pot. Classes with no hands possible come back as NaN.
/// The third item is how likely each class is on this board, per player (shares adding to 1):
/// hands that share a card with the board are rarer, and they are the ones that hit it, so averages
/// across boards must be weighted by this or strong hands get counted too often.
pub fn class_values(spec: &StudySpec, prog: &StudyProgress) -> Result<([Vec<f64>; 2], f64, [Vec<f64>; 2]), String> {
    let out = solve_inner(spec, prog)?;
    let mut game = out.base.ok_or("no solve came back")?;
    game.back_to_root();
    game.cache_normalized_weights();
    let mut vals = [vec![f64::NAN; 169], vec![f64::NAN; 169]];
    let mut mass = [vec![0f64; 169], vec![0f64; 169]];
    for p in 0..2 {
        let ev = game.expected_values(p);
        let w = game.normalized_weights(p).to_vec();
        let cards = game.private_cards(p).to_vec();
        let (mut num, mut den) = (vec![0f64; 169], vec![0f64; 169]);
        for h in 0..cards.len() { let c = grid_index(cards[h]); num[c] += w[h] as f64 * ev[h] as f64; den[c] += w[h] as f64; }
        let total: f64 = den.iter().sum();
        for c in 0..169 { if den[c] > 0.0 { vals[p][c] = num[c] / den[c]; mass[p][c] = den[c] / total; } }
        if std::env::var("PONTIAC_FIT_DEBUG").is_ok() {
            let tw: f64 = w.iter().map(|&x| x as f64).sum(); let te: f64 = (0..cards.len()).map(|h| w[h] as f64 * ev[h] as f64).sum();
            eprintln!("ROOT player {p}: mean ev {:.3} of pot {} ({} hands, total weight {:.3})", te / tw, spec.pot, cards.len(), tw);
        }
    }
    Ok((vals, out.summary.base_expl_pct, mass))
}


// ---------- the trainer: hands dealt through a finished solve ----------

/// The two hands of a practice deal.
#[derive(Serialize, Clone, Debug, Default)]
pub struct DrillDeal { pub hero_hand: String, pub villain_hand: String }

/// One thing the solve did on its own between two of the player's decisions.
#[derive(Serialize, Clone, Debug, Default)]
pub struct DrillEvent {
    /// "action" or "card"
    pub kind: String,
    pub who: usize,
    pub label: String,
    pub amount: i32,
    pub card: String,
    /// the number of this step in the solve's own line
    pub index: usize,
}

/// What each action is worth for one exact hand at one decision.
#[derive(Serialize, Clone, Debug, Default)]
pub struct DrillPrice {
    pub actions: Vec<String>,
    pub amounts: Vec<i32>,
    /// how often the solve takes each action with this hand
    pub freqs: Vec<f64>,
    /// what each action is worth, in the solve's chips
    pub evs: Vec<f64>,
    pub best: usize,
    /// the share of this hand's starting weight that the solve still has here (0: it always played it another way before)
    pub hand_weight: f64,
    /// the share of the player's whole range that the solve brings to this decision (0: the solve never comes here)
    pub reach: f64,
}

/// Where a practice hand stands after the solve has played up to the player's next decision.
#[derive(Serialize, Clone, Debug, Default)]
pub struct DrillStep {
    pub history: Vec<usize>,
    pub events: Vec<DrillEvent>,
    pub board: Vec<String>,
    pub street: String,
    pub pot: i32,
    /// chips each player has put in since the start of the spot, [out of position, in position]
    pub bets: [i32; 2],
    pub stack: i32,
    /// the player's decision; absent when the hand is over or waits for a turn to be solved
    pub price: Option<DrillPrice>,
    /// set when the hand is over: "fold_hero", "fold_villain", "showdown" or "unsolved"
    pub over: Option<String>,
    /// showdown: "win", "lose" or "split"
    pub result: String,
    /// "unsolved": why the hand stops here
    pub note: String,
    /// a library file: the line (ending in a turn card) that has to be solved before the hand can go on
    pub need_turn: Option<Vec<usize>>,
}

fn drill_rng(seed: u64, salt: u64) -> u64 {
    let mut z = seed.wrapping_add(salt.wrapping_mul(0x9E3779B97F4A7C15)).wrapping_add(0x9E3779B97F4A7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
    z ^ (z >> 31)
}
fn drill_unit(seed: u64, salt: u64) -> f64 { (drill_rng(seed, salt) >> 11) as f64 / (1u64 << 53) as f64 }
fn drill_pick(weights: &[f64], u: f64) -> Option<usize> {
    let total: f64 = weights.iter().sum();
    if !(total > 0.0) { return None; }
    let mut x = u * total;
    let mut last = None;
    for (i, &w) in weights.iter().enumerate() {
        if w <= 0.0 { continue; }
        last = Some(i);
        if x < w { return Some(i); }
        x -= w;
    }
    last
}
fn drill_hand(hand: &str) -> Result<(u8, u8), String> {
    let h = hand.trim();
    if h.len() != 4 { return Err("A hand is two cards, like AsKd.".into()); }
    let c1 = card_from_str(&h[..2]).map_err(|e| e.to_string())?;
    let c2 = card_from_str(&h[2..]).map_err(|e| e.to_string())?;
    Ok(if c1 < c2 { (c1, c2) } else { (c2, c1) })
}
fn drill_name(c: (u8, u8)) -> String {
    let (hi, lo) = if c.0 / 4 >= c.1 / 4 { (c.0, c.1) } else { (c.1, c.0) };
    format!("{}{}", card_to_string(hi).unwrap_or_default(), card_to_string(lo).unwrap_or_default())
}
fn drill_find<G: Solved>(game: &G, player: usize, key: (u8, u8)) -> Option<usize> {
    game.private_cards(player).iter().position(|&p| p == key || p == (key.1, key.0))
}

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
    let (four, three, two, one) = (by(4), by(3), by(2), by(1));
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
    let _ = one;
    pack(0, &rest(&[], 5))
}

/// Deals both players a hand at the decision `start`, as often as the solve has each hand there.
/// `fixed`: the player's hand when it is chosen and not dealt ("" to deal one).
pub fn drill_deal<G: Solved>(game: &mut G, start: &[usize], hero: usize, seed: u64, fixed: &str) -> Result<DrillDeal, String> {
    let hero = hero.min(1); let vil = 1 - hero;
    game.back_to_root();
    game.apply_history(start);
    if game.is_terminal_node() || game.is_chance_node() { return Err("Practice starts at a decision, not at a card or at the end of a hand.".into()); }
    game.cache_normalized_weights();
    let wh: Vec<f64> = game.normalized_weights(hero).iter().map(|&x| x.max(0.0) as f64).collect();
    let i = if fixed.trim().is_empty() {
        drill_pick(&wh, drill_unit(seed, 1)).ok_or("The solve never gets to this decision, so there are no hands to deal here.")?
    } else {
        let key = drill_hand(fixed)?;
        let board = game.current_board();
        if board.contains(&key.0) || board.contains(&key.1) || key.0 == key.1 { return Err("That hand uses a card that is on the board.".into()); }
        drill_find(game, hero, key).ok_or("That hand is not in the range the solve gives this player.")?
    };
    let h = game.private_cards(hero)[i];
    let vc = game.private_cards(vil);
    let wv: Vec<f64> = game.weights(vil).iter().zip(vc.iter()).map(|(&w, &c)| if c.0 == h.0 || c.0 == h.1 || c.1 == h.0 || c.1 == h.1 { 0.0 } else { w.max(0.0) as f64 }).collect();
    let j = drill_pick(&wv, drill_unit(seed, 2)).ok_or("The other player has no hand left to hold here.")?;
    Ok(DrillDeal { hero_hand: drill_name(h), villain_hand: drill_name(vc[j]) })
}

/// What each action is worth for `hand` at the decision `history` leads to (the player to act there).
pub fn drill_price<G: Solved>(game: &mut G, history: &[usize], hand: &str) -> Result<DrillPrice, String> {
    let key = drill_hand(hand)?;
    game.back_to_root();
    let at_root: [f64; 2] = [0, 1].map(|p| game.weights(p).iter().map(|&x| x as f64).sum());
    game.apply_history(history);
    let mut out = drill_price_here(game, key)?;
    let p = game.current_player();
    let here: f64 = game.weights(p).iter().map(|&x| x as f64).sum();
    out.reach = if at_root[p] > 0.0 { here / at_root[p] } else { 0.0 };
    Ok(out)
}
fn drill_price_here<G: Solved>(game: &mut G, key: (u8, u8)) -> Result<DrillPrice, String> {
    if game.is_terminal_node() || game.is_chance_node() { return Err("There is no decision here.".into()); }
    let player = game.current_player();
    let i = drill_find(game, player, key).ok_or("This hand is not in the range the solve gives this player.")?;
    game.cache_normalized_weights();
    let acts = game.available_actions();
    let labels: Vec<(String, i32)> = acts.iter().map(action_label).collect();
    let n = game.private_cards(player).len(); let na = acts.len();
    let s = game.strategy(); let ev = game.expected_values_detail(player);
    let evs: Vec<f64> = (0..na).map(|a| ev[a * n + i] as f64).collect();
    if evs.iter().any(|x| !x.is_finite()) { return Err("The solve has no value for this hand here.".into()); }
    let best = (0..na).max_by(|&a, &b| evs[a].partial_cmp(&evs[b]).unwrap_or(std::cmp::Ordering::Equal)).unwrap_or(0);
    Ok(DrillPrice {
        actions: labels.iter().map(|l| l.0.clone()).collect(), amounts: labels.iter().map(|l| l.1).collect(),
        freqs: (0..na).map(|a| s[a * n + i] as f64).collect(), evs, best,
        hand_weight: game.weights(player)[i] as f64, reach: 1.0,
    })
}

/// Plays the solve on from `history` until it is `hero`'s turn or the hand ends: the other player
/// acts as the solve does with the hand it holds, and cards come off the deck. The same seed and
/// line always give the same cards and actions.
pub fn drill_step<G: Solved>(game: &mut G, history: &[usize], hero: usize, hero_hand: &str, villain_hand: &str, seed: u64, needs_turn: &dyn Fn(&mut G, &[usize]) -> Result<bool, String>) -> Result<DrillStep, String> {
    let hero = hero.min(1); let vil = 1 - hero;
    let hk = drill_hand(hero_hand)?; let vk = drill_hand(villain_hand)?;
    let held = [hk.0, hk.1, vk.0, vk.1];
    game.back_to_root();
    let mut out = DrillStep::default();
    let mut hist: Vec<usize> = Vec::with_capacity(history.len() + 4);
    let mut last_fold: Option<usize> = None;
    // set when the player took an action that the solve takes with (almost) none of its hands
    let mut never = false;
    for &a in history {
        let mine = !game.is_terminal_node() && !game.is_chance_node() && game.current_player() == hero;
        let before: f64 = if mine { game.weights(hero).iter().map(|&x| x as f64).sum() } else { 0.0 };
        if game.is_terminal_node() { return Err("The line goes on after the hand has ended.".into()); }
        if game.is_chance_node() { game.prepare_card(a)?; last_fold = None; }
        else {
            let acts = game.available_actions();
            if a >= acts.len() { return Err("The line names an action the solve does not have.".into()); }
            last_fold = if matches!(acts[a], Action::Fold) { Some(game.current_player()) } else { None };
        }
        hist.push(a); game.play(a);
        if mine {
            let after: f64 = game.weights(hero).iter().map(|&x| x as f64).sum();
            if !(after >= before * 1e-3) { never = true; }
        }
    }
    loop {
        let t = game.total_bet_amount();
        out.bets = t; out.pot = game.starting_pot() + t[0] + t[1]; out.stack = game.effective_stack();
        let board = game.current_board();
        out.board = board.iter().map(|&c| card_to_string(c).unwrap_or_default()).collect();
        out.street = ["flop", "turn", "river"][board.len().clamp(3, 5) - 3].to_string();
        if game.is_terminal_node() {
            if let Some(p) = last_fold { out.over = Some(if p == hero { "fold_hero" } else { "fold_villain" }.into()); break; }
            // all the chips went in before the river: the rest of the board is dealt here
            let mut full = board.clone();
            let mut k = 0u64;
            while full.len() < 5 {
                let free: Vec<u8> = (0..52u8).filter(|c| !full.contains(c) && !held.contains(c)).collect();
                let c = free[(drill_unit(seed, 900 + k + hist.len() as u64) * free.len() as f64) as usize % free.len()];
                k += 1; full.push(c);
                out.events.push(DrillEvent { kind: "card".into(), card: card_to_string(c).unwrap_or_default(), index: c as usize, ..Default::default() });
            }
            out.board = full.iter().map(|&c| card_to_string(c).unwrap_or_default()).collect();
            let v = |h: (u8, u8)| { let mut c = full.clone(); c.push(h.0); c.push(h.1); seven_card_value(&c) };
            let (a, b) = (v(hk), v(vk));
            out.over = Some("showdown".into());
            out.result = if a > b { "win" } else if a < b { "lose" } else { "split" }.into();
            break;
        }
        // nothing sound comes after an action the solve never takes with any hand
        if never {
            out.over = Some("unsolved".into());
            out.note = "The solve takes that action with fewer than 1 hand in 1,000 here, so it has not worked out what should happen after it. The hand stops here.".into();
            break;
        }
        if game.is_chance_node() {
            let possible = game.possible_cards();
            let free: Vec<u8> = (0..52u8).filter(|&c| possible & (1u64 << c) != 0 && !held.contains(&c)).collect();
            if free.is_empty() { return Err("No card is left to deal.".into()); }
            let c = free[(drill_unit(seed, 500 + hist.len() as u64) * free.len() as f64) as usize % free.len()];
            let mut with = hist.clone(); with.push(c as usize);
            if needs_turn(game, &with)? { out.history = hist; out.need_turn = Some(with); return Ok(out); }
            game.prepare_card(c as usize)?;
            out.events.push(DrillEvent { kind: "card".into(), card: card_to_string(c).unwrap_or_default(), index: c as usize, ..Default::default() });
            hist.push(c as usize); game.play(c as usize); last_fold = None;
            continue;
        }
        let player = game.current_player();
        if player == hero {
            // a library file solves a turn from the hands the flop play leaves each player: a hand taken down a
            // line the solve never takes with it is not among them, and cannot be priced there
            if drill_find(game, hero, hk).is_none() {
                out.over = Some("unsolved".into());
                out.note = "This library file solves each turn from the hands the flop play leaves each player, and after that play yours is not one of them. The hand stops here. A whole solve of the spot can carry it on.".into();
                break;
            }
            out.price = Some(drill_price_here(game, hk)?); break;
        }
        let j = drill_find(game, vil, vk).ok_or("The other player's hand is not in its range.")?;
        let acts = game.available_actions();
        let n = game.private_cards(vil).len();
        let s = game.strategy();
        let w: Vec<f64> = (0..acts.len()).map(|a| s[a * n + j].max(0.0) as f64).collect();
        let a = drill_pick(&w, drill_unit(seed, 100 + hist.len() as u64)).unwrap_or(0);
        let (label, amount) = action_label(&acts[a]);
        out.events.push(DrillEvent { kind: "action".into(), who: vil, label, amount, index: a, ..Default::default() });
        last_fold = if matches!(acts[a], Action::Fold) { Some(vil) } else { None };
        hist.push(a); game.play(a);
    }
    out.history = hist;
    Ok(out)
}

impl StudyState {
    pub fn drill_deal(&mut self, locked: bool, start: &[usize], hero: usize, seed: u64, fixed: &str) -> Result<DrillDeal, String> {
        if let Some(lib) = self.lib.as_mut() {
            if lib.needs_turn(start)?.is_some() { return Err(TURN_NOT_SOLVED.into()); }
            lib.show_locked = locked;
            let v = drill_deal(lib, start, hero, seed, fixed);
            lib.show_locked = false;
            return v;
        }
        drill_deal(self.game(locked)?, start, hero, seed, fixed)
    }
    pub fn drill_price(&mut self, locked: bool, history: &[usize], hand: &str) -> Result<DrillPrice, String> {
        if let Some(lib) = self.lib.as_mut() {
            if lib.needs_turn(history)?.is_some() { return Err(TURN_NOT_SOLVED.into()); }
            lib.show_locked = locked;
            let v = drill_price(lib, history, hand);
            lib.show_locked = false;
            return v;
        }
        drill_price(self.game(locked)?, history, hand)
    }
    pub fn drill_step(&mut self, locked: bool, history: &[usize], hero: usize, hero_hand: &str, villain_hand: &str, seed: u64) -> Result<DrillStep, String> {
        if let Some(lib) = self.lib.as_mut() {
            if lib.needs_turn(history)?.is_some() { return Err(TURN_NOT_SOLVED.into()); }
            lib.show_locked = locked;
            let v = drill_step(lib, history, hero, hero_hand, villain_hand, seed, &|g: &mut plib::LibGame, h: &[usize]| Ok(g.needs_turn(h)?.is_some()));
            lib.show_locked = false;
            return v;
        }
        drill_step(self.game(locked)?, history, hero, hero_hand, villain_hand, seed, &|_, _| Ok(false))
    }
}

#[cfg(test)]
mod drill_tests {
    use super::*;
    fn c(s: &str) -> Vec<u8> { (0..s.len() / 2).map(|i| card_from_str(&s[i * 2..i * 2 + 2]).unwrap()).collect() }
    #[test]
    fn seven_cards_rank_in_order() {
        let order = ["AsKsQsJsTs2d3c", "5s4s3s2sAs9d9c", "9s9d9c9hKs2d3c", "9s9d9cKhKs2d3c", "As9s7s3s2sKdKc", "5s4d3c2hAsKdQc", "9s9d9cKhQs2d3c", "9s9dKcKhQs2d3c", "9s9dAcKhQs2d3c", "As9dJcKh7s2d3c"];
        let v: Vec<u32> = order.iter().map(|h| seven_card_value(&c(h))).collect();
        for w in v.windows(2) { assert!(w[0] > w[1], "{v:?}"); }
        // the wheel is the lowest straight; two pair uses the best kicker; three pairs keep the top two
        assert!(seven_card_value(&c("6s5d4c3h2sKdQc")) > seven_card_value(&c("5s4d3c2hAsKdQc")));
        assert!(seven_card_value(&c("9s9dKcKhAs2d3c")) > seven_card_value(&c("9s9dKcKhQs2d3c")));
        assert_eq!(seven_card_value(&c("9s9dKcKh2s2dAc")), seven_card_value(&c("9s9dKcKh3s4dAc")));
        // two trips make a full house
        assert!(seven_card_value(&c("9s9d9cKhKsKd3c")) > seven_card_value(&c("9s9d9cAhAs2d3c")));
    }
}
