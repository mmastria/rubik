//! Photo reading against v0 on real photos (fixtures made by tests/extract_v0_photo.js): same camera, same colours
//! per stage (X where the stage forbids what the photo shows). Small platform differences are reported, not failed.
use rubik_core::cube::scheme6;
use rubik_core::data::{Data, Rules};
use rubik_core::photo::*;
use rubik_core::cube::vis;
use rubik_core::motor::reading::*;
use serde_json::Value;

fn run(name: &str) -> usize {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    let d = Data::parse(&std::fs::read_to_string(format!("{root}data/data.json")).unwrap()).unwrap();
    let rules = Rules::for_method(&d, &d.methods[d.default_method()]);
    let sch = Scheme { s: scheme6(&d) };
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(format!("{root}tests/fixtures/{name}.json")).unwrap()).unwrap();
    let img = Img { w: 640, h: 640, px: std::fs::read(format!("{root}tests/fixtures/{name}.rgba")).unwrap() };
    let f0 = &fx["null"];
    let rect: Rect = serde_json::from_value(f0["rect"].clone()).unwrap();
    let hull: Vec<P2> = f0["hull"].as_array().unwrap().iter().map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()]).collect();
    let cam = fit_from_hull(&hull, &img, &rect, grabcut_seed(&img, &rect).as_deref().map(|s| (s, 240))).expect("camera");
    let pc: Vec<f64> = f0["pcam"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
    // the sticker centres land where v0 put them (within 0.5% of the picture)
    let mut worst = 0.0f64;
    for (p, n) in vis() { let a = sticker_corners(&cam, p, n).0; let b = sticker_corners(&pc.clone().try_into().unwrap(), p, n).0; worst = worst.max((a[0] - b[0]).hypot(a[1] - b[1])); }
    assert!(worst < 0.005, "{name}: sticker centres moved {worst}");
    let mut diffs = 0;
    for stage in ["null", "F2L", "OLL", "PLL"] {
        let sr = StageRules { rules: &rules, stage: if stage == "null" { None } else { Some(stage) } };
        let rd = sample_grid(&img, &cam, &rect, &sr, &sch);
        let want = fx[stage]["grid"].as_object().unwrap();
        let mut line = vec![];
        for (k, w) in want {
            let got = match rd.viol.get(k) { Some(v) => format!("X{}", v.photo.map(|c| c.to_string()).unwrap_or_default()), None => rd.get(k).map(|c| c.to_string()).unwrap_or("?".into()) };
            // the letter in an X is the reading without a stage (checked by x_letters_follow_free_reading), not v0's
            if &got != w.as_str().unwrap() && !(got.starts_with('X') && w.as_str().unwrap().starts_with('X')) { diffs += 1; line.push(format!("{k}: v0 {} v1 {got}", w.as_str().unwrap())); }
        }
        eprintln!("{name} {stage}: {} diferenças {:?}", line.len(), line);
    }
    diffs
}

#[test]
fn photos_like_v0() {
    let a = run("foto1");
    let b = run("foto2");
    // v0 marked a conflict wherever the photo leaned to red where the stage says orange; v1 lets the stage's rule settle it
    // when the photo leans by less than RULE_PEN (foto2: 3 such stickers in OLL, 4 in PLL), so a few more than the 4 that
    // were platform differences; stickers the rule and the photo leave too close to call (DECIDE_GAP) are now doubts (?)
    assert!(a + b <= 12, "too many differences from v0: {}", a + b);
}

/// every case of every stage with photo reading is recognised from the cube it describes (as a photo would read it)
#[test]
fn every_case_is_recognised() {
    use rubik_core::algtext::flat_moves;
    use rubik_core::cube::{skey, start_state};
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    let d = Data::parse(&std::fs::read_to_string(format!("{root}data/data.json")).unwrap()).unwrap();
    let sch = Scheme { s: scheme6(&d) };
    let tx = |k: &str, v: &[(&str, String)]| d.tx(k, v);
    let name = |c: char| c.to_string();
    let mut missed = vec![]; let mut n = 0;
    for m in &d.methods {
        let rules = Rules::for_method(&d, m);
        for st in &m.stages {
            let sr = StageRules { rules: &rules, stage: Some(&st.name) };
            if !["foto-reconhecer-par-do-slot", "foto-reconhecer-permutacao", "foto-reconhecer-orientacao"].iter().any(|r| sr.has(r)) { continue; }
            for (i, c) in st.cases.iter().enumerate() {
                let s0 = start_state(&sch.s, &flat_moves(&c.g), &[]);
                let mut rd = Reading::default();
                for s in &s0 { let k = skey(s.p, s.n); if vis().iter().any(|(p, nn)| skey(*p, *nn) == k) { rd.grid.insert(k, Some(s.c)); } }
                match recognize(&rd, &sr, &st.cases, &sch, &tx, &name) {
                    Recog::Matches { list, .. } if list.iter().any(|x| x.idx == i || st.cases[x.idx].g == c.g) => {}
                    _ => missed.push(format!("{} {} {}", m.id, st.name, c.t)),
                }
                n += 1;
            }
        }
    }
    eprintln!("{n} casos, {} não reconhecidos: {:?}", missed.len(), missed);
    assert!(missed.is_empty());
}

