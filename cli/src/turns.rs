// Turn-start training examples from a two-player flop solve, and their labels (AGPL-3.0-or-later).
//
// `pontiac solve spot.json --export-turns <folder>` writes, for every way the flop betting can end
// with a turn card to come and chips behind, and for every turn card, both players' ranges as they
// arrive there and (for the finished solve) every hand's value. `pontiac label-turns <folder>`
// solves the records that have no values as turn starts and writes the values in.
//
// Layout of a folder (documented in docs/TURN_EXPORT.md, read by pontiac.read_turn_export):
//   index.json   the spot, the solve, the conventions and one entry per record
//   turns.bin    little-endian f32. Record i is 4 x 1326 numbers starting at number i * 5304:
//                weights of the player out of position, weights of the player in position,
//                values of the player out of position, values of the player in position.
//                A value that does not exist is NaN.
//   labels.jsonl one line per record labelled by `label-turns`

use crate::{action_names, card_name, round, version_string, Spot, CHIPS};
use postflop_solver::*;
use serde_json::{json, Value};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

pub const HANDS: usize = 1326;
pub const RECORD_FLOATS: usize = 4 * HANDS;
pub const FORMAT: &str = "pontiac-turn-export-1";
/// The fixed menu of the labels: turn and river bets of 33% and 75% of the pot, raises 2.5x.
pub const MENU_BETS: &str = "33%,75%";
pub const MENU_RAISE: &str = "2.5x";

/// Place of a two-card hand in the fixed order of 1,326: cards are numbered rank * 4 + suit
/// (2c = 0, 2d = 1, 2h = 2, 2s = 3, 3c = 4 … As = 51); hands are listed by their lower card, then
/// their higher card.
pub fn hand_index(a: u8, b: u8) -> usize {
    let (lo, hi) = if a < b { (a as usize, b as usize) } else { (b as usize, a as usize) };
    lo * (103 - lo) / 2 + hi - lo - 1
}

/// What `--export-turns` was asked for.
pub struct Export {
    dir: PathBuf,
    pub steps: Vec<u32>,
    bin: std::io::BufWriter<std::fs::File>,
    records: Vec<Value>,
    /// both ranges' mass at the flop start, counted over pairs of hands that can be held together
    root_mass: f64,
    pub seconds: f64,
}

impl Export {
    pub fn new(dir: &str, steps: Option<&str>, with_steps: bool) -> Result<Self, String> {
        let steps = if !with_steps { vec![] } else {
            match steps {
                None => vec![3, 10, 30],
                Some(t) => { let mut v = t.split(',').map(|x| x.trim().parse::<u32>().ok().filter(|n| *n > 0).ok_or(format!("--export-steps takes step numbers separated by commas, e.g. 3,10,30 (got '{t}')"))).collect::<Result<Vec<_>, _>>()?; v.sort(); v.dedup(); v }
            }
        };
        let dir = PathBuf::from(dir);
        std::fs::create_dir_all(&dir).map_err(|e| format!("cannot make the folder {}: {e}", dir.display()))?;
        if dir.join("index.json").exists() { return Err(format!("{} already holds an export; give an empty folder", dir.display())); }
        let bin = std::fs::File::create(dir.join("turns.bin")).map_err(|e| format!("cannot write in {}: {e}", dir.display()))?;
        Ok(Export { dir, steps, bin: std::io::BufWriter::new(bin), records: vec![], root_mass: 0.0, seconds: 0.0 })
    }

