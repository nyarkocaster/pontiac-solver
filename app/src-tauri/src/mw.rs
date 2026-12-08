// Tauri command wrappers for the three-way river solver (AGPL-3.0-or-later).
use multiway::study::*;
use std::sync::atomic::Ordering;
use std::sync::Arc;

#[tauri::command]
pub fn mw_progress(prog: tauri::State<Arc<Progress3>>) -> (u8, u32, u32, f64, u32) {
    (
        prog.phase.load(Ordering::Relaxed),
        prog.iter.load(Ordering::Relaxed),
        prog.max_iter.load(Ordering::Relaxed),
        prog.gain_milli_pct.load(Ordering::Relaxed) as f64 / 1000.0,
        prog.gain_iter.load(Ordering::Relaxed),
    )
}

#[tauri::command]
pub fn mw_cancel(prog: tauri::State<Arc<Progress3>>) {
    prog.cancel.store(true, Ordering::Relaxed);
}

#[tauri::command]
pub fn mw_estimate(spec: Spec3) -> Result<Estimate3, String> {
    estimate(&spec)
}

#[tauri::command(async)]
pub fn mw_solve(state: tauri::State<Slots3>, prog: tauri::State<Arc<Progress3>>, slot: Option<u32>, spec: Spec3) -> Summary3 {
    state.solve(slot, &spec, prog.inner())
}

#[tauri::command(async)]
pub fn mw_node(state: tauri::State<Slots3>, slot: Option<u32>, which: String, history: Vec<usize>, ev: bool, hand_player: Option<usize>, hand: Option<String>) -> Result<NodeView3, String> {
    state.node_with_hand(slot, which == "locked", &history, ev, hand_player.unwrap_or(0), hand.as_deref().unwrap_or(""))
}

/// A played hand priced decision by decision against the solve in a slot.
#[tauri::command(async)]
pub fn mw_review(state: tauri::State<Slots3>, slot: Option<u32>, which: String, hero: usize, hand: String, steps: Vec<Review3Step>) -> Result<Review3, String> {
    state.review(slot, which == "locked", hero, &hand, &steps)
}

/// The trainer on a three-player solve: deal, play on to the player's next decision, price one decision.
#[tauri::command(async)]
pub fn mw_drill_deal(state: tauri::State<Slots3>, slot: Option<u32>, which: String, start: Vec<usize>, hero: usize, seed: f64, hand: Option<String>) -> Result<multiway::drill::Deal3, String> {
    state.drill_deal(slot, which == "locked", &start, hero, seed as u64, hand.as_deref().unwrap_or(""))
}
#[tauri::command(async)]
pub fn mw_drill_step(state: tauri::State<Slots3>, slot: Option<u32>, which: String, history: Vec<usize>, hero: usize, hands: [String; 3], seed: f64) -> Result<multiway::drill::Step3, String> {
    state.drill_step(slot, which == "locked", &history, hero, &hands, seed as u64)
}
#[tauri::command(async)]
pub fn mw_drill_price(state: tauri::State<Slots3>, slot: Option<u32>, which: String, history: Vec<usize>, hand: String) -> Result<multiway::drill::Price3, String> {
    state.drill_price(slot, which == "locked", &history, &hand)
}

/// The bets and raises the normal solve uses less than `threshold` of the time, over every card.
#[tauri::command(async)]
pub fn mw_rare(state: tauri::State<Slots3>, slot: Option<u32>, threshold: f64) -> Result<Vec<RareLine3>, String> {
    state.rare(slot, threshold)
}

/// After a flop solve: solves one turn card exactly (every river card) from the ranges that reach it.
#[tauri::command(async)]
pub fn mw_resolve(state: tauri::State<Slots3>, prog: tauri::State<Arc<Progress3>>, slot: Option<u32>, which: String, history: Vec<usize>, card: u8) -> Summary3 {
    state.resolve(slot, which == "locked", &history, card, prog.inner())
}

/// Solves the three-player spot again with hand-made locks, reusing the normal solve on screen.
/// `round_player` and `round_share`: also simplify that player's own play (drop actions a hand takes less often than the share).
#[tauri::command(async)]
pub fn mw_relock(state: tauri::State<Slots3>, prog: tauri::State<Arc<Progress3>>, slot: Option<u32>, locks: Vec<ManualLock3>, habit: Option<bool>, round_player: Option<usize>, round_share: Option<f32>) -> Summary3 {
    state.relock(slot, &locks, habit.unwrap_or(true), round_player.zip(round_share), prog.inner())
}

fn free_memory() -> u64 { use sysinfo::{System, SystemExt}; let mut s = System::new(); s.refresh_memory(); s.available_memory() }
/// Keeps the locked solve on screen aside under a lock set's number (dropped instead when memory is short).
#[tauri::command(async)]
pub fn mw_shelve(state: tauri::State<Slots3>, slot: Option<u32>, id: u32) -> Result<Summary3, String> { state.shelve(slot, id, free_memory()) }
/// Shows a lock set's solve that was kept aside; `keep` keeps the one on screen aside first.
#[tauri::command(async)]
pub fn mw_unshelve(state: tauri::State<Slots3>, slot: Option<u32>, id: u32, keep: Option<u32>) -> Result<Summary3, String> { state.unshelve(slot, id, keep, free_memory()) }
/// Drops a lock set's solve that was kept aside.
#[tauri::command(async)]
pub fn mw_unshelf(state: tauri::State<Slots3>, slot: Option<u32>, id: u32) -> Summary3 { state.unshelf(slot, id) }

/// Takes the three-player solve on screen further, to a tighter accuracy or for more steps.
#[tauri::command(async)]
pub fn mw_continue(state: tauri::State<Slots3>, prog: tauri::State<Arc<Progress3>>, slot: Option<u32>, accuracy_pct: f64, more_iters: u32) -> Summary3 {
    state.further(slot, accuracy_pct, more_iters, prog.inner())
}

/// Puts a three-player result tab's solve aside on disk; it comes back when the tab is read.
#[tauri::command(async)]
pub fn mw_park(state: tauri::State<Slots3>, slot: u32) -> Result<(), String> {
    state.park(slot, &crate::study_core::slot_dir(slot).join("three.bin"))
}

/// Closes a three-player result tab: frees its solve and its file.
#[tauri::command]
pub fn mw_drop(state: tauri::State<Slots3>, slot: u32) { state.drop_slot(slot) }

/// Heads-up push/fold equilibrium for one stack depth.
#[tauri::command(async)]
pub fn pushfold_solve(stack: f64, sb: f64, ante: f64) -> Result<pushfold::PushFold, String> {
    pushfold::solve(stack, sb, ante)
}

/// Three-handed push/fold, for chips or prize money.
#[tauri::command(async)]
pub fn pushfold3_solve(spot: pushfold::three::Spot3) -> Result<pushfold::three::PushFold3, String> {
    pushfold::three::solve(&spot)
}

/// Prize-money value of tournament stacks.
#[tauri::command(async)]
pub fn icm_values(stacks: Vec<f64>, payouts: Vec<f64>) -> Result<Vec<f64>, String> {
    if stacks.is_empty() || stacks.len() > 10 || payouts.len() > 10 || stacks.iter().any(|&x| x < 0.0) { return Err("give 1 to 10 stacks and at most 10 prizes".into()); }
    Ok(pushfold::icm::icm(&stacks, &payouts))
}

/// Heads-up preflop with limps and raises (flops are modelled, not solved).
#[tauri::command(async)]
pub fn preflop_solve(spec: pushfold::preflop::PreSpec) -> Result<pushfold::preflop::Preflop, String> {
    pushfold::preflop::solve(&spec)
}