/// GrabCut in Rust (no OpenCV): the outline it finds on the real photos is OpenCV's (area overlap), and the reading
/// made from it is v0's
fn rust_grabcut(name: &str) -> (f64, [usize; 2]) {
    use rubik_core::grabcut::{cube_hull, shrink};
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    let d = Data::parse(&std::fs::read_to_string(format!("{root}data/data.json")).unwrap()).unwrap();
    let rules = Rules::for_method(&d, &d.methods[d.default_method()]);
    let sch = Scheme { s: scheme6(&d) };
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(format!("{root}tests/fixtures/{name}.json")).unwrap()).unwrap();
    let img = Img { w: 640, h: 640, px: std::fs::read(format!("{root}tests/fixtures/{name}.rgba")).unwrap() };
    let rect: Rect = serde_json::from_value(fx["null"]["rect"].clone()).unwrap();
    let cv: Vec<P2> = serde_json::from_value(fx["null"]["hull"].clone()).unwrap();
    let t0 = std::time::Instant::now();
    let seed = grabcut_seed(&img, &rect).expect("seed");
    let h = cube_hull(&shrink(&img.px, 640, 640, 240), 240, &seed).expect("hull");
    eprintln!("{name}: GrabCut {:?}, {} pontos", t0.elapsed(), h.len());
    let inside = |p: &[P2], x: f64, y: f64| { let mut c = false; let n = p.len(); for i in 0..n { let (a, b) = (p[i], p[(i + n - 1) % n]); if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] { c = !c; } } c };
    let (mut both, mut any) = (0, 0);
    for y in 0..400 { for x in 0..400 { let (xf, yf) = ((x as f64 + 0.5) / 400.0, (y as f64 + 0.5) / 400.0); let (a, b) = (inside(&h, xf, yf), inside(&cv, xf, yf)); if a && b { both += 1; } if a || b { any += 1; } } }
    let iou = both as f64 / any as f64;
    let cam = fit_from_hull(&h, &img, &rect, Some((&seed, 240))).expect("camera");
    let mut diffs = [0usize; 2];
    for stage in ["null", "F2L", "OLL", "PLL"] {
        let sr = StageRules { rules: &rules, stage: if stage == "null" { None } else { Some(stage) } };
        let rd = sample_grid(&img, &cam, &rect, &sr, &sch);
        for (k, w) in fx[stage]["grid"].as_object().unwrap() {
            let w = w.as_str().unwrap();
            let got = match rd.viol.get(k) { Some(v) => format!("X{}", v.photo.map(|c| c.to_string()).unwrap_or_default()), None => rd.get(k).map(|c| c.to_string()).unwrap_or("?".into()) };
            if got != w && !(w.starts_with('X') && got.starts_with('X')) { diffs[(stage != "null") as usize] += 1; eprintln!("  {stage} {k}: v0 {w} v1 {got}"); }
        }
    }
    eprintln!("{name}: sobreposição com o OpenCV {iou:.3}; cores diferentes do v0: sem etapa {}, com etapa {}", diffs[0], diffs[1]);
    (iou, diffs)
}

#[test]
fn grabcut_like_opencv() {
    // foto1/foto2: photos of scrambled cubes; foto3: an OLL case; foto4: a photo v0 already reads badly
    for name in ["foto1", "foto2", "foto3", "foto4"] {
        let (iou, diffs) = rust_grabcut(name);
        assert!(iou > if name == "foto4" { 0.9 } else { 0.99 }, "{name}: outline overlap {iou}");
        // the outline may move a pixel: a sticker near the edge can turn '?' (or an X move) — a few at most
        if name != "foto4" { assert!(diffs[0] + diffs[1] <= 12, "{name}: {diffs:?} colours differ from v0"); }
    }
}