    /// Writes one record for every flop line that ends with a turn card to come and chips behind,
    /// times every turn card. `values`: the solve is finished and each hand's value goes in.
    pub fn write(&mut self, game: &mut PostFlopGame, spot: &Spot, kind: &str, step: Option<u32>, values: bool) -> Result<usize, String> {
        let t0 = std::time::Instant::now();
        game.back_to_root();
        if self.root_mass == 0.0 { self.root_mass = pair_mass(&spread(game, 0), &spread(game, 1)); }
        let stack = spot.tree.effective_stack;
        let mut todo: Vec<(Vec<usize>, String)> = vec![(vec![], "flop".to_string())];
        let mut lines: Vec<(Vec<usize>, String)> = vec![];
        while let Some((hist, path)) = todo.pop() {
            game.apply_history(&hist);
            if game.is_terminal_node() { continue; }
            if game.is_chance_node() {
                let t = game.total_bet_amount();
                if t[0].max(t[1]) < stack { lines.push((hist, path)); } // all-in on the flop: nothing left to decide
                continue;
            }
            let names = action_names(game, [0, 0]);
            let me = game.current_player();
            for i in (0..names.len()).rev() { let mut h = hist.clone(); h.push(i); todo.push((h, format!("{}/{}_{}", path, spot.names[me], names[i]))); }
        }
        lines.sort_by(|a, b| a.1.cmp(&b.1));
        let mut written = 0;
        let mut buf = vec![0f32; RECORD_FLOATS];
        for (hist, path) in &lines {
            game.apply_history(hist);
            let t = game.total_bet_amount();
            let pot = spot.tree.starting_pot + t[0] + t[1];
            let behind = stack - t[0].max(t[1]);
            let cards = game.possible_cards();
            for card in 0..52u8 {
                if cards & (1u64 << card) == 0 { continue; }
                game.apply_history(hist);
                game.play(card as usize);
                for x in buf.iter_mut() { *x = f32::NAN; }
                let mut w = [vec![0f32; HANDS], vec![0f32; HANDS]];
                if values { game.cache_normalized_weights(); }
                for p in 0..2 {
                    let hands = game.private_cards(p).to_vec();
                    let wt = game.weights(p).to_vec();
                    for (i, h) in hands.iter().enumerate() { w[p][hand_index(h.0, h.1)] = wt[i]; }
                    if values {
                        let ev = game.expected_values(p);
                        let mask = 1u64 << card;
                        for (i, h) in hands.iter().enumerate() {
                            // a hand that holds the turn card cannot be here: no value
                            if (1u64 << h.0 | 1u64 << h.1) & mask == 0 { buf[(2 + p) * HANDS + hand_index(h.0, h.1)] = ev[i] / CHIPS as f32; }
                        }
                    }
                    buf[p * HANDS..(p + 1) * HANDS].copy_from_slice(&w[p]);
                }
                let mass = pair_mass(&w[0], &w[1]);
                // a line nobody takes, or a card that leaves a player without a hand: nothing to learn from
                if !(mass > 0.0) { continue; }
                let reach = if self.root_mass > 0.0 { mass / self.root_mass / 45.0 } else { 0.0 };
                let mut board: Vec<String> = spot.card.flop.iter().map(|c| card_name(*c)).collect(); board.push(card_name(card));
                let mut rec = json!({
                    "n": self.records.len(), "kind": kind, "board": board.join(""), "path": format!("{path}/turn={}", card_name(card)),
                    "pot_bb": round(pot as f64 / CHIPS, 4), "behind_bb": round(behind as f64 / CHIPS, 4),
                    "first_to_act": spot.names[0], "line_reach": reach, "has_values": values,
                });
                if let Some(s) = step { rec["step"] = json!(s); }
                self.bin.write_all(&floats_to_bytes(&buf)).map_err(|e| format!("cannot write turns.bin: {e}"))?;
                self.records.push(rec);
                written += 1;
            }
        }
        game.back_to_root();
        self.seconds += t0.elapsed().as_secs_f64();
        Ok(written)
    }

    /// Both kinds of range at a step of a running solve: the step's own strategy, then the average so far.
    pub fn write_step(&mut self, game: &mut PostFlopGame, spot: &Spot, step: u32) -> Result<(), String> {
        game.read_step_strategy(true);
        let r = self.write(game, spot, "step", Some(step), false);
        game.read_step_strategy(false);
        r?;
        self.write(game, spot, "step_average", Some(step), false).map(|_| ())
    }

