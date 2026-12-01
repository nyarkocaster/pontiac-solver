//! `pontiac sweep`: one spot solved over a list of flops, each kept as a library file, with one
//! summary row per flop and averages by kind of flop. Made for studies across many boards, by a
//! person or by an AI agent reading the summary.

use super::*;

const RANK_NAMES: [&str; 13] = ["2", "3", "4", "5", "6", "7", "8", "9", "T", "J", "Q", "K", "A"];

/// Every flop that is different once suits are renamed (1,755 of them), with how many of the
/// 22,100 real flops each stands for. Cards are rank * 4 + suit; highest rank first.
pub fn canonical_flops() -> Vec<([u8; 3], u32)> {
    let perms: Vec<[u8; 4]> = {
        let mut v = vec![];
        for a in 0..4u8 { for b in 0..4u8 { for c in 0..4u8 { for d in 0..4u8 {
            if a != b && a != c && a != d && b != c && b != d && c != d { v.push([a, b, c, d]); }
        } } } }
        v
    };
    let mut count: std::collections::BTreeMap<[u8; 3], u32> = Default::default();
    for a in 0..52u8 { for b in 0..a { for c in 0..b {
        let mut best = [255u8; 3];
        for p in &perms {
            let mut f = [a, b, c].map(|x| (x / 4) * 4 + p[(x % 4) as usize]);
            f.sort_unstable_by(|x, y| y.cmp(x));
            if f < best { best = f; }
        }
        *count.entry(best).or_insert(0) += 1;
    } } }
    count.into_iter().collect()
}

fn flop_text(f: &[u8; 3]) -> String { f.iter().map(|c| card_name(*c)).collect() }

/// What kind of flop this is, in the words players use.
pub fn texture(f: &[u8; 3]) -> Value {
    let mut ranks: Vec<u8> = f.iter().map(|c| c / 4).collect();
    ranks.sort_unstable_by(|a, b| b.cmp(a));
    let suits: std::collections::BTreeSet<u8> = f.iter().map(|c| c % 4).collect();
    let mut distinct = ranks.clone(); distinct.dedup();
    let pairing = match distinct.len() { 1 => "three of a kind", 2 => "paired", _ => "unpaired" };
    let suit = match suits.len() { 1 => "one suit", 2 => "two-tone", _ => "rainbow" };
    // straights that two hole cards can make right now: five-rank runs holding three different board ranks
    let has = |r: i32| -> bool { let r = if r == -1 { 12 } else { r }; distinct.iter().any(|x| *x as i32 == r) };
    let mut straights = 0;
    for low in -1..=8i32 { if (low..low + 5).filter(|r| has(*r)).count() == 3 { straights += 1; } }
    // open-ended or gutshot draws are possible when two board ranks sit within a five-rank run
    let top = ranks[0];
    let height = if top == 12 { "ace high" } else if top >= 9 { "king to jack high" } else if top >= 6 { "ten to eight high" } else { "seven high or lower" };
    let gap = if distinct.len() == 3 { (distinct[0] - distinct[2]) as i32 } else { 99 };
    let connected = if straights >= 2 { "very connected" } else if straights == 1 { "connected" } else if gap <= 6 || distinct.windows(2).any(|w| w[0] - w[1] <= 3) { "some straight draws" } else { "disconnected" };
    json!({"high_card": RANK_NAMES[top as usize], "height": height, "pairing": pairing, "suits": suit, "straights_possible": straights, "connected": connected})
}