/// foto5: a cube on a pink cutting mat. The mask leaks into the mat next to the red face (OpenCV's did too, and v0 read
/// it wrong): the runaway corner of the hexagon is put back from the opposite sides, and the dark olive green of the
/// shaded face is read as green, not yellow. The OLL tab recognises the case (checked by eye: OLL 35).
#[test]
fn cube_on_pink_mat() {
    use rubik_core::grabcut::{cube_hull, shrink};
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    let d = Data::parse(&std::fs::read_to_string(format!("{root}data/data.json")).unwrap()).unwrap();
    let m = &d.methods[d.default_method()];
    let rules = Rules::for_method(&d, m);
    let sch = Scheme { s: scheme6(&d) };
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(format!("{root}tests/fixtures/foto5.json")).unwrap()).unwrap();
    let img = Img { w: 640, h: 640, px: std::fs::read(format!("{root}tests/fixtures/foto5.rgba")).unwrap() };
    let rect: Rect = serde_json::from_value(fx["null"]["rect"].clone()).unwrap();
    let seed = grabcut_seed(&img, &rect).expect("seed");
    let h = cube_hull(&shrink(&img.px, 640, 640, 240), 240, &seed).expect("hull");
    let cam = fit_from_hull(&h, &img, &rect, Some((&seed, 240))).expect("camera");
    let tx = |k: &str, v: &[(&str, String)]| d.tx(k, v);
    let name = |c: char| c.to_string();
    let st = m.stages.iter().find(|s| s.name == "OLL").unwrap();
    let sr = StageRules { rules: &rules, stage: Some("OLL") };
    let rd = sample_grid(&img, &cam, &rect, &sr, &sch);
    match recognize(&rd, &sr, &st.cases, &sch, &tx, &name) {
        Recog::Matches { list, .. } => assert!(list.iter().any(|x| x.name == "OLL 35"), "{:?}", list.iter().map(|x| &x.name).collect::<Vec<_>>()),
        _ => panic!("OLL not recognised"),
    }
    let free = sample_grid(&img, &cam, &rect, &StageRules { rules: &rules, stage: None }, &sch);
    let unknown = vis().iter().filter(|(p, n)| free.get(&rubik_core::cube::skey(*p, *n)).is_none()).count();
    assert!(unknown <= 3, "{unknown} stickers without a colour");
}

/// a cell keeps its letter between tabs: an X (a colour the stage does not allow there) shows the colour the reading
/// without a stage shows for that cell; it never turns into the colour the stage wants
#[test]
fn x_letters_follow_free_reading() {
    use rubik_core::grabcut::{cube_hull, shrink};
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    let d = Data::parse(&std::fs::read_to_string(format!("{root}data/data.json")).unwrap()).unwrap();
    let rules = Rules::for_method(&d, &d.methods[d.default_method()]);
    let sch = Scheme { s: scheme6(&d) };
    let mut checked = 0;
    for name in ["foto1", "foto2", "foto3", "foto5"] {
        let fx: Value = serde_json::from_str(&std::fs::read_to_string(format!("{root}tests/fixtures/{name}.json")).unwrap()).unwrap();
        let img = Img { w: 640, h: 640, px: std::fs::read(format!("{root}tests/fixtures/{name}.rgba")).unwrap() };
        let rect: Rect = serde_json::from_value(fx["null"]["rect"].clone()).unwrap();
        let seed = grabcut_seed(&img, &rect).unwrap();
        let h = cube_hull(&shrink(&img.px, 640, 640, 240), 240, &seed).unwrap();
        let cam = fit_from_hull(&h, &img, &rect, Some((&seed, 240))).unwrap();
        let free = sample_grid(&img, &cam, &rect, &StageRules { rules: &rules, stage: None }, &sch);
        for stage in ["F2L", "OLL", "PLL"] {
            let rd = sample_grid(&img, &cam, &rect, &StageRules { rules: &rules, stage: Some(stage) }, &sch);
            for (k, v) in &rd.viol {
                if let Some(f) = free.get(k) { assert_eq!(v.photo, Some(f), "{name} {stage} {k}"); checked += 1; }
                // an X never shows the colour the stage wants there
                if let (Some(p), Some(allowed)) = (v.photo, rd.allowed.get(k)) { assert!(!allowed.contains(&p), "{name} {stage} {k}: X with an allowed colour {p}"); }
            }
        }
    }
    assert!(checked > 10);
}