    pub fn finish(mut self, spot: &Spot, raw: &Value, solve: Value) -> Result<Value, String> {
        self.bin.flush().map_err(|e| format!("cannot write turns.bin: {e}"))?;
        let mut kinds = serde_json::Map::new();
        for r in &self.records { let k = r["kind"].as_str().unwrap_or("").to_string(); let n = kinds.get(&k).and_then(|x| x.as_u64()).unwrap_or(0); kinds.insert(k, json!(n + 1)); }
        let bytes = (self.records.len() * RECORD_FLOATS * 4) as u64;
        let index = json!({
            "format": FORMAT, "version": version_string(), "spot": raw, "solve": solve,
            "players": spot.names, "out_of_position": spot.names[0], "in_position": spot.names[1],
            "record_floats": RECORD_FLOATS, "hands": HANDS,
            "layout": "turns.bin is little-endian 32-bit floats. Record n starts at float n * 5304 and holds four rows of 1326: weights of the player out of position, weights of the player in position, values of the player out of position, values of the player in position.",
            "hand_order": "Cards are numbered rank * 4 + suit: ranks 2,3,…,K,A are 0 to 12, suits c,d,h,s are 0 to 3 (2c = 0, As = 51). The 1326 hands are listed by their lower card, then their higher card: (0,1), (0,2) … (0,51), (1,2) … (50,51).",
            "weights": "Not rescaled: a hand's starting weight in the spot times how often it takes this line. 0 for a hand that shares a card with the board or was never in the starting range.",
            "values": "Big blinds. A hand's value counts the whole pot at the turn start (pot_bb): with no rake the two players' range-weighted values add up to pot_bb. NaN where there is no value: the record is not labelled yet, the hand shares a card with the board, or it was never in the starting range.",
            "line_reach": "How often play arrives at this record from the flop start: both players' share of hands taking the line, times the chance of the turn card. Over all records of one kind and step, plus the lines that end on the flop, these add up to 1.",
            "kinds": {
                "finished": "ranges and values of the finished solve",
                "step": "ranges at a numbered step of the solve, from that step's own strategy (regret matching on the regrets so far); no values until labelled",
                "step_average": "ranges at a numbered step, from the average strategy up to that step; no values until labelled",
            },
            "step_ranges": if self.steps.is_empty() { json!(null) } else { json!("both: kind step is the step's own strategy, kind step_average the average so far") },
            "steps": self.steps, "records_by_kind": kinds, "bytes": bytes, "export_seconds": round(self.seconds, 2),
            "label_menu": {"turn_and_river_bets": MENU_BETS, "raise": MENU_RAISE, "note": "label-turns solves with this menu. For the finished records' values to mean the same thing, the flop solve's turn and river sizes must be the same; menu_matches says whether they are."},
            "menu_matches": menu_matches(raw),
            "records": self.records,
        });
        std::fs::write(self.dir.join("index.json"), index.to_string()).map_err(|e| format!("cannot write index.json: {e}"))?;
        Ok(json!({"folder": self.dir.display().to_string(), "records": index["records_by_kind"], "megabytes": round(bytes as f64 / 1048576.0, 1), "seconds": round(self.seconds, 2), "menu_matches": index["menu_matches"]}))
    }
}

/// True when the spot's turn and river sizes are the fixed label menu for both players.
fn menu_matches(raw: &Value) -> bool {
    let bt = raw.get("bet_tree").cloned().unwrap_or(json!({}));
    if bt.as_object().map_or(false, |o| o.values().any(|v| v.get("flop").is_some() || v.get("turn").is_some() || v.get("river").is_some()) && !o.contains_key("turn")) { return false; } // one tree per player: not checked, so not claimed
    let norm = |v: Option<&Value>, mult: bool| -> Vec<i64> {
        let mut out: Vec<i64> = match v {
            Some(Value::Array(a)) => a.iter().filter_map(|x| x.as_f64().or_else(|| x.as_str().and_then(|s| s.trim_end_matches(['%', 'x']).parse::<f64>().ok().map(|n| if s.ends_with('%') { n / 100.0 } else { n })))).map(|n| (n * 1000.0).round() as i64).collect(),
            Some(Value::String(s)) => s.split(',').filter_map(|t| { let t = t.trim(); t.trim_end_matches(['%', 'x']).parse::<f64>().ok().map(|n| if t.ends_with('%') { n / 100.0 } else { n }) }).map(|n| (n * 1000.0).round() as i64).collect(),
            Some(Value::Number(n)) => vec![(n.as_f64().unwrap_or(0.0) * 1000.0).round() as i64],
            _ => vec![],
        };
        let _ = mult; out.sort(); out
    };
    ["turn", "river"].iter().all(|s| {
        let st = bt.get(*s);
        norm(st.and_then(|x| x.get("bet")), false) == vec![330, 750] && norm(st.and_then(|x| x.get("raise")), true) == vec![2500] && st.and_then(|x| x.get("donk")).is_none()
    })
}

