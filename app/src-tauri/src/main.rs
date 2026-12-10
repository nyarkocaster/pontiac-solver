#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod study;
mod mw;
mod study_core;
use crate::study::*;
use crate::mw::*;
use crate::study_core::{Slots, StudyProgress};
use std::sync::Arc;

use sysinfo::{System, SystemExt};

#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    tauri::Builder::default()
        .manage(Slots::default())
        .manage(Arc::new(StudyProgress::default()))
        .manage(multiway::study::Slots3::default())
        .manage(Arc::new(multiway::study::Progress3::default()))
        .invoke_handler(tauri::generate_handler![
            memory,
            memory_status,
            release_solve,
            study_progress,
            study_cancel,
            study_memory_estimate,
            study_solve,
            study_pick_sizes,
            study_node,
            study_relock,
            study_shelve,
            study_unshelve,
            study_unshelf,
            study_continue,
            equity_count,
            study_rare_lines,
            slot_park,
            slot_drop,
            slots_status,
            library_entries,
            library_remove,
            library_save_two,
            library_save_three,
            library_open_two,
            library_share,
            library_export_file,
            library_import_file,
            library_packs,
            library_pack_add,
            library_pack_remove,
            library_pack_entry,
            study_turn,
            study_cards,
            study_turn_note,
            study_tree_look,
            library_open_three,
            study_hand,
            study_review,
            study_drill_deal,
            study_drill_step,
            study_drill_price,
            study_range_grid,
            mw_progress,
            mw_cancel,
            mw_estimate,
            mw_solve,
            mw_node,
            mw_rare,
            mw_review,
            mw_drill_deal,
            mw_drill_step,
            mw_drill_price,
            mw_resolve,
            mw_relock,
            mw_shelve,
            mw_unshelve,
            mw_unshelf,
            mw_continue,
            mw_park,
            mw_drop,
            pushfold_solve,
            pushfold3_solve,
            preflop_solve,
            icm_values,
            cpu_threads
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[tauri::command]
fn memory() -> (u64, u64) {
    let mut system = System::new();
    system.refresh_memory();
    (system.available_memory(), system.total_memory())
}

/// (free now, installed, held by the two-player solve, held by the three-player solve, free page
/// file), in bytes. A tab's own held solve is released when it starts its next solve, so it can be
/// counted as free. The page file figure tells the screen whether a solve larger than the free
/// memory can still be started (slowly) without the allocation failing.
#[tauri::command]
fn memory_status(study: tauri::State<Slots>, mw: tauri::State<multiway::study::Slots3>) -> (u64, u64, u64, u64, u64) {
    let mut system = System::new();
    system.refresh_memory();
    let guided = study.held_bytes();
    let three = mw.held_bytes();
    (system.available_memory(), system.total_memory(), guided, three, system.free_swap())
}

/// Drops a tab's stored solve to give its memory back ("guided" or "threeway").
#[tauri::command]
fn release_solve(study: tauri::State<Slots>, mw: tauri::State<multiway::study::Slots3>, which: String) {
    if which == "guided" { study.reset_all(); } else { mw.reset_all(); }
}

#[tauri::command]
fn cpu_threads() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4)
}
