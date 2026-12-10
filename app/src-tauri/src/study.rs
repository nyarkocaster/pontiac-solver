// Tauri command wrappers for the guided Study mode (AGPL-3.0-or-later).
use crate::study_core::*;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

#[tauri::command]
pub fn study_progress(prog: tauri::State<Arc<StudyProgress>>) -> (u8, u32, u32, f64) {
    (
        prog.phase.load(Ordering::Relaxed),
        prog.iter.load(Ordering::Relaxed),
        prog.max_iter.load(Ordering::Relaxed),
        prog.expl_milli_pct.load(Ordering::Relaxed) as f64 / 1000.0,
    )
}

#[tauri::command]
pub fn study_cancel(prog: tauri::State<Arc<StudyProgress>>) {
    prog.cancel.store(true, Ordering::Relaxed);
}

#[tauri::command]
pub fn study_memory_estimate(spec: StudySpec) -> Result<(f64, f64), String> {
    memory_estimate(&spec)
}

#[tauri::command(async)]
pub fn study_solve(
    state: tauri::State<Slots>, slot: Option<u32>,
    prog: tauri::State<Arc<StudyProgress>>,
    spec: StudySpec,
) -> StudySummary {
    let prog: Arc<StudyProgress> = prog.inner().clone();
    // free the previous study before allocating a new one
    let slot_state = state.get(slot);
    slot_state.lock().unwrap().reset();
    let result = solve_inner_in(&spec, &prog, &slot_dir(slot.unwrap_or(0)));
    let mut st = slot_state.lock().unwrap();
    match result {
        Ok(out) => {
            let summary = out.summary.clone();
            st.install(out);
            prog.phase.store(4, Ordering::Relaxed);
            summary
        }
        Err(e) => {
            prog.phase.store(5, Ordering::Relaxed);
            StudySummary { error: Some(e), ..Default::default() }
        }
    }
}

/// Takes the normal solve on screen further, to a tighter accuracy or for more iterations.
#[tauri::command(async)]
pub fn study_continue(state: tauri::State<Slots>, slot: Option<u32>, prog: tauri::State<Arc<StudyProgress>>, spec: StudySpec, accuracy_pct: f32, more_iters: u32) -> Result<StudySummary, String> {
    let prog: Arc<StudyProgress> = prog.inner().clone();
    continue_any(&state.get(slot), &spec, accuracy_pct, more_iters, &prog)
}

/// A first, rough solve with a wide menu of bet sizes; returns the sizes each player used most.
#[tauri::command(async)]
pub fn study_pick_sizes(prog: tauri::State<Arc<StudyProgress>>, state: tauri::State<Slots>, slot: Option<u32>, spec: StudySpec, offered: Vec<f64>, keep: usize, max_memory_mb: f64) -> Result<SizePick, String> {
    let prog: Arc<StudyProgress> = prog.inner().clone();
    state.get(slot).lock().unwrap().reset(); // free the previous study first
    pick_sizes(&spec, &offered, keep, max_memory_mb, &prog)
}

#[tauri::command]
pub fn study_node(
    state: tauri::State<Slots>, slot: Option<u32>,
    which: String,
    history: Vec<usize>,
) -> Result<NodeView, String> {
    state.get(slot).lock().unwrap().view(which == "locked", &history)
}

/// Sets a played hand against the solve on screen: each of the player's decisions, priced for the exact hand held.
#[tauri::command(async)]
pub fn study_review(state: tauri::State<Slots>, slot: Option<u32>, which: String, hero: usize, hand: String, steps: Vec<ReviewStep>) -> Result<Review, String> {
    state.get(slot).lock().unwrap().review(which == "locked", hero, &hand, &steps)
}

#[tauri::command]
pub fn study_hand(
    state: tauri::State<Slots>, slot: Option<u32>,
    which: String,
    history: Vec<usize>,
    player: usize,
    hand: String,
) -> Result<HandView, String> {
    state.get(slot).lock().unwrap().hand(which == "locked", &history, player, &hand)
}