/// A player's weights at the current node, spread over the fixed order of 1,326 hands.
fn spread(game: &PostFlopGame, p: usize) -> Vec<f32> {
    let mut out = vec![0f32; HANDS];
    for (i, h) in game.private_cards(p).iter().enumerate() { out[hand_index(h.0, h.1)] = game.weights(p)[i]; }
    out
}

/// The sum of w0[a] * w1[b] over pairs of hands that share no card.
pub fn pair_mass(w0: &[f32], w1: &[f32]) -> f64 {
    let (mut s0, mut s1, mut same) = (0f64, 0f64, 0f64);
    let (mut c0, mut c1) = ([0f64; 52], [0f64; 52]);
    let mut i = 0;
    for lo in 0..52 { for hi in lo + 1..52 {
        let (a, b) = (w0[i] as f64, w1[i] as f64);
        s0 += a; s1 += b; same += a * b; c0[lo] += a; c0[hi] += a; c1[lo] += b; c1[hi] += b; i += 1;
    } }
    // all pairs, less those sharing a card (a pair that is the same hand shares two, so it is added back once)
    s0 * s1 - (0..52).map(|c| c0[c] * c1[c]).sum::<f64>() + same
}

fn floats_to_bytes(v: &[f32]) -> Vec<u8> { let mut b = Vec::with_capacity(v.len() * 4); for x in v { b.extend_from_slice(&x.to_le_bytes()); } b }
fn bytes_to_floats(b: &[u8]) -> Vec<f32> { b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect() }

// ------------------------------------------------------------------ labels

/// One finished label, as written to labels.jsonl.
fn read_done(dir: &Path) -> std::collections::HashSet<u64> {
    std::fs::read_to_string(dir.join("labels.jsonl")).unwrap_or_default().lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter_map(|v| v["n"].as_u64()).collect()
}

/// Solves one record as a turn start with the fixed menu, single-threaded, and returns both players' values.
fn label_one(rec: &Value, floats: &[f32], accuracy_pct: f64, max_steps: u32) -> Result<([Vec<f32>; 2], Value), String> {
    let board = rec["board"].as_str().ok_or("a record has no board")?;
    let flop = flop_from_str(&board[..6])?; let turn = card_from_str(&board[6..8])?;
    let dead: u64 = flop.iter().chain([turn].iter()).fold(0u64, |m, c| m | 1u64 << c);
    let mut ranges = vec![];
    for p in 0..2 {
        let w = &floats[p * HANDS..(p + 1) * HANDS];
        // the solver wants weights up to 1: a range's size does not change anyone's best play, so each is scaled to its largest hand
        let top = w.iter().cloned().fold(0f32, f32::max);
        if !(top > 0.0) { return Err("a player has no hands here".into()); }
        let (mut hands, mut wts) = (vec![], vec![]);
        let mut i = 0;
        for lo in 0..52u8 { for hi in lo + 1..52u8 {
            if w[i] > 0.0 && (1u64 << lo | 1u64 << hi) & dead == 0 { hands.push((lo, hi)); wts.push((w[i] / top).min(1.0)); }
            i += 1;
        } }
        if hands.is_empty() { return Err("a player has no hands here".into()); }
        ranges.push(Range::from_hands_weights(&hands, &wts)?);
    }
    let pot = (rec["pot_bb"].as_f64().unwrap_or(0.0) * CHIPS).round() as i32;
    let stack = (rec["behind_bb"].as_f64().unwrap_or(0.0) * CHIPS).round() as i32;
    let sizes = || BetSizeOptions::try_from((MENU_BETS, MENU_RAISE));
    let tree = TreeConfig {
        initial_state: BoardState::Turn, starting_pot: pot, effective_stack: stack, rake_rate: 0.0, rake_cap: 0.0,
        flop_bet_sizes: [sizes()?, sizes()?], turn_bet_sizes: [sizes()?, sizes()?], river_bet_sizes: [sizes()?, sizes()?],
        turn_donk_sizes: None, river_donk_sizes: None, add_allin_threshold: 0.67, force_allin_threshold: 0.15, merging_threshold: 0.1,
    };
    let card = CardConfig { range: [ranges[0].clone(), ranges[1].clone()], flop, turn, river: NOT_DEALT };
    let mut game = PostFlopGame::with_config(card, ActionTree::new_with_min_bet(tree, CHIPS as i32)?)?;
    let (mem, _) = game.memory_usage();
    game.allocate_memory(false);
    let t0 = std::time::Instant::now();
    let target = pot as f32 * accuracy_pct as f32 / 100.0;
    let (mut gain, mut it) = (f32::MAX, 0u32);
    while it < max_steps {
        solve_step(&game, it); it += 1;
        if it % 10 == 0 || it == max_steps { gain = compute_exploitability(&game); if gain <= target { break; } }
    }
    finalize(&mut game);
    game.back_to_root(); game.cache_normalized_weights();
    let mut out = [vec![f32::NAN; HANDS], vec![f32::NAN; HANDS]];
    for p in 0..2 {
        let ev = game.expected_values(p);
        for (i, h) in game.private_cards(p).iter().enumerate() { out[p][hand_index(h.0, h.1)] = ev[i] / CHIPS as f32; }
    }
    let info = json!({"n": rec["n"], "seconds": round(t0.elapsed().as_secs_f64(), 3), "steps": it, "gain_pct": round((gain / pot as f32 * 100.0) as f64, 4), "met": gain <= target, "memory_mb": round(mem as f64 / 1048576.0, 1)});
    Ok((out, info))
}

