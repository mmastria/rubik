//! "Cruz L3": the photo hides two edges of the top layer, but the visible pieces and the parity of the cube tell them.
//! Every legal cube has a single answer, the right one, and the simulator opens on that cube.
use rubik_core::app::{App, Msg};
use rubik_core::cube::{apply_seq, skey, solved_state, vis, State, V3};
use rubik_core::motor::reading::Reading;
use std::collections::BTreeMap;

const SIDES: [V3; 4] = [[0, 0, 1], [1, 0, 0], [0, 0, -1], [-1, 0, 0]];

fn at(s: &State, p: V3, n: V3) -> char { s.iter().find(|q| q.p == p && q.n == n).unwrap().c }
fn edge(n: V3) -> V3 { [n[0], 1, n[2]] }
/// the case of the cube, from its real edges; None when the cross only needs a turn of the top layer
fn real_case(s: &State) -> Option<&'static str> {
    let top = at(s, [0, 1, 0], [0, 1, 0]);
    let up: Vec<bool> = SIDES.iter().map(|n| at(s, edge(*n), [0, 1, 0]) == top).collect();
    match up.iter().filter(|x| **x).count() {
        0 => return Some("Ponto"),
        2 => return Some(if up[0] == up[2] { "Linha" } else { "L" }),
        _ => {}
    }
    let home: Vec<char> = SIDES.iter().map(|n| at(s, *n, *n)).collect();
    let place: Vec<usize> = SIDES.iter().map(|n| home.iter().position(|c| *c == at(s, edge(*n), *n)).unwrap()).collect();
    let step: Vec<usize> = (0..4).map(|k| (place[(k + 1) % 4] + 4 - place[k]) % 4).collect();
    if step.iter().all(|d| *d == 1) { None } else if step.iter().all(|d| *d == 3) { Some("Opostas") } else { Some("Vizinhas") }
}

#[test]
fn every_cube_has_one_answer_the_right_one() {
    let mut a = App::new(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/data.json")).unwrap()).unwrap();
    a.update(Msg::Restore { method: Some("camadas".into()), tab: Some("Cruz L3".into()), speed: None, main: None });
    let st = a.data.methods[a.method].stages.iter().find(|s| s.name == "Cruz L3").unwrap().clone();
    let gens = ["R U R' U R U2 R'", "R U R' U' R' F R2 U' R' U' R U R' F'", "U", "F R U R' U' F'"].map(|g| g.split(' ').map(String::from).collect::<Vec<_>>());
    let views = ["", "y", "y2", "y'"];
    let mut seed = 88172645463325252u64;
    let mut pick = |n: usize| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed % n as u64) as usize };
    let (mut seen, mut bad): (BTreeMap<&str, usize>, Vec<String>) = (BTreeMap::new(), vec![]);
    for round in 0..1200 {
        let mut s = solved_state(&a.scheme);
        // two rounds in three keep the edges with the top colour up (the last generator turns them over)
        let n = if round % 3 == 0 { 4 } else { 3 };
        for _ in 0..8 + pick(20) { s = apply_seq(&s, &gens[pick(n)]); }
        let view = views[pick(4)];
        if !view.is_empty() { s = apply_seq(&s, &[view]); }
        let want = real_case(&s);
        *seen.entry(want.unwrap_or("pronta")).or_insert(0) += 1;
        let mut rd = Reading::default();
        for q in &s { let k = skey(q.p, q.n); if vis().iter().any(|(p, n)| skey(*p, *n) == k) { rd.grid.insert(k, Some(q.c)); } }
        a.show_reading(rd);
        let v = a.response_value();
        let rows = v["vm"]["reading"]["rows"].as_array().cloned().unwrap_or_default();
        let got: Vec<&str> = rows.iter().map(|r| st.cases[r["i"].as_u64().unwrap() as usize].t.as_str()).collect();
        if got != want.into_iter().collect::<Vec<_>>() { bad.push(format!("{want:?}: {got:?}")); continue; }
        if !["Vizinhas", "Opostas"].contains(&want.unwrap_or("")) { continue; }
        // the picture beside the algorithm (cells: top 0-8, back 9-11, front 12-14, left 15-17, right 18-20)
        for (n, k) in SIDES.iter().zip([13, 19, 10, 16]) {
            if rows[0]["fig"]["cells"][k]["fill"] != a.data.colours[&at(&s, edge(*n), *n).to_string()].as_str() { bad.push(format!("{want:?}: picture")); break; }
        }
        a.update(serde_json::from_value(serde_json::json!({ "t": "ReadingOpen", "i": rows[0]["i"] })).unwrap());
        // the simulator starts on this cube, held by the face the algorithm starts from
        let sim = a.sim.as_ref().expect("the simulator");
        let css = |n: V3, p: V3| a.colours.var(&at(&sim.states[0], p, n).to_string(), sim.vk);
        let same = |t: &State| SIDES.iter().all(|n| css(*n, *n) == a.data.colours[&at(t, *n, *n).to_string()] && css(*n, edge(*n)) == a.data.colours[&at(t, edge(*n), *n).to_string()]);
        if !views.iter().any(|y| if y.is_empty() { same(&s) } else { same(&apply_seq(&s, &[*y])) }) { bad.push(format!("{want:?}: simulator")); }
        a.update(Msg::SimBack);
    }
    eprintln!("{seen:?}");
    assert_eq!(seen.len(), 6);
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    for b in &bad { *count.entry(b.clone()).or_insert(0) += 1; }
    assert!(bad.is_empty(), "{} failures: {count:#?}", bad.len());
}