/// The trainer: deals both players a hand at a decision of the solve on screen.
#[tauri::command]
pub fn study_drill_deal(state: tauri::State<Slots>, slot: Option<u32>, which: String, start: Vec<usize>, hero: usize, seed: f64, hand: Option<String>) -> Result<DrillDeal, String> {
    state.get(slot).lock().unwrap().drill_deal(which == "locked", &start, hero, seed as u64, hand.as_deref().unwrap_or(""))
}
/// The trainer: plays the solve on until it is the player's turn or the hand ends.
#[tauri::command]
pub fn study_drill_step(state: tauri::State<Slots>, slot: Option<u32>, which: String, history: Vec<usize>, hero: usize, hero_hand: String, villain_hand: String, seed: f64) -> Result<DrillStep, String> {
    state.get(slot).lock().unwrap().drill_step(which == "locked", &history, hero, &hero_hand, &villain_hand, seed as u64)
}
/// The trainer: what each action is worth for one hand at one decision.
#[tauri::command]
pub fn study_drill_price(state: tauri::State<Slots>, slot: Option<u32>, which: String, history: Vec<usize>, hand: String) -> Result<DrillPrice, String> {
    state.get(slot).lock().unwrap().drill_price(which == "locked", &history, &hand)
}

#[tauri::command]
pub fn study_range_grid(range: String) -> Result<Vec<f32>, String> {
    range_grid(&range)
}

/// The bets and raises the solve on screen takes less than `threshold` of the time.
#[tauri::command(async)]
pub fn study_rare_lines(state: tauri::State<Slots>, slot: Option<u32>, threshold: f64) -> Result<Vec<RareLine>, String> { state.get(slot).lock().unwrap().rare(threshold) }

/// Range against range on a board: each side's chance to win, hand by hand. No solving.
#[tauri::command(async)]
pub fn equity_count(range_a: String, range_b: String, board: String) -> Result<[EquitySide; 2], String> { equity_calc(&range_a, &range_b, &board) }

/// Solve again with hand-made locks, keeping the normal solve already done.
#[tauri::command(async)]
pub fn study_relock(state: tauri::State<Slots>, slot: Option<u32>, prog: tauri::State<Arc<StudyProgress>>, spec: StudySpec, locks: Vec<ManualLock>) -> Result<StudySummary, String> {
    let prog: Arc<StudyProgress> = prog.inner().clone();
    relock_any(&state.get(slot), &spec, &locks, &prog)
}

/// Puts the locked solve on screen aside under a lock set's number, so another set can be solved or shown.
#[tauri::command(async)]
pub fn study_shelve(state: tauri::State<Slots>, slot: Option<u32>, id: u32) -> Result<StudySummary, String> { state.get(slot).lock().unwrap().shelve(id) }
/// Shows a lock set's solve that was put aside; `keep` puts the one on screen aside first.
#[tauri::command(async)]
pub fn study_unshelve(state: tauri::State<Slots>, slot: Option<u32>, id: u32, keep: Option<u32>) -> Result<StudySummary, String> { state.get(slot).lock().unwrap().unshelve(id, keep) }
/// Drops a lock set's solve that was put aside.
#[tauri::command(async)]
pub fn study_unshelf(state: tauri::State<Slots>, slot: Option<u32>, id: u32) -> StudySummary { state.get(slot).lock().unwrap().unshelf(id) }

#[tauri::command]
pub fn library_entries() -> Vec<LibraryEntry> { library_list() }

#[tauri::command]
pub fn library_packs() -> Vec<Pack> { crate::study_core::library_packs() }
#[tauri::command]
pub fn library_pack_add(path: String) -> Result<Vec<Pack>, String> { crate::study_core::library_pack_add(&path) }
#[tauri::command]
pub fn library_pack_remove(id: String) -> Result<Vec<Pack>, String> { crate::study_core::library_pack_remove(&id) }
#[tauri::command]
pub fn library_pack_entry(id: String, file: String) -> Result<LibraryEntry, String> { crate::study_core::library_pack_entry(&id, &file) }

#[tauri::command]
pub fn library_remove(id: String) -> Result<(), String> { library_delete(&id) }

#[tauri::command(async)]
pub fn library_save_two(state: tauri::State<Slots>, slot: Option<u32>, name: String, meta: serde_json::Value) -> Result<LibraryEntry, String> {
    state.get(slot).lock().unwrap().library_save(&name, meta)
}