/// `pontiac label-turns <folder> [--kinds step,step_average] [--jobs N] [--accuracy 0.3] [--limit N] [--max-steps N]`
pub fn label_turns(dir: &str, kinds: Option<&str>, jobs: Option<&str>, accuracy: Option<&str>, limit: Option<&str>, max_steps: Option<&str>) -> Result<Value, String> {
    let dir = PathBuf::from(dir);
    let index: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("index.json")).map_err(|e| format!("{} is not a turn export (no index.json): {e}", dir.display()))?).map_err(|e| format!("index.json could not be read: {e}"))?;
    if index["format"] != FORMAT { return Err("index.json is not a pontiac turn export".into()); }
    let accuracy: f64 = match accuracy { None => 0.3, Some(x) => x.parse().ok().filter(|v| *v > 0.0).ok_or("--accuracy takes a percent of the pot, e.g. 0.3")? };
    let jobs: usize = match jobs { None => std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1), Some(x) => x.parse().ok().filter(|v| *v > 0).ok_or("--jobs takes a whole number")? };
    let limit: usize = match limit { None => usize::MAX, Some(x) => x.parse().map_err(|_| "--limit takes a whole number")? };
    let max_steps: u32 = match max_steps { None => 2000, Some(x) => x.parse().map_err(|_| "--max-steps takes a whole number")? };
    let kinds: Option<Vec<String>> = kinds.map(|k| k.split(',').map(|x| x.trim().to_string()).collect());
    let done = read_done(&dir);
    let records = index["records"].as_array().ok_or("index.json has no records")?;
    let todo: Vec<Value> = records.iter().filter(|r| {
        let n = r["n"].as_u64().unwrap_or(u64::MAX);
        !r["has_values"].as_bool().unwrap_or(false) && !done.contains(&n) && kinds.as_ref().map_or(true, |k| k.iter().any(|x| r["kind"] == x.as_str()))
    }).take(limit).cloned().collect();
    let already = done.len();
    let bin = std::sync::Mutex::new(std::fs::OpenOptions::new().read(true).write(true).open(dir.join("turns.bin")).map_err(|e| format!("cannot open turns.bin: {e}"))?);
    let log = std::sync::Mutex::new(std::fs::OpenOptions::new().create(true).append(true).open(dir.join("labels.jsonl")).map_err(|e| format!("cannot write labels.jsonl: {e}"))?);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let stats = std::sync::Mutex::new((0usize, 0usize, 0f64, 0f64, 0usize)); // labelled, failed, seconds, worst seconds, target missed
    let t0 = std::time::Instant::now();
    eprintln!("{} | {} records to label, {} already done | {} at a time, one core each | to {accuracy}% of the pot", version_string(), todo.len(), already, jobs.min(todo.len().max(1)));
    std::thread::scope(|sc| {
        for _ in 0..jobs.min(todo.len()) {
            sc.spawn(|| {
                // one core per solve: the solver's own work stays on this one thread
                let pool = rayon::ThreadPoolBuilder::new().num_threads(1).build().expect("thread pool");
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    if k >= todo.len() { break; }
                    let rec = &todo[k];
                    let n = rec["n"].as_u64().unwrap_or(0);
                    let mut bytes = vec![0u8; 2 * HANDS * 4];
                    let read = { let mut f = bin.lock().unwrap(); f.seek(SeekFrom::Start(n * (RECORD_FLOATS as u64) * 4)).and_then(|_| f.read_exact(&mut bytes)) };
                    let res = read.map_err(|e| format!("turns.bin: {e}")).and_then(|_| { let fl = bytes_to_floats(&bytes); pool.install(|| label_one(rec, &fl, accuracy, max_steps)) });
                    match res {
                        Ok((vals, info)) => {
                            let mut out = floats_to_bytes(&vals[0]); out.extend(floats_to_bytes(&vals[1]));
                            let wrote = { let mut f = bin.lock().unwrap(); f.seek(SeekFrom::Start((n * RECORD_FLOATS as u64 + 2 * HANDS as u64) * 4)).and_then(|_| f.write_all(&out)).and_then(|_| f.flush()) };
                            if wrote.is_ok() {
                                // the values are on disk before the record is marked done
                                let mut l = log.lock().unwrap(); let _ = writeln!(l, "{info}"); let _ = l.flush();
                                let mut s = stats.lock().unwrap(); let secs = info["seconds"].as_f64().unwrap_or(0.0);
                                s.0 += 1; s.2 += secs; s.3 = s.3.max(secs); if info["met"] != true { s.4 += 1; }
                                if s.0 % 25 == 0 { eprintln!("[label] {} of {} | {:.1}s a record on one core | {:.0}s so far", s.0, todo.len(), s.2 / s.0 as f64, t0.elapsed().as_secs_f64()); }
                            } else { stats.lock().unwrap().1 += 1; }
                        }
                        Err(e) => { let mut l = log.lock().unwrap(); let _ = writeln!(l, "{}", json!({"n": n, "error": e})); stats.lock().unwrap().1 += 1; }
                    }
                }
            });
        }
    });
    let s = stats.lock().unwrap();
    Ok(json!({"ok": true, "folder": dir.display().to_string(), "labelled": s.0, "already_labelled": already, "could_not_label": s.1, "target_missed": s.4,
        "seconds_per_record_one_core": if s.0 > 0 { round(s.2 / s.0 as f64, 2) } else { 0.0 }, "worst_seconds": round(s.3, 2), "wall_seconds": round(t0.elapsed().as_secs_f64(), 1), "jobs": jobs, "accuracy_pct": accuracy,
        "menu": {"turn_and_river_bets": MENU_BETS, "raise": MENU_RAISE}}))
}