/// The flops to solve. `all`: every different flop, weighted. A number: that many flops spread
/// evenly over all flops in proportion to how often each comes, so plain averages over the rows
/// stand for all flops. Otherwise a comma or space separated list, or a file holding one.
fn flop_list(arg: &str, seed: u64) -> Result<Vec<(String, f64)>, String> {
    let all = canonical_flops();
    if arg == "all" { return Ok(all.iter().map(|(f, n)| (flop_text(f), *n as f64)).collect()); }
    if let Ok(n) = arg.parse::<usize>() {
        if n == 0 || n > all.len() { return Err(format!("--flops takes 1 to {} as a number", all.len())); }
        // order by kind so an even spread covers every kind, then step through by how often each comes
        let mut sorted = all.clone();
        sorted.sort_by_key(|(f, _)| { let t = texture(f); (t["pairing"].as_str().unwrap().len(), t["suits"].as_str().unwrap().len(), std::cmp::Reverse(f[0] / 4), std::cmp::Reverse(f[1] / 4), std::cmp::Reverse(f[2] / 4), *f) });
        let total: f64 = sorted.iter().map(|x| x.1 as f64).sum();
        let step = total / n as f64;
        // a fixed starting point per seed, between 0 and one step
        let frac = ((seed.wrapping_mul(0x9E3779B97F4A7C15) >> 11) as f64 / (1u64 << 53) as f64).clamp(0.0, 0.999999);
        let (mut next, mut cum, mut out) = (frac * step, 0.0, vec![]);
        for (f, w) in &sorted {
            cum += *w as f64;
            while next < cum && out.len() < n { if out.last().map_or(true, |l: &(String, f64)| l.0 != flop_text(f)) { out.push((flop_text(f), 1.0)); } else { out.last_mut().unwrap().1 += 1.0; } next += step; }
        }
        return Ok(out);
    }
    // another sweep's folder: the same flops with the same weights, so the two sweeps can be set side by side
    let folder = std::path::Path::new(arg);
    if folder.is_dir() {
        let path = folder.join("summary.json");
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&path).map_err(|_| format!("{arg} is a folder but holds no finished sweep (no summary.json)"))?).map_err(|e| format!("{}: {e}", path.display()))?;
        let out: Vec<(String, f64)> = v["rows"].as_array().map(|rows| rows.iter().filter_map(|r| Some((r["flop"].as_str()?.to_string(), r["weight"].as_f64().unwrap_or(1.0)))).collect()).unwrap_or_default();
        if out.is_empty() { return Err(format!("the sweep in {arg} has no flops")); }
        return Ok(out);
    }
    let text = if std::path::Path::new(arg).is_file() { std::fs::read_to_string(arg).map_err(|e| format!("cannot read {arg}: {e}"))? } else { arg.to_string() };
    let mut out = vec![];
    for tok in text.split(|c: char| c == ',' || c.is_whitespace()).filter(|t| !t.is_empty()) {
        if tok.len() != 6 || (0..3).any(|i| parse_card(&tok[i * 2..i * 2 + 2]).is_none()) { return Err(format!("'{tok}' is not a flop; write three cards like Qh8c3h")); }
        out.push((tok.to_string(), 1.0));
    }
    if out.is_empty() { return Err("--flops: give all, a number, a list like \"Qh8c3h,Ts7s2d\", or a file holding such a list".into()); }
    Ok(out)
}

/// How often the player to act takes each action, over the whole range that gets here.
fn action_mix(game: &mut PostFlopGame) -> Vec<f64> {
    game.cache_normalized_weights();
    let p = game.current_player();
    let (w, s) = (game.normalized_weights(p).to_vec(), game.strategy());
    let n = w.len(); let na = s.len() / n.max(1);
    let total: f64 = w.iter().map(|x| *x as f64).sum();
    (0..na).map(|a| if total > 0.0 { (0..n).map(|h| w[h] as f64 * s[a * n + h] as f64).sum::<f64>() / total } else { 0.0 }).collect()
}

