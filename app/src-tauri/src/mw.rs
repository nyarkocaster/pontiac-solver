// Tauri command wrappers for the three-way river solver (AGPL-3.0-or-later).
use multiway::study::*;
use std::sync::atomic::Ordering;
use std::sync::{Arc, RwLock};

#[tauri::command]
pub fn mw_progress(prog: tauri::State<Arc<Progress3>>) -> (u8, u32, u32, f64) {
    (
        prog.phase.load(Ordering::Relaxed),
        prog.iter.load(Ordering::Relaxed),
        prog.max_iter.load(Ordering::Relaxed),
        prog.gain_milli_pct.load(Ordering::Relaxed) as f64 / 1000.0,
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
pub fn mw_solve(state: tauri::State<RwLock<State3>>, prog: tauri::State<Arc<Progress3>>, spec: Spec3) -> Summary3 {
    let prog: Arc<Progress3> = prog.inner().clone();
    *state.write().unwrap() = State3::default();
    match solve3(&spec, &prog) {
        Ok(out) => {
            let summary = out.summary.clone().unwrap_or_default();
            *state.write().unwrap() = out;
            prog.phase.store(4, Ordering::Relaxed);
            summary
        }
        Err(e) => {
            prog.phase.store(5, Ordering::Relaxed);
            Summary3 { error: Some(e), ..Default::default() }
        }
    }
}

#[tauri::command(async)]
pub fn mw_node(state: tauri::State<RwLock<State3>>, which: String, history: Vec<usize>, ev: bool) -> Result<NodeView3, String> {
    state.read().unwrap().view(which == "locked", &history, ev)
}

/// After a flop solve: solves one turn card exactly (every river card) from the ranges that reach it.
#[tauri::command(async)]
pub fn mw_resolve(state: tauri::State<RwLock<State3>>, prog: tauri::State<Arc<Progress3>>, which: String, history: Vec<usize>, card: u8) -> Summary3 {
    let prog: Arc<Progress3> = prog.inner().clone();
    // free the previous exact solve before starting the next one
    state.write().unwrap().sub = None;
    let out = { let st = state.read().unwrap(); resolve_turn(&st, which == "locked", &history, card, &prog) };
    match out {
        Ok(sub) => {
            let summary = sub.summary.clone();
            state.write().unwrap().sub = Some(sub);
            prog.phase.store(4, Ordering::Relaxed);
            summary
        }
        Err(e) => {
            prog.phase.store(5, Ordering::Relaxed);
            Summary3 { error: Some(e), ..Default::default() }
        }
    }
}

/// Solves the three-player spot again with hand-made locks, reusing the normal solve on screen.
#[tauri::command(async)]
pub fn mw_relock(state: tauri::State<RwLock<State3>>, prog: tauri::State<Arc<Progress3>>, locks: Vec<ManualLock3>, habit: Option<bool>) -> Summary3 {
    let prog: Arc<Progress3> = prog.inner().clone();
    {
        // free the previous locked solve (and any exact turn solve built on it) before making the next
        let mut st = state.write().unwrap();
        st.locked = None;
        if st.sub.as_ref().map_or(false, |s| s.for_locked) { st.sub = None; }
        if let Some(s) = st.summary.as_mut() { s.locked = false; }
    }
    let out = { let st = state.read().unwrap(); relock3_with(&st, &locks, &prog, habit.unwrap_or(true)) };
    match out {
        Ok((game, summary)) => {
            let mut st = state.write().unwrap();
            st.locked = Some(game); st.summary = Some(summary.clone());
            prog.phase.store(4, Ordering::Relaxed);
            summary
        }
        Err(e) => {
            prog.phase.store(5, Ordering::Relaxed);
            let mut s = state.read().unwrap().summary.clone().unwrap_or_default();
            s.error = Some(e);
            s
        }
    }
}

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