/// For the round-trip check: a copy of an export's finished records with the values taken out,
/// so `label-turns` can solve them and the two sets of values can be compared.
pub fn strip_copy(dir: &str, out: &str, count: Option<&str>, min_reach: Option<&str>) -> Result<Value, String> {
    let (dir, out) = (PathBuf::from(dir), PathBuf::from(out));
    let mut index: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("index.json")).map_err(|e| format!("{}: {e}", dir.display()))?).map_err(|e| e.to_string())?;
    let count: usize = match count { None => 30, Some(x) => x.parse().map_err(|_| "--count takes a whole number")? };
    let min_reach: f64 = match min_reach { None => 0.0, Some(x) => x.parse().map_err(|_| "--min-reach takes a number")? };
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    if out.join("index.json").exists() { return Err(format!("{} already holds an export; give an empty folder", out.display())); }
    let fin: Vec<Value> = index["records"].as_array().ok_or("no records")?.iter().filter(|r| r["kind"] == "finished" && r["line_reach"].as_f64().unwrap_or(0.0) >= min_reach).cloned().collect();
    if fin.is_empty() { return Err("no finished records to copy".into()); }
    // spread the picks evenly over the finished records
    let step = (fin.len() as f64 / count.min(fin.len()) as f64).max(1.0);
    let picks: Vec<Value> = (0..count.min(fin.len())).map(|i| fin[(i as f64 * step) as usize].clone()).collect();
    let mut src = std::fs::File::open(dir.join("turns.bin")).map_err(|e| e.to_string())?;
    let mut dst = std::io::BufWriter::new(std::fs::File::create(out.join("turns.bin")).map_err(|e| e.to_string())?);
    let mut recs = vec![];
    for (k, r) in picks.iter().enumerate() {
        let n = r["n"].as_u64().unwrap_or(0);
        let mut bytes = vec![0u8; RECORD_FLOATS * 4];
        src.seek(SeekFrom::Start(n * RECORD_FLOATS as u64 * 4)).and_then(|_| src.read_exact(&mut bytes)).map_err(|e| e.to_string())?;
        let mut fl = bytes_to_floats(&bytes);
        for x in fl[2 * HANDS..].iter_mut() { *x = f32::NAN; }
        dst.write_all(&floats_to_bytes(&fl)).map_err(|e| e.to_string())?;
        let mut r2 = r.clone(); r2["n"] = json!(k); r2["from_n"] = json!(n); r2["has_values"] = json!(false); r2["kind"] = json!("stripped");
        recs.push(r2);
    }
    dst.flush().map_err(|e| e.to_string())?;
    index["records"] = json!(recs); index["copied_from"] = json!(dir.display().to_string());
    index["records_by_kind"] = json!({"stripped": picks.len()}); index["bytes"] = json!(picks.len() * RECORD_FLOATS * 4);
    std::fs::write(out.join("index.json"), index.to_string()).map_err(|e| e.to_string())?;
    Ok(json!({"ok": true, "folder": out.display().to_string(), "records": picks.len()}))
}

