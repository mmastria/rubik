//! Algs: every method solves random cubes using only its stages and algorithms.
use rubik_core::cube::{apply_seq, scheme6, solved_state};
use rubik_core::data::{Data, Rules};
use rubik_core::motor::method::{seg_tokens, solve_by_method};

#[test]
fn every_method_solves() {
    let d = Data::parse(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/data.json")).unwrap()).unwrap();
    let sch = scheme6(&d);
    let s0 = solved_state(&sch);
    let f = ["U", "R", "F", "D", "L", "B"];
    let mut seed: u64 = 7;
    let mut rnd = || { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 33) as usize };
    let tx = |k: &str| d.tx(k, &[]);
    let mains: Vec<_> = d.methods.iter().map(|m| m.main_only()).collect();
    for m in d.methods.iter().chain(mains.iter()) {
        let rules = Rules::for_method(&d, m);
        let mut lens = vec![];
        for _ in 0..if m.id.ends_with("#principais") { 10 } else { 4 } {
            let mut sc = vec![]; let mut last = 99;
            while sc.len() < 25 { let q = rnd() % 6; if q == last { continue; } last = q; sc.push(format!("{}{}", f[q], ["", "'", "2"][rnd() % 3])); }
            let st = apply_seq(&s0, &sc);
            let t0 = std::time::Instant::now();
            let segs = match solve_by_method(&sch, &st, m, &rules, &tx, None) {
                Err("algs") if m.partial => { lens.push((0, 0)); continue; }      // a partial method may lack the algorithm a random cube needs
                r => r.unwrap_or_else(|e| panic!("{} {e}", m.id)),
            };
            let toks = seg_tokens(&segs);
            let end = apply_seq(&st, &toks);
            // solved up to a whole-cube turn: every face one colour
            let mut by = std::collections::HashMap::new();
            if !m.partial { for s in &end { let e = by.entry(s.n).or_insert(s.c); assert_eq!(*e, s.c, "{} not solved", m.id); } }      // a partial method only goes as far as its stages
            lens.push((toks.len(), t0.elapsed().as_millis()));
        }
        eprintln!("{}: {:?}", m.id, lens);
    }
}
