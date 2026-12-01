#[path = "../../app/src-tauri/src/study_core.rs"]
mod study_core;
use study_core::*;
use std::sync::{Arc, Mutex};
use std::sync::atomic::Ordering;
use serde_json::{json, Value};
use multiway::study as mw;

fn main() {
    let server = Arc::new(tiny_http::Server::http("127.0.0.1:8765").unwrap());
    let state = Arc::new(Slots::default());
    let prog = Arc::new(StudyProgress::default());
    let mstate = Arc::new(std::sync::RwLock::new(mw::State3::default()));
    let mprog = Arc::new(mw::Progress3::default());
    println!("dev server on 8765");
    for req in server.incoming_requests() {
        let state = state.clone(); let prog = prog.clone(); let (ms, mp) = (mstate.clone(), mprog.clone());
        std::thread::spawn(move || handle(req, state, prog, ms, mp));
    }
}

fn handle(mut req: tiny_http::Request, slots: Arc<Slots>, prog: Arc<StudyProgress>, mstate: Arc<std::sync::RwLock<mw::State3>>, mprog: Arc<mw::Progress3>) {
    let cors = tiny_http::Header::from_bytes(&b"Access-Control-Allow-Origin"[..], &b"*"[..]).unwrap();
    if req.method() == &tiny_http::Method::Options {
        let h2 = tiny_http::Header::from_bytes(&b"Access-Control-Allow-Headers"[..], &b"*"[..]).unwrap();
        let _ = req.respond(tiny_http::Response::empty(200).with_header(cors).with_header(h2));
        return;
    }
    let cmd = req.url().trim_start_matches('/').to_string();
    let mut body = String::new();
    let _ = req.as_reader().read_to_string(&mut body);
    let args: Value = serde_json::from_str(&body).unwrap_or(json!({}));
    let slot = args["slot"].as_u64().map(|x| x as u32);
    let state = slots.get(slot);
    let result: Result<Value, String> = (|| match cmd.as_str() {
        "mw_progress" => Ok(json!([mprog.phase.load(Ordering::Relaxed), mprog.iter.load(Ordering::Relaxed), mprog.max_iter.load(Ordering::Relaxed), mprog.gain_milli_pct.load(Ordering::Relaxed) as f64 / 1000.0])),
        "mw_cancel" => { mprog.cancel.store(true, Ordering::Relaxed); Ok(Value::Null) }
        "mw_estimate" => {
            let spec: mw::Spec3 = serde_json::from_value(args["spec"].clone()).map_err(|e| e.to_string())?;
            Ok(serde_json::to_value(mw::estimate(&spec)?).unwrap())
        }
        "mw_solve" => {
            let spec: mw::Spec3 = serde_json::from_value(args["spec"].clone()).map_err(|e| e.to_string())?;
            *mstate.write().unwrap() = mw::State3::default();
            match mw::solve3(&spec, &mprog) {
                Ok(out) => { let s = out.summary.clone().unwrap_or_default(); *mstate.write().unwrap() = out; mprog.phase.store(4, Ordering::Relaxed); Ok(serde_json::to_value(s).unwrap()) }
                Err(e) => { mprog.phase.store(5, Ordering::Relaxed); Ok(serde_json::to_value(mw::Summary3 { error: Some(e), ..Default::default() }).unwrap()) }
            }
        }
        "mw_node" => {
            let which = args["which"].as_str().unwrap_or("base").to_string();
            let hist: Vec<usize> = serde_json::from_value(args["history"].clone()).unwrap_or_default();
            let ev = args["ev"].as_bool().unwrap_or(true);
            Ok(serde_json::to_value(mstate.read().unwrap().view(which == "locked", &hist, ev)?).unwrap())
        }
        "mw_resolve" => {
            let which = args["which"].as_str().unwrap_or("base").to_string();
            let hist: Vec<usize> = serde_json::from_value(args["history"].clone()).unwrap_or_default();
            let card = args["card"].as_u64().unwrap_or(99) as u8;
            mstate.write().unwrap().sub = None;
            let out = { let st = mstate.read().unwrap(); mw::resolve_turn(&st, which == "locked", &hist, card, &mprog) };
            match out {
                Ok(sub) => { let s = sub.summary.clone(); mstate.write().unwrap().sub = Some(sub); mprog.phase.store(4, Ordering::Relaxed); Ok(serde_json::to_value(s).unwrap()) }
                Err(e) => { mprog.phase.store(5, Ordering::Relaxed); Ok(serde_json::to_value(mw::Summary3 { error: Some(e), ..Default::default() }).unwrap()) }
            }
        }
        "mw_relock" => {
            let locks: Vec<mw::ManualLock3> = serde_json::from_value(args["locks"].clone()).map_err(|e| e.to_string())?;
            { let mut st = mstate.write().unwrap(); st.locked = None; if st.sub.as_ref().map_or(false, |s| s.for_locked) { st.sub = None; } if let Some(s) = st.summary.as_mut() { s.locked = false; } }
            let out = { let st = mstate.read().unwrap(); mw::relock3_with(&st, &locks, &mprog, args["habit"].as_bool().unwrap_or(true)) };
            match out {
                Ok((g, s)) => { let mut st = mstate.write().unwrap(); st.locked = Some(g); st.summary = Some(s.clone()); mprog.phase.store(4, Ordering::Relaxed); Ok(serde_json::to_value(s).unwrap()) }
                Err(e) => { mprog.phase.store(5, Ordering::Relaxed); let mut s = mstate.read().unwrap().summary.clone().unwrap_or_default(); s.error = Some(e); Ok(serde_json::to_value(s).unwrap()) }
            }
        }
        "pushfold_solve" => Ok(serde_json::to_value(pushfold::solve(args["stack"].as_f64().unwrap_or(0.0), args["sb"].as_f64().unwrap_or(0.5), args["ante"].as_f64().unwrap_or(0.0))?).unwrap()),
        "preflop_solve" => { let spec: pushfold::preflop::PreSpec = serde_json::from_value(args["spec"].clone()).map_err(|e| e.to_string())?; Ok(serde_json::to_value(pushfold::preflop::solve(&spec)?).unwrap()) }
        "pushfold3_solve" => { let spot: pushfold::three::Spot3 = serde_json::from_value(args["spot"].clone()).map_err(|e| e.to_string())?; Ok(serde_json::to_value(pushfold::three::solve(&spot)?).unwrap()) }
        "icm_values" => { let st: Vec<f64> = serde_json::from_value(args["stacks"].clone()).unwrap_or_default(); let pay: Vec<f64> = serde_json::from_value(args["payouts"].clone()).unwrap_or_default(); Ok(json!(pushfold::icm::icm(&st, &pay))) }
        "cpu_threads" => Ok(json!(2)),
        "memory" => Ok(json!([6u64<<30, 8u64<<30])),
        "memory_status" => { let free = std::env::var("PONTIAC_FAKE_FREE_MB").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(2048) << 20; Ok(json!([free, 8u64<<30, slots.held_bytes(), mstate.try_read().map(|s| s.held_bytes()).unwrap_or(0), 4u64<<30])) }
        "release_solve" => { if args["which"].as_str() == Some("guided") { slots.reset_all(); } else { *mstate.write().unwrap() = mw::State3::default(); } Ok(Value::Null) }
        "study_progress" => Ok(json!([prog.phase.load(Ordering::Relaxed), prog.iter.load(Ordering::Relaxed), prog.max_iter.load(Ordering::Relaxed), prog.expl_milli_pct.load(Ordering::Relaxed) as f64 / 1000.0])),
        "study_cancel" => { prog.cancel.store(true, Ordering::Relaxed); Ok(Value::Null) }
        "study_memory_estimate" => {
            let spec: StudySpec = serde_json::from_value(args["spec"].clone()).map_err(|e| e.to_string())?;
            Ok(json!(memory_estimate(&spec)?))
        }
        "study_memory_detail" => {
            let spec: StudySpec = serde_json::from_value(args["spec"].clone()).map_err(|e| e.to_string())?;
            let g = build_game(&spec)?; let (u, c) = g.memory_usage();
            Ok(json!([u as f64/1048576.0, c as f64/1048576.0]))
        }
        "study_solve" => {
            let spec: StudySpec = serde_json::from_value(args["spec"].clone()).map_err(|e| e.to_string())?;
            state.lock().unwrap().reset();
            match solve_inner_in(&spec, &prog, &slot_dir(slot.unwrap_or(0))) {
                Ok(out) => { let s = out.summary.clone(); state.lock().unwrap().install(out); prog.phase.store(4, Ordering::Relaxed); Ok(serde_json::to_value(s).unwrap()) }
                Err(e) => { prog.phase.store(5, Ordering::Relaxed); Ok(json!({"error": e, "base_ev":[0,0],"base_expl_pct":0,"base_secs":0,"locked":false,"locked_ev":[0,0],"locked_expl_pct":0,"locked_secs":0,"locked_nodes":0,"memory_mb":0})) }
            }
        }
        "study_pick_sizes" => {
            let spec: StudySpec = serde_json::from_value(args["spec"].clone()).map_err(|e| e.to_string())?;
            let offered: Vec<f64> = serde_json::from_value(args["offered"].clone()).map_err(|e| e.to_string())?;
            state.lock().unwrap().reset();
            Ok(serde_json::to_value(pick_sizes(&spec, &offered, args["keep"].as_u64().unwrap_or(2) as usize, args["maxMemoryMb"].as_f64().unwrap_or(0.0), &prog)?).unwrap())
        }
        "study_continue" => {
            let spec: StudySpec = serde_json::from_value(args["spec"].clone()).map_err(|e| e.to_string())?;
            let s = continue_any(&state, &spec, args["accuracyPct"].as_f64().unwrap_or(0.1) as f32, args["moreIters"].as_u64().unwrap_or(500) as u32, &prog)?;
            Ok(serde_json::to_value(s).unwrap())
        }
        "equity_count" => Ok(serde_json::to_value(equity_calc(args["rangeA"].as_str().unwrap_or(""), args["rangeB"].as_str().unwrap_or(""), args["board"].as_str().unwrap_or(""))?).unwrap()),
        "study_rare_lines" => Ok(serde_json::to_value(state.lock().unwrap().rare(args["threshold"].as_f64().unwrap_or(0.03))?).unwrap()),
        "slot_park" => { state.lock().unwrap().park()?; Ok(Value::Null) }
        "slot_drop" => { slots.drop_slot(slot.unwrap_or(0)); Ok(Value::Null) }
        "slots_status" => Ok(json!(slots.status())),
        "study_relock" => {
            let spec: StudySpec = serde_json::from_value(args["spec"].clone()).map_err(|e| e.to_string())?;
            let locks: Vec<ManualLock> = serde_json::from_value(args["locks"].clone()).map_err(|e| e.to_string())?;
            Ok(serde_json::to_value(relock_any(&state, &spec, &locks, &prog)?).unwrap())
        }
        "library_entries" => Ok(serde_json::to_value(library_list()).unwrap()),
        "library_remove" => { library_delete(args["id"].as_str().unwrap_or(""))?; Ok(Value::Null) }
        "library_save_two" => Ok(serde_json::to_value(state.lock().unwrap().library_save(args["name"].as_str().unwrap_or(""), args["meta"].clone())?).unwrap()),
        "library_save_three" => Ok(serde_json::to_value(library_save_three(Some(&mstate.read().unwrap()), args["name"].as_str().unwrap_or(""), args["meta"].clone())?).unwrap()),
        "library_open_three" => {
            *mstate.write().unwrap() = mw::State3::default();
            let st = library_open_three(args["id"].as_str().unwrap_or(""))?;
            let s = st.summary.clone().unwrap_or_default();
            *mstate.write().unwrap() = st;
            Ok(serde_json::to_value(s).unwrap())
        }
        "library_share" => Ok(serde_json::to_value(state.lock().unwrap().library_share(args["name"].as_str().unwrap_or(""), args["meta"].clone())?).unwrap()),
        "library_export_file" => Ok(json!(library_export(args["id"].as_str().unwrap_or(""))?)),
        "library_import_file" => {
            let bytes: Vec<u8> = serde_json::from_value(args["bytes"].clone()).map_err(|e| e.to_string())?;
            Ok(serde_json::to_value(library_import(&bytes, args["fileName"].as_str().unwrap_or(""))?).unwrap())
        }
        "study_turn" => {
            let hist: Vec<usize> = serde_json::from_value(args["history"].clone()).unwrap_or_default();
            let lib = state.lock().unwrap().lib.take().ok_or("No library file is open")?;
            let (lib, out) = solve_turn(lib, &hist, args["accuracyPct"].as_f64().unwrap_or(0.1) as f32, args["maxSeconds"].as_f64().unwrap_or(60.0), args["threads"].as_u64().unwrap_or(2) as usize, &prog);
            prog.phase.store(if out.is_ok() { 4 } else { 5 }, Ordering::Relaxed);
            let mut st = state.lock().unwrap(); st.lib = Some(lib); st.cache.clear();
            Ok(serde_json::to_value(out?).unwrap())
        }
        "study_tree_look" => {
            let spec: StudySpec = serde_json::from_value(args["spec"].clone()).map_err(|e| e.to_string())?;
            let line: Vec<String> = serde_json::from_value(args["line"].clone()).unwrap_or_default();
            Ok(serde_json::to_value(tree_look(&spec, &line)?).unwrap())
        }
        "study_cards" => { let hist: Vec<usize> = serde_json::from_value(args["history"].clone()).unwrap_or_default(); Ok(serde_json::to_value(state.lock().unwrap().card_notes(&hist)?).unwrap()) }
        "study_turn_note" => { let hist: Vec<usize> = serde_json::from_value(args["history"].clone()).unwrap_or_default(); Ok(serde_json::to_value(state.lock().unwrap().turn_note(&hist)?).unwrap()) }
        "library_open_two" => Ok(serde_json::to_value(state.lock().unwrap().library_open(args["id"].as_str().unwrap_or(""))?).unwrap()),
        "study_review" => {
            let which = args["which"].as_str().unwrap_or("base").to_string();
            let steps: Vec<ReviewStep> = serde_json::from_value(args["steps"].clone()).map_err(|e| e.to_string())?;
            let v = state.lock().unwrap().review(which == "locked", args["hero"].as_u64().unwrap_or(0) as usize, args["hand"].as_str().unwrap_or(""), &steps)?;
            Ok(serde_json::to_value(v).unwrap())
        }
        "study_hand" => {
            let which = args["which"].as_str().unwrap_or("base").to_string();
            let hist: Vec<usize> = serde_json::from_value(args["history"].clone()).unwrap_or_default();
            let player = args["player"].as_u64().unwrap_or(0) as usize;
            let hand = args["hand"].as_str().unwrap_or("").to_string();
            let v = state.lock().unwrap().hand(which == "locked", &hist, player, &hand)?;
            Ok(serde_json::to_value(v).unwrap())
        }
        "study_range_grid" => Ok(json!(range_grid(args["range"].as_str().unwrap_or(""))?)),
        "study_node" => {
            let which = args["which"].as_str().unwrap_or("base").to_string();
            let hist: Vec<usize> = serde_json::from_value(args["history"].clone()).unwrap_or_default();
            let v = state.lock().unwrap().view(which == "locked", &hist)?;
            Ok(serde_json::to_value(v).unwrap())
        }
        _ => Err(format!("unknown command {cmd}")),
    })();
    let (code, text) = match result { Ok(v) => (200, v.to_string()), Err(e) => (500, json!(e).to_string()) };
    let ct = tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap();
    let _ = req.respond(tiny_http::Response::from_string(text).with_status_code(code).with_header(cors).with_header(ct));
}