/// white on top in F2L (top centre not the top colour, side centres swapped): the centres and the bottom-row edges that
/// break the stage are marked (black circle with the letter read), the photo is not refused and nothing else limits it
#[test]
fn f2l_with_wrong_centres_marks_conflicts() {
    use rubik_core::cube::{apply_seq, skey, solved_state};
    use std::collections::HashMap;
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    let d = Data::parse(&std::fs::read_to_string(format!("{root}data/data.json")).unwrap()).unwrap();
    let rules = Rules::for_method(&d, &d.methods[d.default_method()]);
    let sch = Scheme { s: scheme6(&d) };
    let rgb = |c: char| match c { 'Y' => [255.0, 213.0, 0.0], 'W' => [245.0, 245.0, 245.0], 'R' => [211.0, 47.0, 47.0], 'O' => [255.0, 143.0, 31.0], 'G' => [46.0, 158.0, 79.0], _ => [21.0, 101.0, 192.0] };
    // white on top, then the two visible side centres swapped (an impossible cube)
    let mut st = apply_seq(&solved_state(&sch.s), &["x2".to_string()]);
    let (kf, kr, ku) = (skey([0, 0, 1], [0, 0, 1]), skey([1, 0, 0], [1, 0, 0]), skey([0, 1, 0], [0, 1, 0]));
    let (cf, cr) = (st.iter().find(|s| skey(s.p, s.n) == kf).unwrap().c, st.iter().find(|s| skey(s.p, s.n) == kr).unwrap().c);
    for s in st.iter_mut() { let k = skey(s.p, s.n); if k == kf { s.c = cr; } if k == kr { s.c = cf; } }
    // a bottom-row edge of the left side showing white (the cross cannot have it)
    let (ep, en) = vis().into_iter().find(|(p, n)| p[1] == -1 && p.iter().filter(|v| **v != 0).count() == 2 && n[2] == 1).unwrap();
    let ek = skey(ep, en);
    for s in st.iter_mut() { if skey(s.p, s.n) == ek { s.c = 'W'; } }
    let mut rgbs = HashMap::new();
    for (p, n) in vis() { let k = skey(p, n); let c = st.iter().find(|s| skey(s.p, s.n) == k).unwrap().c; rgbs.insert(k, rgb(c)); }
    let smp = Samples { rgbs, samp: HashMap::new() };
    let sr = StageRules { rules: &rules, stage: Some("F2L") };
    let rd = read_samples(&smp, &sr, &sch);
    // the centres are marked with the letter read
    for k in [&ku, &kf, &kr] { assert!(rd.viol.contains_key(k), "centre {k} not marked"); assert!(rd.get(k).is_none()); }
    assert_eq!(rd.viol[&ku].photo, Some('W'));
    // the bottom-row edges of the visible sides follow the (read) centres and are never white or yellow
    let v = rd.viol.get(&ek).expect("the bottom edge is not marked");
    assert_eq!(v.photo, Some('W'));
    assert!(v.opts.iter().all(|c| *c != 'W' && *c != 'Y'), "offered {:?}", v.opts);
    assert!(!v.opts.is_empty());
}

/// a piece exists once: with the pair's edge (R-G) read whole at the top right, the case that wants that edge on the top left
/// (F2L 4) is not offered, only the one that wants it where it is (F2L 7)
#[test]
fn pair_edge_seen_elsewhere_rules_case_out() {
    use rubik_core::cube::skey; use rubik_core::data::Diagram;
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    let d = Data::parse(&std::fs::read_to_string(format!("{root}data/data.json")).unwrap()).unwrap();
    let m = &d.methods[d.default_method()];
    let rules = Rules::for_method(&d, m);
    let sch = Scheme { s: scheme6(&d) };
    let st = m.stages.iter().find(|s| s.name == "F2L").unwrap();
    let sr = StageRules { rules: &rules, stage: Some("F2L") };
    let tx = |k: &str, v: &[(&str, String)]| d.tx(k, v);
    let name = |c: char| c.to_string();
    let c7 = st.cases.iter().find(|c| c.t == "F2L 7").unwrap();
    let mut rd = Reading::default();
    if let Diagram::Persp(l) = &c7.d { for (p, n, code) in l { if "YWROGB".contains(*code) { rd.grid.insert(skey(*p, *n), Some(*code)); } } }
    rd.grid.insert(skey([0, 1, 0], [0, 1, 0]), Some(sch.s[0]));
    rd.grid.insert(skey([-1, 1, 0], [0, 1, 0]), Some('G'));
    match recognize(&rd, &sr, &st.cases, &sch, &tx, &name) {
        Recog::Matches { list, .. } => {
            let n: Vec<&String> = list.iter().map(|x| &x.name).collect();
            assert!(n.contains(&&"F2L 7".to_string()), "{n:?}");
            assert!(!n.contains(&&"F2L 4".to_string()), "{n:?}");
        }
        _ => panic!("F2L not recognised"),
    }
}