#[tauri::command(async)]
pub fn library_save_three(state: tauri::State<multiway::study::Slots3>, slot: Option<u32>, name: String, meta: serde_json::Value) -> Result<LibraryEntry, String> {
    let st = state.awake(slot)?;
    let g = st.read().unwrap();
    crate::study_core::library_save_three(Some(&g), &name, meta)
}

/// Puts a stored three-player solve on the three-player screen. Returns its summary.
#[tauri::command(async)]
pub fn library_open_three(state: tauri::State<multiway::study::Slots3>, slot: Option<u32>, id: String) -> Result<multiway::study::Summary3, String> {
    let slot_state = state.get(slot);
    slot_state.write().unwrap().clear(); // free what the slot held before reading the next
    let st = crate::study_core::library_open_three(&id)?;
    let summary = st.summary.clone().unwrap_or_default();
    *slot_state.write().unwrap() = st;
    Ok(summary)
}

#[tauri::command(async)]
pub fn library_open_two(state: tauri::State<Slots>, slot: Option<u32>, id: String) -> Result<LibraryEntry, String> {
    state.get(slot).lock().unwrap().library_open(&id)
}

/// Keeps the flop of the solve on screen as a small library file that can be shared.
#[tauri::command(async)]
pub fn library_share(state: tauri::State<Slots>, slot: Option<u32>, name: String, meta: serde_json::Value) -> Result<LibraryEntry, String> {
    state.get(slot).lock().unwrap().library_share(&name, meta)
}

/// The bytes of a small library file, to save somewhere or send to someone.
#[tauri::command(async)]
pub fn library_export_file(id: String) -> Result<Vec<u8>, String> { library_export(&id) }

/// Adds a library file to the library.
#[tauri::command(async)]
pub fn library_import_file(bytes: Vec<u8>, file_name: String) -> Result<LibraryEntry, String> { library_import(&bytes, &file_name) }

/// Solves the turn a history needs, when a library file is on screen. Answers None when nothing had to be solved.
#[tauri::command(async)]
pub fn study_turn(state: tauri::State<Slots>, slot: Option<u32>, prog: tauri::State<Arc<StudyProgress>>, history: Vec<usize>, accuracy_pct: f32, max_seconds: f64, threads: usize) -> Result<Option<TurnSolve>, String> {
    let prog: Arc<StudyProgress> = prog.inner().clone();
    let lib = state.get(slot).lock().unwrap().lib.take().ok_or("No library file is open")?;
    let (lib, out) = solve_turn(lib, &history, accuracy_pct, max_seconds, threads, &prog);
    prog.phase.store(if out.is_ok() { 4 } else { 5 }, Ordering::Relaxed);
    let slot_state = state.get(slot);
    let mut st = slot_state.lock().unwrap();
    st.lib = Some(lib);
    st.cache.clear();
    out
}

#[tauri::command]
pub fn study_cards(state: tauri::State<Slots>, slot: Option<u32>, history: Vec<usize>) -> Result<Vec<CardNote>, String> { state.get(slot).lock().unwrap().card_notes(&history) }

#[tauri::command]
pub fn study_turn_note(state: tauri::State<Slots>, slot: Option<u32>, history: Vec<usize>) -> Result<Option<TurnSolve>, String> { state.get(slot).lock().unwrap().turn_note(&history) }

/// One point of a spot's bet tree, for the line-by-line editor in Study a spot.
#[tauri::command]
pub fn study_tree_look(spec: StudySpec, line: Vec<String>) -> Result<TreeLook, String> { tree_look(&spec, &line) }

/// Puts a result tab's solve aside on disk to free its memory. It comes back when the tab is read.
#[tauri::command(async)]
pub fn slot_park(state: tauri::State<Slots>, slot: u32) -> Result<(), String> { state.get(Some(slot)).lock().unwrap().park() }

/// Closes a result tab: frees its solve and deletes its files.
#[tauri::command]
pub fn slot_drop(state: tauri::State<Slots>, slot: u32) { state.drop_slot(slot) }

/// (slot, bytes in memory, parked on disk) for every tab that holds a solve.
#[tauri::command]
pub fn slots_status(state: tauri::State<Slots>) -> Vec<(u32, u64, bool)> { state.status() }
