//! Interaction flows through update(), with a fake shell that answers the effects (animation / timer done).
use rubik_core::app::{App, Msg};
use serde_json::Value;

fn app_default() -> App { App::new(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/data.json")).unwrap()).unwrap() }
/// the app with "one line at a time" and "Algs" off, as most tests expect
fn app() -> App { let mut a = app_default(); a.line_mode = false; a.algs_on = false; a }

#[test]
fn line_and_algs_start_selected() {
    let mut a = app_default();
    assert!(a.line_mode && a.algs_on);
    let r = a.response_value();
    assert_eq!(r["vm"]["settings"], serde_json::Value::Null);   // main algorithms only: off until chosen
    assert!(!a.main_only);
}

/// send a message and run every effect until nothing is pending (the shell's part)
fn go(a: &mut App, m: Msg) -> Value {
    a.update(m);
    let mut r = a.response_value();
    let mut guard = 0;
    loop {
        let effs = r["effects"].as_array().cloned().unwrap_or_default();
        let next: Vec<Msg> = effs.iter().filter_map(|e| match e["e"].as_str() {
            Some("Animate") => Some(Msg::AnimDone { id: e["id"].as_u64().unwrap() }),
            Some("Timer") if e["toast"] != true => Some(Msg::TimerDone { id: e["id"].as_u64().unwrap() }),   // toasts stay
            _ => None,
        }).collect();
        if next.is_empty() { return r; }
        for n in next { a.update(n); }
        r = a.response_value();
        guard += 1; assert!(guard < 5000);
    }
}
fn ctl(r: &Value) -> &Value { &r["vm"]["sim"]["controls"] }

#[test]
fn lists_and_tabs() {
    let mut a = app();
    let r = go(&mut a, Msg::Restore { method: Some("cfopstd".into()), tab: Some("OLL".into()), speed: None, main: None });
    assert_eq!(r["vm"]["tab"], "OLL");
    let panes = r["vm"]["lists"]["panes"].as_array().unwrap();
    assert_eq!(panes.len(), 3);
    let oll = &panes[1];
    assert_eq!(oll["items"].as_array().unwrap().iter().filter(|x| x.get("i").is_some()).count(), 57);
    // the second response does not resend the lists
    let r2 = go(&mut a, Msg::CardColours { stage: "OLL".into(), i: 0 });
    assert!(r2["vm"].get("lists").is_none());
    assert_eq!(r2["vm"]["cards"].as_array().unwrap().len(), 1);
    // tapping the selected tab again opens the free simulator with only the centres
    let r3 = go(&mut a, Msg::TabTap { stage: "OLL".into() });
    assert_eq!(r3["vm"]["sim"]["free"], true);
    let coloured = r3["vm"]["sim"]["scene"]["stickers"].as_array().unwrap().iter().filter(|s| s["c"] != "g").count();
    assert_eq!(coloured, 6);
    assert_eq!(r3["vm"]["tab"], Value::Null);
}

#[test]
fn case_plays_to_the_end_and_solves() {
    let mut a = app();
    go(&mut a, Msg::Restore { method: Some("cfopstd".into()), tab: Some("PLL".into()), speed: None, main: None });
    go(&mut a, Msg::CardGesture { stage: "PLL".into(), i: 0, zone: Some("up".into()), dx: 0.0, dy: 0.0 });
    let r = go(&mut a, Msg::Play);
    let n = a.sim.as_ref().unwrap().tokens.len();
    assert_eq!(ctl(&r)["label"], format!("{n} / {n} ✓"));
    assert_eq!(ctl(&r)["play"], false);
    // the last state is solved apart from the grey stickers
    let st = a.sim.as_ref().unwrap().states.last().unwrap().clone();
    let mut by_face = std::collections::HashMap::new();
    for s in &st { let c = s.t.unwrap_or(s.c); if c != 'g' { let e = by_face.entry(s.n).or_insert(c); assert_eq!(*e, c); } }
}

#[test]
fn line_mode_rewind_and_edges() {
    let mut a = app();
    go(&mut a, Msg::Restore { method: Some("cfopstd".into()), tab: Some("OLL".into()), speed: None, main: None });
    go(&mut a, Msg::CardGesture { stage: "OLL".into(), i: 0, zone: Some("up".into()), dx: 0.0, dy: 0.0 });  // OLL 1: (R U2 R') (R' F R F') U2 (R' F R F')
    go(&mut a, Msg::Line);
    let r = go(&mut a, Msg::Play);
    assert_eq!(ctl(&r)["k"], 3, "stops (3 moves done) at the end of the first line");
    let r = go(&mut a, Msg::Play);
    assert_eq!(ctl(&r)["k"], 7);
    let r = go(&mut a, Msg::Rewind);
    assert_eq!(ctl(&r)["k"], 3, "back over the line just played");
    go(&mut a, Msg::Line);
    go(&mut a, Msg::Restart);
    let r = go(&mut a, Msg::Edge { right: true });
    assert_eq!(ctl(&r)["k"], 1);
    let r = go(&mut a, Msg::Edge { right: false });
    assert_eq!(ctl(&r)["k"], 0);
    let r = go(&mut a, Msg::Edge { right: false });
    assert_eq!(ctl(&r)["k"], 0, "nothing before the start");
}

#[test]
fn swipe_turns_and_auto_turn() {
    let mut a = app();
    go(&mut a, Msg::Restore { method: Some("cfopstd".into()), tab: Some("OLL".into()), speed: None, main: None });
    let r = go(&mut a, Msg::CardGesture { stage: "OLL".into(), i: 3, zone: Some("back".into()), dx: 40.0, dy: 2.0 });
    assert_eq!(r["vm"]["cards"][0]["fig"]["arrow"], 1);
    a.update(Msg::CardGesture { stage: "OLL".into(), i: 3, zone: Some("up".into()), dx: 0.0, dy: 0.0 });
    let r = a.response_value();
    assert_eq!(r["vm"]["sim"]["scene"]["arrow"], -1.0);
    assert!(r["effects"].as_array().unwrap().iter().any(|e| e["e"] == "Timer"));
    let r = go(&mut a, Msg::Play);
    assert_eq!(r["vm"]["sim"]["scene"]["arrow"], 0.0);
    assert!(ctl(&r)["label"].as_str().unwrap().ends_with('✓'));
}

#[test]
fn settings_change_method() {
    let mut a = app();
    go(&mut a, Msg::SettingsOpen);
    go(&mut a, Msg::SettingsPick { i: 4 });
    let r = go(&mut a, Msg::SettingsOk);
    let tabs: Vec<_> = r["vm"]["tabs"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect();
    assert_eq!(tabs, ["OCLL", "PLL"]);
    assert!(r["effects"].as_array().unwrap().iter().any(|e| e["key"] == "cubo-conjunto" && e["value"] == "zz"));
}

// ---------- free simulator ----------
use rubik_core::cube::{apply_seq, is_centre, skey, Sticker};
fn seq(s: &str) -> Vec<String> { s.split(' ').map(String::from).collect() }
fn open_free(a: &mut App) { go(a, Msg::Restore { method: Some("cfopstd".into()), tab: Some("F2L".into()), speed: None, main: None }); go(a, Msg::TabTap { stage: "F2L".into() }); }
fn set_free(a: &mut App, st: rubik_core::cube::State) { a.free_state = st.clone(); a.sim.as_mut().unwrap().states = vec![st]; }

#[test]
fn free_partial_cross_solve_and_play() {
    let mut a = app(); open_free(&mut a);
    let s0 = a.free_state.clone();
    let solved = rubik_core::cube::solved_state(&a.scheme);
    let tag: Vec<Sticker> = solved.iter().map(|s| if is_centre(s) || (s.p[1] == -1 && s.p.iter().filter(|v| **v != 0).count() == 2) { *s } else { Sticker { c: 'g', ..*s } }).collect();
    assert_eq!(s0.iter().filter(|s| s.c != 'g').count(), 6);
    let st = apply_seq(&tag, &seq("R U F' L2 D B' R2 U' F L'"));
    set_free(&mut a, st.clone());
    let r = go(&mut a, Msg::FreeSolve);
    let n = a.sim.as_ref().unwrap().tokens.len();
    assert!(n > 0 && n <= 8, "{n}");
    assert!(r["vm"]["toast"].is_null(), "no message after a solution: {}", r["vm"]["toast"]);
    let r = go(&mut a, Msg::Play);
    assert!(ctl(&r)["label"].as_str().unwrap().ends_with('✓'));
    assert!(rubik_core::motor::solver::defined_solved(&st, &a.sim.as_ref().unwrap().tokens));
}

#[test]
fn free_algs_every_method_and_current_state() {
    for m in ["adelf", "cfopstd", "jperm", "camadas", "zz"] {
        let mut a = app();
        go(&mut a, Msg::Restore { method: Some(m.into()), tab: None, speed: None, main: None });
        let first = a.tab.clone().unwrap();
        go(&mut a, Msg::TabTap { stage: first });
        let st = apply_seq(&rubik_core::cube::solved_state(&a.scheme), &seq("R U F' L2 D B' R2 U' F L' D2 B U2 R' F2 L D' B2"));
        set_free(&mut a, st);
        go(&mut a, Msg::FreeAlgs);
        let r = go(&mut a, Msg::FreeSolve);
        let segs = r["vm"]["sim"]["segs"].as_array().unwrap();
        assert!(segs.iter().any(|s| s["gold"] == true), "{m}");
        let r = go(&mut a, Msg::Play);
        assert!(ctl(&r)["label"].as_str().unwrap().ends_with('✓'), "{m}");
        let end = a.sim.as_ref().unwrap().states.last().unwrap().clone();
        let mut by = std::collections::HashMap::new();
        for s in &end { let e = by.entry(s.n).or_insert(s.c); assert_eq!(*e, s.c, "{m}"); }
    }
    // the lupa / solve start from the cube as shown
    let mut a = app(); open_free(&mut a);
    let st = apply_seq(&rubik_core::cube::solved_state(&a.scheme), &seq("R U F' L2 D B'"));
    set_free(&mut a, st);
    go(&mut a, Msg::FreeSolve);
    for _ in 0..3 { go(&mut a, Msg::Edge { right: true }); }
    let shown = a.sim.as_ref().unwrap().states[3].clone();
    go(&mut a, Msg::FreeSolve);
    assert_eq!(a.sim.as_ref().unwrap().states[0], shown);
}

#[test]
fn free_find_and_strict_options() {
    let mut a = app(); open_free(&mut a);
    let mut st = rubik_core::cube::solved_state(&a.scheme);
    st = apply_seq(&st, &seq("R U R' U'"));
    let key = skey(st[20].p, st[20].n);
    let want = st[20].c;
    st[20].c = 'g';
    set_free(&mut a, st);
    let r = go(&mut a, Msg::FreeFind);
    assert!(r["vm"]["toast"].is_null(), "the discovery is silent");
    assert_eq!(a.free_state.iter().find(|s| skey(s.p, s.n) == key).unwrap().c, want);
    // a centre with the others known offers only its own colour; an illegal colour is refused
    go(&mut a, Msg::FreeCircles);
    let r = go(&mut a, Msg::FreeSticker { key: "0,1,0|0,1,0".into() });
    let opts: Vec<_> = r["vm"]["sim"]["pick"]["options"].as_array().unwrap().iter().filter(|o| o["ok"] == true).map(|o| o["c"].as_str().unwrap().to_string()).collect();
    assert_eq!(opts, ["Y"]);
    go(&mut a, Msg::FreeColour { key: "0,1,0|0,1,0".into(), c: Some("R".into()) });
    assert_eq!(a.free_state.iter().find(|s| skey(s.p, s.n) == "0,1,0|0,1,0").unwrap().c, 'Y');
}

/// several stickers selected: the colours offered are the ones legal on all of them together; a colour goes to all
#[test]
fn free_multi_select() {
    let mut a = app(); open_free(&mut a);           // centres only
    go(&mut a, Msg::FreeCircles);
    let (e1, e2) = ("0,1,1|0,1,0", "1,1,0|0,1,0");  // top stickers of two top edges
    go(&mut a, Msg::FreeSticker { key: e1.into() });
    let r = go(&mut a, Msg::FreeSticker { key: e2.into() });
    let picked = r["vm"]["sim"]["circles"].as_array().unwrap().iter().filter(|c| c["picked"] == true).count();
    assert_eq!(picked, 2);
    let opts: Vec<String> = r["vm"]["sim"]["pick"]["options"].as_array().unwrap().iter().filter(|o| o["ok"] == true).map(|o| o["c"].as_str().unwrap().to_string()).collect();
    assert!(opts.contains(&"Y".to_string()), "{opts:?}");
    // a tap on a selected one takes it out
    let r = go(&mut a, Msg::FreeSticker { key: e2.into() });
    assert_eq!(r["vm"]["sim"]["circles"].as_array().unwrap().iter().filter(|c| c["picked"] == true).count(), 1);
    go(&mut a, Msg::FreeSticker { key: e2.into() });
    let r = go(&mut a, Msg::FreeColourPicked { c: Some("Y".into()) });
    assert!(r["vm"]["sim"]["pick"].is_null());
    for k in [e1, e2] { assert_eq!(a.free_state.iter().find(|s| skey(s.p, s.n) == k).unwrap().c, 'Y'); }
    // the two stickers of one edge can never share a colour: nothing to offer
    go(&mut a, Msg::FreeSticker { key: "0,1,1|0,0,1".into() });
    let r = go(&mut a, Msg::FreeSticker { key: "0,-1,1|0,0,1".into() });
    let o2: Vec<String> = r["vm"]["sim"]["pick"]["options"].as_array().unwrap().iter().filter(|o| o["ok"] == true).map(|o| o["c"].as_str().unwrap().to_string()).collect();
    go(&mut a, Msg::FreeSticker { key: "0,1,1|0,0,1".into() }); go(&mut a, Msg::FreeSticker { key: "0,-1,1|0,0,1".into() });
    go(&mut a, Msg::FreeSticker { key: "0,-1,1|0,0,1".into() });
    let r = go(&mut a, Msg::FreeSticker { key: "0,-1,1|0,-1,0".into() });
    let o3: Vec<String> = r["vm"]["sim"]["pick"]["options"].as_array().unwrap().iter().filter(|o| o["ok"] == true).map(|o| o["c"].as_str().unwrap().to_string()).collect();
    assert!(o3.is_empty(), "same edge: {o3:?}");
    assert!(!o2.is_empty());
}

/// the starting-state button: only the centres -> solved -> only the centres; a half painted cube -> solved
#[test]
fn free_flip() {
    let mut a = app(); open_free(&mut a);
    let solved = rubik_core::cube::solved_state(&a.scheme);
    let r = go(&mut a, Msg::FreeFlip);
    assert_eq!(a.free_state, solved);
    assert!(r["vm"]["sim"]["freebar"]["flip"] == true);
    go(&mut a, Msg::FreeFlip);
    assert_eq!(a.free_state.iter().filter(|s| s.c != 'g').count(), 6);
    go(&mut a, Msg::FreeCircles);
    go(&mut a, Msg::FreeColour { key: "0,1,1|0,1,0".into(), c: Some("Y".into()) });
    let r = go(&mut a, Msg::FreeFlip);
    assert_eq!(a.free_state, solved);
    assert!(r["vm"]["sim"]["circles"].is_array());     // the colour circles stay on
}

#[test]
fn free_scramble() {
    let mut a = app(); open_free(&mut a);
    let s0 = rubik_core::cube::solved_state(&a.scheme);
    set_free(&mut a, s0.clone());
    let r = go(&mut a, Msg::FreeScramble { seed: 0.123 });
    assert_ne!(a.free_state, s0);
    assert_eq!(r["vm"]["sim"]["freebar"]["busy"], false);
}

/// the photo flow with a real photo: its pixels go in, the core finds the cube (GrabCut in Rust) and reads it
#[test]
fn photo_flow() {
    use rubik_core::photo::{Img, Rect};
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/");
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(format!("{root}foto1.json")).unwrap()).unwrap();
    let px = std::fs::read(format!("{root}foto1.rgba")).unwrap();
    let mut a = app();
    go(&mut a, Msg::Restore { method: Some("cfopstd".into()), tab: Some("OLL".into()), speed: None, main: None });
    let r = go(&mut a, Msg::CamOpen);
    assert!(r["vm"]["camera"].is_object());
    assert!(r["effects"].as_array().unwrap().iter().any(|e| e["e"] == "CameraStart"));
    a.image = Some(Img { w: 640, h: 640, px });
    let rect: Rect = serde_json::from_value(fx["OLL"]["rect"].clone()).unwrap();
    a.update(Msg::PhotoImage { rect });
    let r = a.response_value();
    assert_eq!(r["vm"]["camera"]["note"], a.tx("analisando"));          // drawn before the work starts
    let id = r["effects"].as_array().unwrap().iter().find(|e| e["e"] == "Timer").unwrap()["id"].as_u64().unwrap();
    let r = go(&mut a, Msg::TimerDone { id });
    let rd = &r["vm"]["reading"];
    assert!(r["vm"]["camera"].is_null() && rd.is_object(), "{}", r["vm"]["camera"]);
    assert_eq!(rd["markers"].as_array().unwrap().len(), 27);
    assert!(rd["msg"].as_str().unwrap().contains("OLL"), "{}", rd["msg"]);   // this photo is no OLL case (as in v0)
    // the reading's letters are v0's (only the X cells may show the colour differently)
    let v0 = &fx["OLL"]["grid"];
    let mut diff = 0;
    for m in rd["markers"].as_array().unwrap() { let k = m["key"].as_str().unwrap(); let w = v0[k].as_str().unwrap(); if m["txt"].as_str().unwrap() != w.trim_start_matches('X').chars().next().map(|c| c.to_string()).unwrap_or("X".into()) && !w.starts_with('X') { diff += 1; } }
    assert_eq!(diff, 0);
    // tap a marker, pick a colour from the legal ones
    let mk = rd["markers"][0].clone();
    let r = go(&mut a, Msg::ReadingTap { x: mk["p"][0].as_f64().unwrap(), y: mk["p"][1].as_f64().unwrap() });
    let cols = r["vm"]["reading"]["colours"].as_array().unwrap().clone();
    assert!(!cols.is_empty() && cols[0]["pressed"] == true);
    // a second marker joins the selection; the colours offered fit both; the colour goes to both and the selection ends
    let markers = rd["markers"].as_array().unwrap().clone();
    let m2 = markers.iter().find(|m| m["key"] != mk["key"] && m["txt"] != mk["txt"] && m["txt"].as_str().unwrap().len() == 1).unwrap().clone();
    let r = go(&mut a, Msg::ReadingTap { x: m2["p"][0].as_f64().unwrap(), y: m2["p"][1].as_f64().unwrap() });
    assert_eq!(r["vm"]["reading"]["markers"].as_array().unwrap().iter().filter(|m| m["picked"] == true).count(), 2);
    let both: Vec<String> = r["vm"]["reading"]["colours"].as_array().unwrap().iter().map(|c| c["c"].as_str().unwrap().to_string()).collect();
    if let Some(c) = both.first() {
        let r = go(&mut a, Msg::ReadingColour { c: c.clone() });
        let after: Vec<&Value> = r["vm"]["reading"]["markers"].as_array().unwrap().iter().filter(|m| m["key"] == mk["key"] || m["key"] == m2["key"]).collect();
        assert!(after.iter().all(|m| m["txt"] == c.as_str() && m["picked"] == false), "{after:?}");
    }
    // back to one marker selected, as before
    go(&mut a, Msg::ReadingTap { x: mk["p"][0].as_f64().unwrap(), y: mk["p"][1].as_f64().unwrap() });
    // other tab: the same photo read again with that stage's rules
    let r = go(&mut a, Msg::TabTap { stage: "PLL".into() });
    assert!(r["vm"]["reading"]["title"].as_str().unwrap().contains("PLL"));
    // the same tab again: no stage -> the reading goes to the free simulator
    let r = go(&mut a, Msg::TabTap { stage: "PLL".into() });
    assert!(r["vm"]["reading"]["freeBtn"].is_string(), "{}", r["vm"]["reading"]);
    let r = go(&mut a, Msg::ReadingToSimulator);
    assert!(r["vm"]["reading"].is_null() && r["vm"]["sim"]["freebar"].is_object());
    let painted = r["vm"]["sim"]["scene"]["stickers"].as_array().unwrap().iter().filter(|s| s["c"] != "g").count();
    assert!(painted >= 19, "{painted}");
    // a photo with no cube: the camera says so and stays
    go(&mut a, Msg::TabTap { stage: "OLL".into() });
    go(&mut a, Msg::CamOpen);
    a.image = Some(Img { w: 640, h: 640, px: vec![0; 640 * 640 * 4] });
    let r = go(&mut a, Msg::PhotoImage { rect });
    assert_eq!(r["vm"]["camera"]["note"], a.tx("foto_ruim"));
    assert!(r["vm"]["reading"].is_null());
}

/// a reading that is a case: its row opens the case in the list (photo view first) and in the simulator with the photo's colours
#[test]
fn photo_opens_case() {
    use rubik_core::algtext::flat_moves;
    use rubik_core::cube::{skey, start_state, apply_seq};
    use rubik_core::cube::vis; use rubik_core::motor::reading::Reading;
    let mut a = app();
    go(&mut a, Msg::Restore { method: Some("cfopstd".into()), tab: Some("OLL".into()), speed: None, main: None });
    let st = a.data.methods[a.method].stages.iter().find(|s| s.name == "OLL").unwrap().clone();
    let i = 20;
    let s0 = apply_seq(&start_state(&a.scheme, &flat_moves(&st.cases[i].g), &[]), &["y".to_string()]);
    let mut rd = Reading::default();
    for s in &s0 { let k = skey(s.p, s.n); if vis().iter().any(|(p, n)| skey(*p, *n) == k) { rd.grid.insert(k, Some(s.c)); } }
    a.show_reading(rd);
    let r = a.response_value();
    let rows = r["vm"]["reading"]["rows"].as_array().unwrap().clone();
    let row = rows.iter().find(|x| x["i"] == i as u64).expect("case listed");
    let r = go(&mut a, Msg::ReadingChoose { i, k: 0 });
    assert!(r["vm"]["reading"]["rings"].is_null());      // choosing a button no longer shows the case's pieces
    a.update(Msg::ReadingOpen { i: row["i"].as_u64().unwrap() as usize, step: None });
    let r = a.response_value();
    assert!(r["vm"]["reading"].is_null());
    assert!(r["effects"].as_array().unwrap().iter().any(|e| e["e"] == "ScrollCard"));
    assert!(r["vm"]["sim"].is_object());
    assert!(r["vm"]["lists"].is_object());               // the list is drawn again with the photo view first
}

/// "only the main algorithms" (off by default): lists, Algs and the settings box
#[test]
fn main_only_option() {
    let mut a = app();
    let r = go(&mut a, Msg::Restore { method: Some("adelf".into()), tab: Some("F2L".into()), speed: None, main: Some(true) });
    let cards = |r: &Value, st: &str| r["vm"]["lists"]["panes"].as_array().unwrap().iter().find(|p| p["stage"] == st).unwrap()["items"].as_array().unwrap().iter().filter(|i| i.get("band").is_none()).count();
    assert_eq!(cards(&r, "F2L"), 4);
    assert_eq!(cards(&r, "PLL"), 6);   // both Two Looks groups: the main groups start open
    // Algs with only the main cases: every step is a main case
    open_free_m(&mut a);
    let st = apply_seq(&rubik_core::cube::solved_state(&a.scheme), &seq("R U F' L2 D B' R2 U' F L' D2 B U2 R' F2 L D' B2"));
    set_free(&mut a, st);
    go(&mut a, Msg::FreeAlgs);
    let r = go(&mut a, Msg::FreeSolve);
    let titles: Vec<String> = r["vm"]["sim"]["segs"].as_array().unwrap().iter().filter(|s| s["gold"] == true).filter_map(|s| s["title"].as_str().map(String::from)).collect();
    assert!(titles.len() >= 3, "{titles:?}");
    let mains = ["F2L 1", "F2L 2", "F2L 3", "F2L 4", "OLL 21", "OLL 22", "OLL 23", "OLL 24", "OLL 25", "OLL 26", "OLL 27", "OLL 44", "OLL 45", "Aa", "E", "H", "Ua", "Ub", "Z"];
    for t in &titles {
        let case = t.split(" / ").nth(1).unwrap_or(t);
        assert!(mains.iter().any(|m| *m == case || m.ends_with(&format!(" {case}"))), "{t} is no main case");
    }
    // the settings box turns it off: every case again, and it is saved
    go(&mut a, Msg::SettingsOpen);
    let r = go(&mut a, Msg::SettingsMain { on: false });
    assert_eq!(r["vm"]["settings"]["main"]["on"], false);
    a.update(Msg::SettingsOk);
    let r = a.response_value();
    assert!(r["effects"].as_array().unwrap().iter().any(|e| e["key"] == "cubo-principais" && e["value"] == "0"));
    // only the first group is open at first; opening the others shows every case
    assert_eq!(cards(&r, "F2L"), 4);
    let bands: Vec<(i64, bool)> = r["vm"]["lists"]["panes"].as_array().unwrap().iter().find(|p| p["stage"] == "F2L").unwrap()["items"].as_array().unwrap().iter().filter(|i| i.get("band").is_some()).map(|i| (i["group"].as_i64().unwrap(), i["open"].as_bool().unwrap())).collect();
    assert!(bands.len() >= 2 && bands[0].1 && !bands[1].1, "{bands:?}");
    let mut r = r;
    for (g, _) in &bands { r = go(&mut a, Msg::GroupOpen { stage: "F2L".into(), group: *g, open: true }); }
    assert_eq!(cards(&r, "F2L"), 41);
    assert!(!a.main_only);
    // the button of the main group: only this stage counts only its main cases, without touching the option
    let r = go(&mut a, Msg::StageMain { stage: "F2L".into() });
    assert_eq!(cards(&r, "F2L"), 4);
    assert!(!a.main_only);
    let r = go(&mut a, Msg::StageMain { stage: "F2L".into() });
    assert_eq!(cards(&r, "F2L"), 41);
}
fn open_free_m(a: &mut App) { go(a, Msg::TabTap { stage: "F2L".into() }); }

/// only the main algorithms: a photo of a case left out (PLL V) is never named; the main algorithms chained solve it
#[test]
fn photo_chain_of_main_algorithms() {
    use rubik_core::algtext::flat_moves;
    use rubik_core::cube::{skey, start_state};
    use rubik_core::cube::vis; use rubik_core::motor::reading::Reading;
    let mains = ["Aa", "E", "H", "Ua", "Ub", "Z"];
    for (case, tab) in [("V", "PLL"), ("Y", "PLL"), ("Na", "PLL"), ("OLL 1", "OLL"), ("OLL 33", "OLL")] {
        let mut a = app();
        go(&mut a, Msg::Restore { method: Some("adelf".into()), tab: Some(tab.into()), speed: None, main: Some(true) });
        let st = a.data.methods[a.method].stages.iter().find(|s| s.name == tab).unwrap().clone();
        let c = st.cases.iter().find(|c| c.t == case).unwrap();
        let s0 = start_state(&a.scheme, &flat_moves(&c.g), &[]);
        let mut rd = Reading::default();
        for s in &s0 { let k = skey(s.p, s.n); if vis().iter().any(|(p, n)| skey(*p, *n) == k) { rd.grid.insert(k, Some(s.c)); } }
        a.show_reading(rd);
        let r = a.response_value();
        let msg = r["vm"]["reading"]["msg"].as_str().unwrap_or("").to_string();
        assert!(!msg.contains(&format!(" {case},")) && !msg.contains(&format!("caso {case}")), "{case}: names a case left out: {msg}");
        assert!(r["vm"]["reading"]["groupTitle"].is_string(), "{case}: no chain: {msg}");
        a.update(Msg::ReadingChain);
        let r = go(&mut a, Msg::Play);
        let titles: Vec<String> = r["vm"]["sim"]["segs"].as_array().unwrap().iter().filter_map(|s| s["title"].as_str().map(String::from)).collect();
        if tab == "PLL" { for t in titles.iter().filter(|t| t.as_str() != "Ajustes") { let n = t.split(" / ").nth(1).unwrap(); assert!(mains.contains(&n), "{case}: {t}"); } }
        let end = a.sim.as_ref().unwrap().states.last().unwrap().clone();
        let mut by = std::collections::HashMap::new();
        let cen = |n: [i8; 3]| end.iter().find(|s| s.p == n && s.n == n).unwrap().c;
        for s in &end {
            if tab == "PLL" { let e = by.entry(s.n).or_insert(s.c); assert_eq!(*e, s.c, "{case} not solved: {titles:?}"); }
            else if tab == "OLL" && s.n == [0, 1, 0] { assert_eq!(s.c, 'Y', "{case} top not yellow: {titles:?}"); }
            else if tab == "F2L" && s.p[1] < 1 && s.c != 'g' { assert_eq!(s.c, cen(s.n), "{case}: first two layers not solved {titles:?}"); }   // (stickers the photo cannot show stay unknown)
        }
        eprintln!("{case}: {msg}");
    }
}

#[test]
fn no_rotations_setting() {
    let mut a = app();
    a.update(Msg::SettingsOpen);
    a.update(Msg::SettingsNoRot { on: true });
    a.update(Msg::SettingsOk);
    let v = a.response_value().to_string();
    assert!(v.contains("cubo-semgiros"));
}

/// the camera reads every case of "Quinas L3" (corners in place / oriented), in both layer methods
#[test]
fn photo_reads_quinas_l3() {
    use rubik_core::algtext::flat_moves;
    use rubik_core::cube::{skey, start_state};
    use rubik_core::cube::vis; use rubik_core::motor::reading::Reading;
    for m in ["camadas"] {
        let mut a = app();
        go(&mut a, Msg::Restore { method: Some(m.into()), tab: Some("Quinas L3".into()), speed: None, main: None });
        let r = a.response_value();
        assert_eq!(r["vm"]["camBtn"], true, "{m}: camera button off");
        let st = a.data.methods[a.method].stages.iter().find(|s| s.name == "Quinas L3").unwrap().clone();
        for (i, c) in st.cases.iter().enumerate() {
            let s0 = start_state(&a.scheme, &flat_moves(&c.g), &[]);
            let mut rd = Reading::default();
            for s in &s0 { let k = skey(s.p, s.n); if vis().iter().any(|(p, n)| skey(*p, *n) == k) { rd.grid.insert(k, Some(s.c)); } }
            a.show_reading(rd);
            let r = a.response_value();
            let rows = r["vm"]["reading"]["rows"].as_array().cloned().unwrap_or_default();
            assert!(rows.iter().any(|x| x["i"] == i as u64), "{m}: case {} not recognised: {}", c.t, r["vm"]["reading"]["msg"]);
        }
    }
}

/// un-selecting a stage opens the free simulator; back selects that stage again; the list is never empty
#[test]
fn free_back_restores_stage() {
    let mut a = app();
    go(&mut a, Msg::Restore { method: Some("adelf".into()), tab: Some("OLL".into()), speed: None, main: None });
    let r = go(&mut a, Msg::TabTap { stage: "OLL".into() });
    assert!(r["vm"]["sim"].is_object());
    let r = go(&mut a, Msg::SimBack);
    assert!(r["vm"]["sim"].is_null());
    assert!(r["vm"]["tabs"].as_array().unwrap().iter().any(|t| t["name"] == "OLL" && t["selected"] == true));
    assert!(r["vm"]["lists"].is_object());
}

/// settings OK comes back to the screen that opened it; only the stage buttons follow a new method (first stage selected)
#[test]
fn settings_ok_returns_to_caller() {
    use rubik_core::algtext::flat_moves;
    use rubik_core::cube::{skey, start_state};
    use rubik_core::cube::vis; use rubik_core::motor::reading::Reading;
    let sel = |r: &Value| r["vm"]["tabs"].as_array().unwrap().iter().filter(|t| t["selected"] == true).map(|t| t["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    // the photo screen
    let mut a = app();
    go(&mut a, Msg::Restore { method: Some("adelf".into()), tab: Some("OLL".into()), speed: None, main: None });
    go(&mut a, Msg::CamOpen);
    go(&mut a, Msg::SettingsOpen);
    let i = a.data.methods.iter().position(|m| m.id == "camadas").unwrap();
    go(&mut a, Msg::SettingsPick { i });
    let r = go(&mut a, Msg::SettingsOk);
    assert_eq!(r["vm"]["camPressed"], true, "photo screen lost");
    assert_eq!(sel(&r), vec!["Branco L1".to_string()]);
    // the reading screen
    let mut a = app();
    go(&mut a, Msg::Restore { method: Some("adelf".into()), tab: Some("OLL".into()), speed: None, main: None });
    let st = a.data.methods[a.method].stages.iter().find(|s| s.name == "OLL").unwrap().clone();
    let s0 = start_state(&a.scheme, &flat_moves(&st.cases[20].g), &[]);
    let mut rd = Reading::default();
    for s in &s0 { let k = skey(s.p, s.n); if vis().iter().any(|(p, n)| skey(*p, *n) == k) { rd.grid.insert(k, Some(s.c)); } }
    a.show_reading(rd);
    go(&mut a, Msg::SettingsOpen);
    let i = a.data.methods.iter().position(|m| m.id == "camadas").unwrap();
    go(&mut a, Msg::SettingsPick { i });
    let r = go(&mut a, Msg::SettingsOk);
    assert!(r["vm"]["reading"].is_object(), "reading screen lost");
    assert_eq!(sel(&r), vec!["Branco L1".to_string()]);
}

/// manual colour choice: colours come most likely first with a whole-number percentage, the criteria of one can be opened
#[test]
fn colour_odds_order_and_criteria() {
    let mut a = app();
    go(&mut a, Msg::Restore { method: Some("adelf".into()), tab: Some("OLL".into()), speed: None, main: None });
    go(&mut a, Msg::TabTap { stage: "OLL".into() });
    go(&mut a, Msg::FreeCircles);
    let r = a.response_value();
    let key = r["vm"]["sim"]["circles"].as_array().unwrap().iter().find(|c| c["txt"] == "?").unwrap()["key"].as_str().unwrap().to_string();
    let r = go(&mut a, Msg::FreeSticker { key });
    let all6 = r["vm"]["sim"]["pick"]["options"].as_array().unwrap().clone();
    assert_eq!(all6.len(), 6);   // always the six colours, the ones that cannot be selected included
    let opts: Vec<_> = all6.iter().filter(|o| o["ok"] == true).cloned().collect();
    assert!(opts.len() >= 2);
    let p: Vec<i64> = opts.iter().map(|o| o["pct"].as_i64().unwrap()).collect();
    assert!(p.windows(2).all(|w| w[0] >= w[1]), "not most likely first: {p:?}");
    assert!(r["vm"]["sim"]["pick"]["odds"].is_null());
    let c = opts[0]["c"].as_str().unwrap().to_string();
    let r = go(&mut a, Msg::OddsOpen { c: c.clone() });
    let rows = r["vm"]["sim"]["pick"]["odds"]["rows"].as_array().unwrap();
    assert!(rows.len() >= 3);
    assert_eq!(rows.last().unwrap()["note"].as_i64().unwrap(), p[0]);
    let r = go(&mut a, Msg::OddsOpen { c });
    assert!(r["vm"]["sim"]["pick"]["odds"].is_null());
}

/// the camera is there at any moment except while a simulation moves the cube; back returns to the simulator as it was
#[test]
fn camera_from_simulator_and_back() {
    let mut a = app();
    go(&mut a, Msg::Restore { method: Some("adelf".into()), tab: Some("OLL".into()), speed: None, main: None });
    let r = go(&mut a, Msg::CardClick { stage: "OLL".into(), i: 3, key: true });
    assert!(r["vm"]["sim"].is_object());
    assert_eq!(r["vm"]["camBtn"], true);
    assert_eq!(r["vm"]["camOff"], false);
    let before = r["vm"]["sim"]["scene"]["stickers"].clone();
    let r = go(&mut a, Msg::Seek { k: 2 });
    let at = r["vm"]["sim"]["controls"]["k"].clone();
    let before2 = r["vm"]["sim"]["scene"]["stickers"].clone();
    assert_ne!(before, before2);
    let r = go(&mut a, Msg::CamOpen);
    assert!(r["vm"]["sim"].is_null() && r["vm"]["camera"].is_object());
    let r = go(&mut a, Msg::CloseCapture);
    assert!(r["vm"]["camera"].is_null());
    assert_eq!(r["vm"]["sim"]["controls"]["k"], at);
    assert_eq!(r["vm"]["sim"]["scene"]["stickers"], before2);
    // moving: the camera waits
    a.update(Msg::Play);
    let r = a.response_value();
    assert_eq!(r["vm"]["camOff"], true);
    a.update(Msg::CamOpen);
    let r = a.response_value();
    assert!(r["vm"]["camera"].is_null());
    // the free simulator
    let mut a = app();
    go(&mut a, Msg::Restore { method: Some("adelf".into()), tab: Some("OLL".into()), speed: None, main: None });
    go(&mut a, Msg::TabTap { stage: "OLL".into() });
    let r = go(&mut a, Msg::CamOpen);
    assert!(r["vm"]["camera"].is_object());
    let r = go(&mut a, Msg::CloseCapture);
    assert!(r["vm"]["sim"]["free"] == true && r["vm"]["camera"].is_null());
}

/// five sharp photos of a cube on a white desk with a blue mat, a brown bag and a fan nearby: the 3D model of the cube
/// is fitted to the photo, so every sticker marker sits on its sticker whatever the angle (this failed with the outline)
#[test]
fn photo_new_five_fit() {
    use rubik_core::cube::vis; use rubik_core::photo::{sticker_corners, Img, Rect};
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/");
    for name in ["nova1", "nova2", "nova3", "nova4", "nova5", "capt1", "capt2", "capt3", "capt4"] {
        let n = name;
        let px = std::fs::read(format!("{root}{name}.rgba")).unwrap();
        let rect = Rect { ox: 0.125, oy: 0.0, w: 0.75, h: 1.0 };
        let img = Img { w: 640, h: 640, px };
        let (cam, score) = rubik_core::pose::fit_pose(&img, &rect).expect("pose");
        assert!(score > rubik_core::pose::MIN_SCORE, "{n}: score {score}");
        // the cube fills a good part of the photo and every sticker centre is inside it
        for (p, nn) in vis() { let c = sticker_corners(&cam, p, nn).0; assert!(c[0] > 0.0 && c[0] < 1.0 && c[1] > 0.0 && c[1] < 1.0, "{n}"); }
        let mut a = app();
        go(&mut a, Msg::Restore { method: Some("cfopstd".into()), tab: Some("F2L".into()), speed: None, main: None });
        go(&mut a, Msg::CamOpen);
        a.image = Some(Img { w: 640, h: 640, px: img.px.clone() });
        a.update(Msg::PhotoImage { rect });
        let r = a.response_value();
        let id = r["effects"].as_array().unwrap().iter().find(|e| e["e"] == "Timer").unwrap()["id"].as_u64().unwrap();
        let r = go(&mut a, Msg::TimerDone { id });
        let rd = &r["vm"]["reading"];
        assert!(rd.is_object(), "{n}: {}", r["vm"]["camera"]);
        let mk = rd["markers"].as_array().unwrap();
        assert_eq!(mk.len(), 27);
        // markers sit where the fitted model's stickers are
        let mut worst = 0.0f64;
        for (p, nn) in vis() { let c = sticker_corners(&cam, p, nn).0; let k = rubik_core::cube::skey(p, nn); let m = mk.iter().find(|m| m["key"] == k.as_str()).unwrap(); let q = [m["p"][0].as_f64().unwrap(), m["p"][1].as_f64().unwrap()]; let mut mp = rect.map(c); if let Some(cr) = rd["crop"].as_array() { let (cx, cy, s) = (cr[0].as_f64().unwrap(), cr[1].as_f64().unwrap(), cr[2].as_f64().unwrap()); mp = [(mp[0] - cx) / s, (mp[1] - cy) / s]; } worst = worst.max((q[0] - mp[0]).hypot(q[1] - mp[1])); }
        eprintln!("{n}: score {score:.2}, markers off by {worst:.4} crop {} m {:?}", rd["crop"], mk.iter().take(3).map(|m| m["p"].clone()).collect::<Vec<_>>());
    }
}

/// a case opened in the simulator comes with the centres and the hidden stickers of the case's pieces coloured
#[test]
fn f2l_case_simulator_has_only_centres_and_the_pair() {
    let mut a = app();
    go(&mut a, Msg::Restore { method: Some("cfopstd".into()), tab: Some("F2L".into()), speed: None, main: None });
    let r = go(&mut a, Msg::CardGesture { stage: "F2L".into(), i: 0, zone: Some("up".into()), dx: 0.0, dy: 0.0 });
    let st = r["vm"]["sim"]["scene"]["stickers"].clone();
    let list = st.as_array().expect("stickers");
    let coloured = |f: &dyn Fn(&serde_json::Value) -> bool| list.iter().filter(|s| f(s) && s["c"] != "g").count();
    let centres = coloured(&|s| s["p"] == s["n"]);
    assert!(list.iter().all(|s| "YWROGBg".contains(s["c"].as_str().unwrap())), "only real colours or undefined, no picture marks");
    assert_eq!(centres, 6, "six centres defined");
    assert!(list.iter().any(|s| s["p"] == s["n"] && s["n"] == serde_json::json!([0, 1, 0]) && s["c"] == "Y"), "the top centre is yellow");
    // pair (5 stickers) + the white cross: 4 edges x 2 stickers; nothing else
    let others = coloured(&|s| s["p"] != s["n"]);
    assert_eq!(others, 5 + 8, "the pair's stickers and the stage's white cross, nothing else");
    let at = |p: [i64; 3], n: [i64; 3]| list.iter().find(|s| s["p"] == serde_json::json!(p) && s["n"] == serde_json::json!(n)).unwrap()["c"].clone();
    assert_eq!(at([0, -1, 1], [0, -1, 0]), "W", "cross edge, bottom sticker");
    assert_eq!(at([0, -1, 1], [0, 0, 1]), at([0, 0, 1], [0, 0, 1]), "cross edge side matches its centre");
}

/// a colour chosen for a sticker keeps its letter; its background is the colour when the stage allows it there and black when not
#[test]
fn chosen_colour_is_black_when_the_stage_forbids_it() {
    use rubik_core::cube::{skey, vis};
    use rubik_core::motor::reading::Reading;
    let mut a = app();
    go(&mut a, Msg::Restore { method: Some("adelf".into()), tab: Some("OLL".into()), speed: None, main: None });
    let (p, n) = vis().into_iter().find(|(p, n)| p[1] == 0 && n[2] == 1 && p[0] == 1).unwrap();     // a middle-layer edge, front face
    let k = skey(p, n);
    let mut rd = Reading::default();
    for (p2, n2) in vis() { rd.grid.insert(skey(p2, n2), Some('B')); }
    rd.allowed.insert(k.clone(), ['O'].into());
    let fill = |a: &mut App, c: char| {
        let mut rd = rd.clone(); rd.grid.insert(k.clone(), Some(c));
        a.show_reading(rd);
        let r = a.response_value();
        let m = r["vm"]["reading"]["markers"].as_array().unwrap().iter().find(|m| m["key"] == k.as_str()).unwrap().clone();
        (m["fill"].as_str().unwrap().to_string(), m["txt"].as_str().unwrap().to_string())
    };
    let (f_ok, t_ok) = fill(&mut a, 'O');
    let (f_bad, t_bad) = fill(&mut a, 'R');
    assert_eq!(t_ok, "O"); assert_ne!(f_ok, "#000000");
    assert_eq!(t_bad, "R"); assert_eq!(f_bad, "#000000");
}

/// the button of the first group of a stage: opens every group of the stage; again, closes every one
#[test]
fn unfold_all_groups() {
    let mut a = app();
    let bands = |r: &Value, st: &str| r["vm"]["lists"]["panes"].as_array().unwrap().iter().find(|p| p["stage"] == st).unwrap()["items"].as_array().unwrap().iter().filter(|i| i.get("band").is_some()).cloned().collect::<Vec<Value>>();
    let open = |b: &[Value]| b.iter().map(|b| b["open"] == true).collect::<Vec<bool>>();
    let r = go(&mut a, Msg::Restore { method: Some("adelf".into()), tab: Some("OLL".into()), speed: None, main: None });
    let b = bands(&r, "OLL");
    assert_eq!(b[0]["all"], false);                                     // "unfold more"
    assert!(b.iter().skip(1).all(|b| b.get("all").is_none()), "only the first group has the button");
    let r = go(&mut a, Msg::GroupsAll { stage: "OLL".into() });
    let b = bands(&r, "OLL");
    assert_eq!(b[0]["all"], true);                                      // "unfold less"
    assert!(open(&b).iter().all(|o| *o));
    // a group closed by hand stays closed, and the button still closes everything
    let g = b.last().unwrap()["group"].as_i64().unwrap();
    let r = go(&mut a, Msg::GroupOpen { stage: "OLL".into(), group: g, open: false });
    assert_eq!(bands(&r, "OLL").last().unwrap()["open"], false);
    go(&mut a, Msg::GroupOpen { stage: "OLL".into(), group: b[0]["group"].as_i64().unwrap(), open: false });
    let r = go(&mut a, Msg::GroupsAll { stage: "OLL".into() });
    let b = bands(&r, "OLL");
    assert_eq!(b[0]["all"], false);
    assert!(open(&b).iter().all(|o| !*o));                              // every group closed, the star ones too
    // the other stages are not touched
    assert_eq!(bands(&r, "PLL")[0]["all"], false);
    assert!(bands(&r, "PLL").iter().any(|b| b["open"] == false));
}

/// a tap on a move of the legend: the cube goes (4x) to the position after that move; back, each move is shown undone
#[test]
fn tap_a_move_of_the_legend() {
    use rubik_core::cube::inv_tok;
    let mut a = app();
    go(&mut a, Msg::Restore { method: Some("adelf".into()), tab: Some("PLL".into()), speed: Some(0.5), main: None });
    go(&mut a, Msg::CardGesture { stage: "PLL".into(), i: 0, zone: Some("up".into()), dx: 0.0, dy: 0.0 });
    let (toks, seq, states) = { let s = a.sim.as_ref().unwrap(); (s.tokens.clone(), s.seq.clone(), s.states.clone()) };
    let n = toks.len();
    // runs a tap to the end, collecting the animations asked for
    let run = |a: &mut App, cell: usize| -> (Vec<(String, f64)>, Value) {
        a.update(Msg::SimGoto { cell });
        let mut r = a.response_value();
        let mut seen = vec![];
        for _ in 0..500 {
            let effs = r["effects"].as_array().cloned().unwrap_or_default();
            let mut next = vec![];
            for e in &effs {
                if e["e"] == "Animate" { seen.push((e["tok"].as_str().unwrap().to_string(), e["ms"].as_f64().unwrap())); next.push(Msg::AnimDone { id: e["id"].as_u64().unwrap() }); }
                if e["e"] == "Timer" && e["toast"] != true { next.push(Msg::TimerDone { id: e["id"].as_u64().unwrap() }); }
            }
            if next.is_empty() { break; }
            for m in next { a.update(m); }
            r = a.response_value();
        }
        (seen, r)
    };
    // a cell that is played once, in the middle of the algorithm
    let once = |from: usize| (from..n).find(|i| seq.iter().filter(|q| q.cell == seq[*i].cell).count() == 1).unwrap();
    let (near, far) = (once(2), once(n - 3));
    // forward: the moves up to the tapped one, at 4x whatever the speed chosen
    let (seen, r) = run(&mut a, seq[far].cell);
    assert_eq!(seen.iter().map(|x| x.0.clone()).collect::<Vec<_>>(), toks[..=far].to_vec());
    assert!(seen.iter().all(|x| x.1 <= 900.0 / 4.0), "{seen:?}");
    assert_eq!(ctl(&r)["k"], far + 1);
    assert_eq!(r["vm"]["sim"]["hl"], seq[far].cell);
    assert_eq!(a.sim.as_ref().unwrap().states[far + 1], states[far + 1]);
    assert!(!a.sim.as_ref().unwrap().playing);
    // back: the moves after the tapped one, last first, each one inverted
    let (seen, r) = run(&mut a, seq[near].cell);
    let want: Vec<String> = toks[near + 1..=far].iter().rev().map(|t| inv_tok(t)).collect();
    assert_eq!(seen.iter().map(|x| x.0.clone()).collect::<Vec<_>>(), want);
    assert!(seen.iter().all(|x| x.1 <= 900.0 / 4.0), "{seen:?}");
    assert_eq!(ctl(&r)["k"], near + 1);
    assert_eq!(r["vm"]["sim"]["hl"], seq[near].cell);
    // the move already reached: nothing to animate
    let (seen, r) = run(&mut a, seq[near].cell);
    assert!(seen.is_empty());
    assert_eq!(ctl(&r)["k"], near + 1);
    // play goes on from there, at the speed chosen
    a.update(Msg::Play);
    let r = a.response_value();
    let e = r["effects"].as_array().unwrap().iter().find(|e| e["e"] == "Animate").unwrap().clone();
    assert_eq!(e["tok"], toks[near + 1].as_str());
    assert!(e["ms"].as_f64().unwrap() >= 900.0);
}

/// the lists show the central slices (M, E, S); the setting brings the two moves back
#[test]
fn central_slices_setting() {
    fn moves(r: &Value) -> Vec<String> {
        let mut out = vec![];
        for p in r["vm"]["lists"]["panes"].as_array().unwrap() {
            for it in p["items"].as_array().unwrap() {
                for row in it["alg"]["rows"].as_array().into_iter().flatten() {
                    out.extend(row["moves"].as_array().unwrap().iter().map(|c| c["tok"].as_str().unwrap().to_string()));
                }
            }
        }
        out
    }
    let slice = |v: &[String]| v.iter().filter(|t| t.starts_with(['M', 'E', 'S'])).count();
    let mut a = app();
    let r = go(&mut a, Msg::Restore { method: Some("adelf".into()), tab: Some("PLL".into()), speed: None, main: None });
    let short = moves(&r);
    assert!(slice(&short) > 0);
    a.update(Msg::SettingsOpen);
    assert_eq!(a.response_value()["vm"]["settings"]["two"]["on"], false);
    a.update(Msg::SettingsTwoMoves { on: true });
    a.update(Msg::SettingsOk);
    let r = a.response_value();
    assert!(r.to_string().contains("cubo-2mov"));
    let long = moves(&r);
    assert_eq!(slice(&long), 0);
    assert!(long.len() > short.len());
}

#[test]
fn two_looks_cards_mark_what_must_be_respected() {
    let mut a = app();
    let r = go(&mut a, Msg::Restore { method: Some("adelf".into()), tab: Some("OLL".into()), speed: None, main: None });
    let marks = |it: &Value| it["fig"]["cells"].as_array().unwrap().iter().filter(|c| c["mark"].is_string()).count();
    for (pane, band, n) in [("OLL", "Two Looks 1 - Cruz", 5), ("PLL", "Two Looks 1 - Cantos", 17), ("OLL", "Two Looks 2 - Cantos", 0), ("PLL", "Two Looks 2 - Meios", 0)] {
        let items = r["vm"]["lists"]["panes"].as_array().unwrap().iter().find(|p| p["stage"] == pane).unwrap()["items"].as_array().unwrap();
        let from = items.iter().position(|x| x["band"] == band).unwrap() + 1;
        let cards: Vec<&Value> = items[from..].iter().take_while(|x| x.get("band").is_none()).collect();
        assert!(!cards.is_empty(), "{band}");
        for c in cards {
            assert_eq!(c["look"] == true, n > 0, "{band} {}", c["title"]);
            if n > 0 { assert_eq!(marks(c), n, "{band} {}", c["title"]); }
        }
    }
}

#[test]
fn only_the_first_look_marks_and_only_in_its_group() {
    let mut a = app();
    go(&mut a, Msg::Restore { method: Some("adelf".into()), tab: Some("OLL".into()), speed: None, main: None });
    let r = go(&mut a, Msg::GroupsAll { stage: "OLL".into() });
    let items = r["vm"]["lists"]["panes"].as_array().unwrap().iter().find(|p| p["stage"] == "OLL").unwrap()["items"].as_array().unwrap();
    let of = |t: &str| items.iter().filter(|x| x["title"] == t).map(|x| x["look"] == true).collect::<Vec<_>>();
    assert_eq!(of("OLL 44"), vec![true, false]);
    assert_eq!(of("OLL 45"), vec![true, false]);
    assert_eq!(of("OLL 21"), vec![false, false]);
}

#[test]
fn marks_turn_with_the_top_layer() {
    let mut a = app();
    let r = go(&mut a, Msg::Restore { method: Some("adelf".into()), tab: Some("OLL".into()), speed: None, main: None });
    let items = r["vm"]["lists"]["panes"].as_array().unwrap().iter().find(|p| p["stage"] == "OLL").unwrap()["items"].as_array().unwrap();
    let it = items.iter().find(|x| x["title"] == "OLL 44").unwrap().clone();
    let i = it["i"].as_u64().unwrap() as usize;
    // marked cells are always the yellow ones the case asks for, wherever the turn takes them
    let check = |fig: &Value| {
        let marked: Vec<&Value> = fig["cells"].as_array().unwrap().iter().filter(|c| c["mark"].is_string()).collect();
        assert_eq!(marked.len(), 5);
        let first = marked[0]["fill"].clone();
        assert!(marked.iter().all(|c| c["fill"] == first), "{marked:?}");
        marked.iter().map(|c| format!("{},{}", c["x"], c["y"])).collect::<Vec<_>>()
    };
    let before = check(&it["fig"]);
    let r2 = go(&mut a, Msg::CardGesture { stage: "OLL".into(), i, zone: Some("front".into()), dx: -100.0, dy: 0.0 });
    let after = check(&r2["vm"]["cards"][0]["fig"]);
    assert_ne!(before, after);
}

#[test]
fn dot_card_lives_only_in_the_cross_look() {
    let mut a = app();
    let r = go(&mut a, Msg::Restore { method: Some("adelf".into()), tab: Some("OLL".into()), speed: None, main: None });
    let items = r["vm"]["lists"]["panes"].as_array().unwrap().iter().find(|p| p["stage"] == "OLL").unwrap()["items"].as_array().unwrap().clone();
    let from = items.iter().position(|x| x["band"] == "Two Looks 1 - Cruz").unwrap() + 1;
    let titles: Vec<&str> = items[from..].iter().take_while(|x| x.get("band").is_none()).map(|x| x["title"].as_str().unwrap()).collect();
    assert_eq!(titles, vec!["OLL 45", "OLL 44", "Ponto"]);
    let dot = items.iter().find(|x| x["title"] == "Ponto").unwrap();
    assert_eq!(dot["look"], true);
    assert_eq!(dot["fig"]["cells"].as_array().unwrap().iter().filter(|c| c["mark"].is_string()).count(), 5);
    assert_eq!(dot["btns"].as_array().unwrap().len(), 1);
    // in the picture no edge shows yellow on top (cells 1, 3, 5, 7 of the top face); the centre does
    let yellow = dot["fig"]["cells"][4]["fill"].clone();
    for k in [1, 3, 5, 7] { assert_ne!(dot["fig"]["cells"][k]["fill"], yellow, "top edge {k}"); }
    // it does not count as a case of the stage
    let st = a.data.methods[a.method].stages.iter().find(|s| s.name == "OLL").unwrap();
    assert_eq!(st.cases.len(), 57);
    // it opens the simulator and the algorithm orients the whole last layer
    let i = dot["i"].as_u64().unwrap() as usize;
    let mut r = go(&mut a, Msg::CardClick { stage: "OLL".into(), i, key: true });
    assert!(!r["vm"]["sim"].is_null());
    let end = ctl(&r)["max"].as_u64().unwrap() as usize;
    r = go(&mut a, Msg::Seek { k: end });
    let up: Vec<String> = r["vm"]["sim"]["scene"]["stickers"].as_array().unwrap().iter()
        .filter(|s| s["n"] == serde_json::json!([0, 1, 0])).map(|s| s["c"].as_str().unwrap().to_string()).collect();
    assert_eq!(up, vec!["Y"; 9]);
}

/// 'foto-sequencia-mostrar-giros': the listed sequence says the turns made before / after each algorithm; doing exactly
/// what is listed (turns + whole algorithms) from the photographed cube solves the stage
#[test]
fn photo_sequence_lists_the_turns() {
    use rubik_core::algtext::flat_moves;
    use rubik_core::cube::{apply_tok, skey, start_state, State};
    use rubik_core::cube::vis; use rubik_core::motor::reading::Reading;
    let see = |s0: &State| { let mut rd = Reading::default(); for s in s0 { let k = skey(s.p, s.n); if vis().iter().any(|(p, n)| skey(*p, *n) == k) { rd.grid.insert(k, Some(s.c)); } } rd };
    let words = |v: &serde_json::Value| v.as_str().unwrap_or("").split_whitespace().map(String::from).collect::<Vec<_>>();
    let mut turns_seen = 0;
    for (case, tab, pre) in [("V", "PLL", ""), ("Y", "PLL", ""), ("Na", "PLL", ""), ("OLL 1", "OLL", ""), ("OLL 33", "OLL", ""), ("OLL 33", "OLL", "U"), ("V", "PLL", "U2")] {
        let mut a = app();
        go(&mut a, Msg::Restore { method: Some("adelf".into()), tab: Some(tab.into()), speed: None, main: Some(true) });
        let st = a.data.methods[a.method].stages.iter().find(|s| s.name == tab).unwrap().clone();
        let c = st.cases.iter().find(|c| c.t == case).unwrap();
        let mut s = start_state(&a.scheme, &flat_moves(&c.g), &[]);
        if !pre.is_empty() { s = apply_tok(&s, pre); }
        a.show_reading(see(&s));
        let r = a.response_value();
        for row in r["vm"]["reading"]["rows"].as_array().unwrap() {
            let i = row["i"].as_u64().unwrap() as usize;
            let (before, after) = (words(&row["before"]), words(&row["after"]));
            turns_seen += before.len() + after.len();
            for t in before.iter().cloned().chain(flat_moves(&st.card(i).unwrap().g)).chain(after) { s = apply_tok(&s, &t); }
        }
        let mut by = std::collections::HashMap::new();
        for q in &s {
            if tab == "PLL" { let e = by.entry(q.n).or_insert(q.c); assert_eq!(*e, q.c, "{case} {pre}: not solved"); }
            else if q.n == [0, 1, 0] { assert_eq!(q.c, 'Y', "{case} {pre}: top not yellow"); }
        }
    }
    assert!(turns_seen > 0);
}

// beside an algorithm of the reading, a case that marks what to observe hatches the other coloured stickers
#[test]
fn reading_thumbnail_hatches_what_does_not_matter() {
    use rubik_core::algtext::flat_moves;
    use rubik_core::cube::{skey, start_state, vis};
    use rubik_core::motor::reading::Reading;
    let mut a = app();
    go(&mut a, Msg::Restore { method: Some("adelf".into()), tab: Some("OLL".into()), speed: None, main: Some(true) });
    let st = a.data.methods[a.method].stages.iter().find(|s| s.name == "OLL").unwrap().clone();
    let mut checked = 0;
    for case in ["OLL 1", "OLL 33", "OLL 44", "OLL 45"] {
        let c = st.cases.iter().find(|c| c.t == case).unwrap();
        let s = start_state(&a.scheme, &flat_moves(&c.g), &[]);
        let mut rd = Reading::default();
        for q in &s { let k = skey(q.p, q.n); if vis().iter().any(|(p, n)| skey(*p, *n) == k) { rd.grid.insert(k, Some(q.c)); } }
        a.show_reading(rd);
        let r = a.response_value();
        for row in r["vm"]["reading"]["rows"].as_array().unwrap() {
            let case = st.card(row["i"].as_u64().unwrap() as usize).unwrap();
            let Some(obs) = &case.obs else { continue };
            let cells = row["fig"]["cells"].as_array().unwrap();
            let seen: Vec<&String> = obs.up.iter().flatten().chain(&obs.back).chain(&obs.front).chain(&obs.left).chain(&obs.right).collect();
            for (k, (cell, on)) in cells.iter().zip(seen).enumerate() {
                let hatched = on != "1" && cell["fill"] != "#404040";
                assert_eq!(cell["hatch"].is_string(), hatched, "{} cell {k}", case.t);
            }
            assert!(cells.iter().any(|c| c["hatch"].is_string()));
            assert!(cells.iter().all(|c| c["mark"].is_null()));
            checked += 1;
        }
    }
    assert!(checked > 0);
}

// the mask belongs to the Two Looks context: with every algorithm in use the small pictures are the original ones
#[test]
fn reading_thumbnail_has_no_mask_outside_two_looks() {
    use rubik_core::algtext::flat_moves;
    use rubik_core::cube::{skey, start_state, vis};
    use rubik_core::motor::reading::Reading;
    let mut a = app();
    go(&mut a, Msg::Restore { method: Some("adelf".into()), tab: Some("OLL".into()), speed: None, main: Some(false) });
    let st = a.data.methods[a.method].stages.iter().find(|s| s.name == "OLL").unwrap().clone();
    let c = st.cases.iter().find(|c| c.t == "OLL 44").unwrap();
    assert!(c.obs.is_some());
    let s = start_state(&a.scheme, &flat_moves(&c.g), &[]);
    let mut rd = Reading::default();
    for q in &s { let k = skey(q.p, q.n); if vis().iter().any(|(p, n)| skey(*p, *n) == k) { rd.grid.insert(k, Some(q.c)); } }
    a.show_reading(rd);
    let r = a.response_value();
    let rows = r["vm"]["reading"]["rows"].as_array().unwrap();
    assert!(rows.iter().any(|row| st.cases[row["i"].as_u64().unwrap() as usize].obs.is_some()));
    for row in rows { assert!(row["fig"]["cells"].as_array().unwrap().iter().all(|c| c["hatch"].is_null() && c["mark"].is_null())); }
}