/// Refuses spots the export is not for, with a plain reason.
pub fn check_spot(spot: &Spot, raw: &Value) -> Result<(), String> {
    if spot.tree.initial_state != BoardState::Flop { return Err("--export-turns is for spots that start on the flop (a 3-card board)".into()); }
    if raw.get("later_cards").and_then(|x| x.as_str()).map_or(false, |x| x != "exact" && x != "all") { return Err("--export-turns needs every turn and river card dealt: remove \"later_cards\" or set it to \"exact\"".into()); }
    if ["habits", "node_locks"].iter().any(|k| raw.get(*k).and_then(|x| x.as_array()).map_or(false, |a| !a.is_empty())) { return Err("--export-turns takes a normal solve: remove node_locks and habits (examples from locked solves are a later job)".into()); }
    if raw.get("icm").map_or(false, |x| !x.is_null()) { return Err("--export-turns is for chip values: remove icm".into()); }
    if spot.tree.rake_rate > 0.0 { return Err("--export-turns is for solves without rake (the labels are solved without it)".into()); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_fixed_hand_order_counts_every_hand_once() {
        let mut n = 0;
        for lo in 0..52u8 { for hi in lo + 1..52u8 { assert_eq!(hand_index(lo, hi), n); assert_eq!(hand_index(hi, lo), n); n += 1; } }
        assert_eq!(n, HANDS);
    }
    #[test]
    fn pair_mass_counts_only_hands_that_can_be_held_together() {
        let mut a = vec![0f32; HANDS]; let mut b = vec![0f32; HANDS];
        a[hand_index(0, 1)] = 1.0; a[hand_index(2, 3)] = 0.5;
        b[hand_index(0, 1)] = 1.0; b[hand_index(1, 2)] = 1.0; b[hand_index(4, 5)] = 0.25;
        // (0,1) meets only (4,5); (2,3) meets (0,1) and (4,5)
        assert!((pair_mass(&a, &b) - (0.25 + 0.5 * 1.0 + 0.5 * 0.25)).abs() < 1e-9);
    }
}