/// One flop's row: who is ahead, who holds the very strong hands, and what both players do first.
fn flop_row(game: &mut PostFlopGame, spot: &Spot) -> Value {
    let ev = root_evs(game);
    game.back_to_root(); game.cache_normalized_weights();
    let mut players = Map::new();
    for p in 0..2 {
        let (eq, w) = (game.equity(p), game.normalized_weights(p).to_vec());
        let total: f64 = w.iter().map(|x| *x as f64).sum();
        let share = |f: &dyn Fn(f32) -> bool| if total > 0.0 { (0..w.len()).filter(|i| f(eq[*i])).map(|i| w[i] as f64).sum::<f64>() / total } else { 0.0 };
        let mean = if total > 0.0 { (0..w.len()).map(|i| eq[i] as f64 * w[i] as f64).sum::<f64>() / total } else { 0.0 };
        players.insert(spot.names[p].clone(), json!({
            "equity": round(mean, 4), "ev_bb": round(ev[p], 3),
            "share_at_75_equity_or_more": round(share(&|e| e >= 0.75), 4),
            "share_at_50_to_75": round(share(&|e| (0.5..0.75).contains(&e)), 4),
            "share_under_33": round(share(&|e| e < 0.33), 4),
        }));
    }
    let mut row = Map::new();
    row.insert("players".into(), Value::Object(players));
    let named = |game: &mut PostFlopGame| -> Value {
        let names = action_names(game, [0, 0]);
        let mix = action_mix(game);
        let m: Map<String, Value> = names.into_iter().zip(mix).map(|(n, f)| (n, json!(round(f, 4)))).collect();
        Value::Object(m)
    };
    let first = named(game);
    let first_bets = 1.0 - first.get("check").and_then(|x| x.as_f64()).unwrap_or(0.0);
    row.insert("first_to_act".into(), json!({"player": spot.names[0], "actions": first, "bets": round(first_bets, 4)}));
    if let Some(i) = game.available_actions().iter().position(|a| matches!(a, Action::Check)) {
        game.play(i);
        if !game.is_terminal_node() && !game.is_chance_node() {
            let second = named(game);
            let bets = 1.0 - second.get("check").and_then(|x| x.as_f64()).unwrap_or(0.0);
            row.insert("after_a_check".into(), json!({"player": spot.names[1], "actions": second, "bets": round(bets, 4)}));
        }
        game.back_to_root();
    }
    Value::Object(row)
}

fn avg(rows: &[&Value], get: &dyn Fn(&Value) -> Option<f64>) -> Value {
    let (mut s, mut w) = (0.0, 0.0);
    for r in rows { if let Some(x) = get(r) { let k = r["weight"].as_f64().unwrap_or(1.0); s += x * k; w += k; } }
    if w > 0.0 { json!(round(s / w, 4)) } else { Value::Null }
}

/// Averages of the solves made with the spot's habits and locks, when it has any: what each player
/// averages then, and how much that is above or below the normal solve.
fn locked_averages(rows: &[&Value], names: &[String; 2]) -> Option<Value> {
    let with: Vec<&Value> = rows.iter().copied().filter(|r| r["with_locks"].is_object()).collect();
    if with.is_empty() { return None; }
    let per = |f: &dyn Fn(&Value, &String) -> Option<f64>| -> Value { Value::Object(names.iter().map(|n| (n.clone(), avg(&with, &|r| f(r, n)))).collect()) };
    Some(json!({
        "flops": with.len(),
        "ev_bb": per(&|r, n| r["with_locks"]["players"][n]["ev_bb"].as_f64()),
        "ev_change_bb": per(&|r, n| r["with_locks"]["ev_change_bb"][n].as_f64()),
        "first_to_act_bets": avg(&with, &|r| r["with_locks"]["first_to_act"]["bets"].as_f64()),
        "after_a_check_bets": avg(&with, &|r| r["with_locks"]["after_a_check"]["bets"].as_f64()),
    }))
}

fn averages(rows: &[&Value], names: &[String; 2]) -> Value {
    let mut v = averages_normal(rows, names);
    if let Some(l) = locked_averages(rows, names) { v["with_locks"] = l; }
    v
}

fn averages_normal(rows: &[&Value], names: &[String; 2]) -> Value {
    json!({
        "flops": rows.len(),
        "weight": round(rows.iter().map(|r| r["weight"].as_f64().unwrap_or(1.0)).sum::<f64>(), 1),
        "first_to_act_bets": avg(rows, &|r| r["first_to_act"]["bets"].as_f64()),
        "after_a_check_bets": avg(rows, &|r| r["after_a_check"]["bets"].as_f64()),
        "equity": {names[0].clone(): avg(rows, &|r| r["players"][&names[0]]["equity"].as_f64()), names[1].clone(): avg(rows, &|r| r["players"][&names[1]]["equity"].as_f64())},
        "ev_bb": {names[0].clone(): avg(rows, &|r| r["players"][&names[0]]["ev_bb"].as_f64()), names[1].clone(): avg(rows, &|r| r["players"][&names[1]]["ev_bb"].as_f64())},
        "share_at_75_equity_or_more": {names[0].clone(): avg(rows, &|r| r["players"][&names[0]]["share_at_75_equity_or_more"].as_f64()), names[1].clone(): avg(rows, &|r| r["players"][&names[1]]["share_at_75_equity_or_more"].as_f64())},
    })
}

