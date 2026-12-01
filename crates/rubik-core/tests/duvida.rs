//! When the photo fits more than one case (only one is right), they differ in the edge: the list is titled "Verificar
//! Aresta" ('foto-titulo-verificar-aresta'), without any message.
use rubik_core::app::{App, Msg};
use rubik_core::cube::{apply_seq, skey, solved_state, start_state, vis, State};
use rubik_core::data::Case;
use rubik_core::motor::reading::Reading;
use std::collections::BTreeMap;

fn open(method: &str, tab: &str) -> (App, Vec<Case>) {
    let mut a = App::new(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/data.json")).unwrap()).unwrap();
    a.update(Msg::Restore { method: Some(method.into()), tab: Some(tab.into()), speed: None, main: Some(false) });
    let cases = a.data.methods[a.method].stages.iter().find(|s| s.name == tab).unwrap().cases.clone();
    (a, cases)
}
fn see(s: &State) -> Reading {
    let mut rd = Reading::default();
    for q in s { let k = skey(q.p, q.n); if vis().iter().any(|(p, n)| skey(*p, *n) == k) { rd.grid.insert(k, Some(q.c)); } }
    rd
}
/// the title over the list and the cases listed
fn listed(a: &mut App, cases: &[Case]) -> (String, Vec<String>) {
    let v = a.response_value();
    let r = &v["vm"]["reading"];
    assert!(r["rows"].is_null() || r["msg"].is_null(), "a message over the cases: {}", r["msg"]);
    let rows = r["rows"].as_array().cloned().unwrap_or_default();
    (r["groupTitle"].as_str().unwrap_or("").into(), rows.iter().map(|x| cases[x["i"].as_u64().unwrap() as usize].t.clone()).collect())
}

/// F2L, on legal cubes (cross built) whose pair has its edge where the photo shows only one of its stickers (top layer, at
/// the back or the left): a list always has two cases, the right one among them, and it is always the edge. The corner
/// shows at least two stickers wherever a case has it
#[test]
fn f2l_doubts_are_about_the_edge() {
    let gens = ["R U R'", "R U' R'", "R' U R", "R' U' R", "L U L'", "L' U L", "L U' L'", "L' U' L", "F U F'", "F' U' F", "B U B'", "B' U' B", "U"].map(|g| g.split(' ').map(String::from).collect::<Vec<_>>());
    let (mut a, cases) = open("adelf", "F2L");
    let mut seed = 88172645463325252u64;
    let mut pick = |n: usize| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed % n as u64) as usize };
    let has = |s: &State, p: [i8; 3], c: &str| { let v: Vec<char> = s.iter().filter(|q| q.p == p).map(|q| q.c).collect(); v.len() == c.len() && c.chars().all(|x| v.contains(&x)) };
    let mut found: BTreeMap<String, usize> = BTreeMap::new();
    for _ in 0..40_000 {
        let mut s = solved_state(&a.scheme);
        for _ in 0..8 + pick(16) { s = apply_seq(&s, &gens[pick(gens.len())]); }
        if !(has(&s, [0, 1, -1], "RG") || has(&s, [-1, 1, 0], "RG")) || !(has(&s, [1, 1, 1], "WRG") || has(&s, [1, -1, 1], "WRG")) { continue; }
        a.show_reading(see(&s));
        let (title, mut names) = listed(&mut a, &cases);
        if names.len() < 2 { assert_eq!(title, "", "{names:?}"); continue; }
        assert_eq!((title.as_str(), names.len()), ("Verificar Aresta", 2), "{names:?}");
        let right = names.iter().filter(|t| cases.iter().find(|c| c.t == **t).unwrap().par.iter().all(|(p, n, c)| s.iter().any(|q| q.p == *p && q.n == *n && q.c == *c))).count();
        assert_eq!(right, 1, "{names:?}");
        let corner = |t: &str| { let mut v: Vec<_> = cases.iter().find(|c| c.t == t).unwrap().par.iter().filter(|s| !s.0.contains(&0)).cloned().collect(); v.sort(); v };
        assert_eq!(corner(&names[0]), corner(&names[1]), "{names:?}");
        names.sort();
        *found.entry(names.join(" + ")).or_insert(0) += 1;
    }
    eprintln!("{} pairs: {found:?}", found.len());
    assert_eq!(found.len(), 12, "{found:?}");
}

/// Cruz L3 with the corners unread: nothing tells the edges behind, and they are what there is to check
#[test]
fn cruz_l3_without_the_corners() {
    let (mut a, cases) = open("camadas", "Cruz L3");
    let mut lists = 0;
    for c in cases.iter().filter(|c| ["Vizinhas", "Opostas"].contains(&c.t.as_str())) { for x in 0..4 {
        let s = start_state(&a.scheme, &rubik_core::algtext::flat_moves(&c.g), &vec!["U".to_string(); x]);
        let mut rd = see(&s);
        for q in s.iter().filter(|q| q.p[1] == 1 && q.p[0] != 0 && q.p[2] != 0) { if let Some(v) = rd.grid.get_mut(&skey(q.p, q.n)) { *v = None; } }
        a.show_reading(rd);
        let (title, names) = listed(&mut a, &cases);
        if names.len() > 1 { assert_eq!(title, "Verificar Aresta", "{names:?}"); lists += 1; } else { assert_eq!(title, ""); }
    }}
    assert!(lists > 0);
}