pub fn sweep(spot_path: &str, flops_arg: &str, out_dir: &str, seed: u64, bits: u8, fresh: bool, list_only: bool) -> Result<Value, String> {
    let text = std::fs::read_to_string(spot_path).map_err(|e| format!("cannot read {spot_path}: {e}"))?;
    let raw: Value = serde_json::from_str(&text).map_err(|e| format!("{spot_path} is not valid JSON: {e}"))?;
    if three_players(&raw).is_some() { return Err("sweep is for two-player spots".into()); }
    // with habits or node locks every flop is solved twice: normally, then with the locks read off that solve
    let locks: Vec<Value> = raw.get("node_locks").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let habits: Vec<Value> = raw.get("habits").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let two_pass = !locks.is_empty() || !habits.is_empty();
    if raw.get("icm").map_or(false, |x| !x.is_null()) { return Err("sweep is not available with icm yet".into()); }
    let flops = flop_list(flops_arg, seed)?;
    if list_only {
        return Ok(json!({"ok": true, "flops": flops.len(), "list": flops.iter().map(|(f, w)| json!({"flop": f, "weight": w, "texture": texture(&[0, 1, 2].map(|k| parse_card(&f[k * 2..k * 2 + 2]).unwrap()))})).collect::<Vec<_>>()}));
    }
    std::fs::create_dir_all(out_dir).map_err(|e| format!("cannot make {out_dir}: {e}"))?;
    let rows_path = format!("{out_dir}/rows.jsonl");
    if fresh { let _ = std::fs::remove_file(&rows_path); }
    // rows from an earlier, interrupted sweep of the same spot are kept
    let spot_key = { let mut r = raw.clone(); if let Some(m) = r.as_object_mut() { m.remove("board"); m.remove("threads"); } r.to_string() };
    let mut done: std::collections::HashMap<String, Value> = Default::default();
    if let Ok(t) = std::fs::read_to_string(&rows_path) {
        for line in t.lines() { if let Ok(v) = serde_json::from_str::<Value>(line) { if v["spot_key"].as_str() == Some(&spot_key) { if let Some(f) = v["flop"].as_str() { done.insert(f.to_string(), v.clone()); } } } }
        if done.is_empty() && !t.trim().is_empty() { return Err(format!("{out_dir} holds a sweep of a different spot; use another folder or add --fresh")); }
    }
    let mut threads = 0usize;
    let t_all = Instant::now();
    let mut names: Option<[String; 2]> = None;
    let mut rows: Vec<Value> = vec![];
    let mut solved_now = 0usize;
    for (i, (flop, weight)) in flops.iter().enumerate() {
        let mut r = raw.clone();
        r["board"] = json!(flop);
        let spot = parse_spot(&r)?;
        if spot.tree.initial_state != BoardState::Flop { return Err("sweep is for flop spots".into()); }
        if names.is_none() { names = Some(spot.names.clone()); }
        let file = format!("{out_dir}/{flop}.plib");
        if let Some(v) = done.get(flop) { if std::path::Path::new(&file).is_file() { let mut v = v.clone(); v["weight"] = json!(weight); rows.push(v); continue; } }
        if threads == 0 { threads = if spot.threads > 0 { spot.threads } else { std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2) }; }
        let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().map_err(|e| e.to_string())?;
        let mut game = build(&spot)?;
        let (mem_full, mem_small) = game.memory_usage();
        let compress = match raw.get("compress") { Some(Value::Bool(b)) => *b, _ => mem_full as f64 / 1048576.0 > 1500.0 };
        let mem_mb = if compress { mem_small } else { mem_full } as f64 / 1048576.0;
        if let Some(cap) = raw.get("max_memory_mb").and_then(|x| x.as_f64()) { if mem_mb > cap { return Err(format!("this spot needs about {:.0} MB, over max_memory_mb = {cap}", mem_mb)); } }
        game.allocate_memory(compress);
        eprintln!("flop {} of {}: {flop} | {:.0} MB | {} threads", i + 1, flops.len(), mem_mb, threads);
        let s = pool.install(|| run(&mut game, &spot, if two_pass { spot.max_seconds * 0.45 } else { spot.max_seconds }, flop));
        let pot = spot.tree.starting_pot as f32;
        let mut row = flop_row(&mut game, &spot);
        let expl = round((s.exploit / pot * 100.0) as f64, 3);
        let solve_info = json!({"exploitability_pct": expl, "iterations": s.iterations, "runtime_seconds": round(s.seconds, 2), "stopped_because": s.stopped});
        game.back_to_root();
        let lib = write_library(&mut game, &spot.names, &r, solve_info, &file, bits)?;
        let m = row.as_object_mut().unwrap();
        m.insert("flop".into(), json!(flop)); m.insert("weight".into(), json!(weight));
        m.insert("texture".into(), texture(&[0, 1, 2].map(|k| parse_card(&flop[k * 2..k * 2 + 2]).unwrap())));
        m.insert("exploitability_pct".into(), json!(expl)); m.insert("iterations".into(), json!(s.iterations));
        m.insert("seconds".into(), json!(round(s.seconds, 1))); m.insert("stopped_because".into(), json!(s.stopped));
        m.insert("file".into(), json!(format!("{flop}.plib"))); m.insert("bytes".into(), lib["bytes"].clone());
        m.insert("spot_key".into(), json!(spot_key));
        if two_pass {
            // the library file above is the normal solve; the solve with the locks is reported beside it
            let with = (|| -> Result<Value, String> {
                game.back_to_root();
                let planned = planned_locks(&mut game, &spot, &habits, &locks)?;
                drop(game);
                let mut g2 = build(&spot)?;
                g2.allocate_memory(compress);
                for (h, st) in &planned { g2.apply_history(h); g2.lock_current_strategy(st); }
                g2.back_to_root();
                let s2 = pool.install(|| run(&mut g2, &spot, spot.max_seconds * 0.55, flop));
                let lr = flop_row(&mut g2, &spot);
                let change: Map<String, Value> = spot.names.iter().map(|n| (n.clone(), json!(round(lr["players"][n]["ev_bb"].as_f64().unwrap_or(0.0) - row["players"][n]["ev_bb"].as_f64().unwrap_or(0.0), 3)))).collect();
                Ok(json!({"locked_decisions": planned.len(), "players": lr["players"], "first_to_act": lr["first_to_act"], "after_a_check": lr["after_a_check"], "ev_change_bb": change,
                    "iterations": s2.iterations, "seconds": round(s2.seconds, 1), "stopped_because": s2.stopped}))
            })();
            let m = row.as_object_mut().unwrap();
            match with { Ok(v) => { m.insert("with_locks".into(), v); } Err(e) => { m.insert("with_locks_error".into(), json!(e)); } }
        }
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&rows_path).map_err(|e| format!("cannot write {rows_path}: {e}"))?;
        writeln!(f, "{}", row).map_err(|e| e.to_string())?;
        rows.push(row); solved_now += 1;
    }
    let names = names.ok_or("no flops")?;
    for r in rows.iter_mut() { r.as_object_mut().unwrap().remove("spot_key"); }
    let refs: Vec<&Value> = rows.iter().collect();
    let mut by = Map::new();
    for key in ["height", "pairing", "suits", "connected"] {
        let mut groups: std::collections::BTreeMap<String, Vec<&Value>> = Default::default();
        for r in &rows { groups.entry(r["texture"][key].as_str().unwrap_or("?").to_string()).or_default().push(r); }
        by.insert(key.into(), Value::Object(groups.into_iter().map(|(k, v)| (k, averages(&v, &names))).collect()));
    }
    let not_done: Vec<&str> = rows.iter().filter(|r| r["stopped_because"].as_str() != Some("target_reached")).filter_map(|r| r["flop"].as_str()).collect();
    let summary = json!({
        "ok": true, "version": version_string(),
        "spot": raw, "out_of_position": names[0], "in_position": names[1],
        "flops_asked": flops_arg, "flops": rows.len(), "solved_now": solved_now, "kept_from_before": rows.len() - solved_now,
        "total_seconds": round(t_all.elapsed().as_secs_f64(), 1),
        "units": "frequencies, equity and shares are 0-1; ev_bb counts the pot at the start of the spot; `weight` is how many real flops a row stands for, and every average here uses it; `bets` is 1 minus the share of checks; with habits or node_locks, `with_locks` holds the same figures for the solve with them in place and `ev_change_bb` is that solve's ev_bb minus the normal solve's",
        "locked": two_pass,
        "with_locks_failed": rows.iter().filter(|r| r["with_locks_error"].is_string()).map(|r| json!({"flop": r["flop"], "why": r["with_locks_error"]})).collect::<Vec<_>>(),
        "stopped_before_target": not_done,
        "all_flops": averages(&refs, &names),
        "by_kind_of_flop": by,
        "rows": rows,
        "how_to_look_closer": format!("Each flop is a library file in this folder: pontiac query {out_dir}/<flop>.plib --node \"flop/{}_check\" [--hand AKs]. Turns are solved when asked for: --node \"flop/.../turn=7h\".", names[0]),
    });
    std::fs::write(format!("{out_dir}/summary.json"), serde_json::to_string_pretty(&summary).unwrap()).map_err(|e| format!("cannot write summary: {e}"))?;
    // a flat table for spreadsheets
    let mut csv = format!("flop,weight,high_card,height,pairing,suits,connected,straights_possible,{0}_equity,{1}_equity,{0}_ev_bb,{1}_ev_bb,{0}_share_75_plus,{1}_share_75_plus,{0}_bets,{1}_bets_after_check,exploitability_pct,seconds{2}\n", names[0], names[1], if two_pass { format!(",{0}_ev_bb_with_locks,{1}_ev_bb_with_locks,{0}_ev_change_bb,{1}_ev_change_bb", names[0], names[1]) } else { String::new() });
    let num = |v: &Value| v.as_f64().map(|x| x.to_string()).unwrap_or_default();
    for r in summary["rows"].as_array().unwrap() {
        let (t, p) = (&r["texture"], &r["players"]);
        csv += &format!("{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n", r["flop"].as_str().unwrap_or(""), num(&r["weight"]), t["high_card"].as_str().unwrap_or(""), t["height"].as_str().unwrap_or(""), t["pairing"].as_str().unwrap_or(""), t["suits"].as_str().unwrap_or(""), t["connected"].as_str().unwrap_or(""), num(&t["straights_possible"]),
            num(&p[&names[0]]["equity"]), num(&p[&names[1]]["equity"]), num(&p[&names[0]]["ev_bb"]), num(&p[&names[1]]["ev_bb"]), num(&p[&names[0]]["share_at_75_equity_or_more"]), num(&p[&names[1]]["share_at_75_equity_or_more"]),
            num(&r["first_to_act"]["bets"]), num(&r["after_a_check"]["bets"]), num(&r["exploitability_pct"]), num(&r["seconds"]));
        if two_pass {
            let w = &r["with_locks"];
            csv.pop(); // the line's newline: four more columns follow
            csv += &format!(",{},{},{},{}\n", num(&w["players"][&names[0]]["ev_bb"]), num(&w["players"][&names[1]]["ev_bb"]), num(&w["ev_change_bb"][&names[0]]), num(&w["ev_change_bb"][&names[1]]));
        }
    }
    std::fs::write(format!("{out_dir}/summary.csv"), csv).map_err(|e| format!("cannot write summary.csv: {e}"))?;
    Ok(summary)
}
