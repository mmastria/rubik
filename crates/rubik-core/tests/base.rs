//! Base of the core checked against the real data.json (same data as v0).
use rubik_core::algtext::{flat_moves, layout, name_triggers};
use rubik_core::cube::{apply_seq, scheme6, start_state, skey};
use rubik_core::data::{Data, Rules};
use rubik_core::motor::pieces::{analyse_cube, cubies_of, deduce_colours, Col};
use std::collections::HashMap;

fn data() -> Data { Data::parse(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/data.json")).unwrap()).unwrap() }

#[test]
fn methods_stages_cases() {
    let d = data();
    let names: Vec<_> = d.methods.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["CFOP Adel Fonseca", "CFOP Standard", "CFOP J Perm", "Camadas J Perm", "ZZ", "F2L Sledge", "Camadas Marco"]);
    let total: usize = d.methods.iter().flat_map(|m| m.stages.iter()).map(|s| s.cases.len()).sum();
    assert_eq!(total, 408);
    assert_eq!(d.methods[d.default_method()].id, "adelf");
    // the partial methods come after the complete ones (ZZ first among them)
    let flags: Vec<_> = d.methods.iter().map(|m| m.partial).collect();
    assert_eq!(flags, [false, false, false, false, true, true, true]);
    let r = Rules::for_method(&d, &d.methods[1]);
    assert!(r.has(Some("OLL"), "foto-primeira-camada-montada"));        // implied by foto-camadas-de-baixo-resolvidas
    assert!(r.has(Some("OLL"), "foto-cruz-de-baixo-montada"));
    assert!(r.has(None, "algs-gatilhos-nomeados"));
    assert!(!r.has(None, "vista-planificada"));
    assert_eq!(d.tx("aviso_faltam_cores", &[("n", "3".into())]), "Faltam 3 cores. Defina-as nos círculos (?) ou use a descoberta.");
}

/// every case: the moves played from its start state solve the cube (each face one colour)
#[test]
fn every_case_solves_from_its_start_state() {
    let d = data();
    let sch = scheme6(&d);
    let mut n = 0;
    for m in &d.methods { for st in &m.stages { for c in &st.cases {
        let seq = flat_moves(&c.g);
        let end = apply_seq(&start_state(&sch, &seq, &[]), &seq);
        let mut face: HashMap<_, char> = HashMap::new();
        for s in &end { let e = face.entry(s.n).or_insert(s.c); assert_eq!(*e, s.c, "{} {} {}", m.id, st.name, c.t); }
        n += 1;
    }}}
    assert_eq!(n, 408);
}

/// named triggers over every case: same counts as v0, and the moves never change
#[test]
fn triggers_like_v0() {
    let d = data();
    let mut cnt: HashMap<String, usize> = HashMap::new();
    for m in &d.methods { for st in &m.stages { for c in &st.cases {
        let named = name_triggers(&c.g, &d.triggers, true);
        let gs: Vec<_> = named.iter().map(|x| x.g.clone()).collect();
        assert_eq!(flat_moves(&gs), flat_moves(&c.g));
        let (_, seq) = layout(&named, 0);
        assert_eq!(seq.iter().map(|s| s.tok.clone()).collect::<Vec<_>>(), flat_moves(&c.g));
        for x in named { if !x.name.is_empty() { *cnt.entry(x.name).or_default() += 1; } }
    }}}
    // the right-hand sequences, and their mirrors (named "<name> esquerda"); a mirror inside a longer one counts for the longer
    let want = [("sexy reverso", 66), ("sexy-move", 85), ("sledge", 44), ("Fruruf", 24), ("Antisune", 4), ("Sune", 9), ("hedge", 8), ("Niklas", 4),
        ("sexy-move esquerda", 7), ("sexy reverso esquerda", 10), ("Fruruf esquerda", 4), ("sledge esquerda", 3)];
    for (k, v) in want { assert_eq!(cnt.get(k).copied().unwrap_or(0), v, "{k}"); }
}

/// lupa: a cube with only the 4 white edges and the centres has no forced colour on a far corner, and the solved cube is legal
#[test]
fn deduction_and_legality() {
    let d = data();
    let sch = scheme6(&d);
    let solved = rubik_core::cube::solved_state(&sch);
    let full: Col = solved.iter().map(|s| (skey(s.p, s.n), s.c)).collect();
    assert!(cubies_of(&sch, &full).is_ok());
    // remove one sticker: the lupa must find it back
    let mut part = full.clone();
    part.remove("1,1,1|0,1,0");
    let keys: Vec<String> = solved.iter().map(|s| skey(s.p, s.n)).collect();
    let found = deduce_colours(&sch, &part, &keys).unwrap();
    assert_eq!(found.get("1,1,1|0,1,0"), Some(&'Y'));
    // two corner stickers swapped: impossible piece
    let mut bad = full.clone();
    bad.insert("1,1,1|0,1,0".into(), 'G'); bad.insert("1,1,1|1,0,0".into(), 'Y');
    assert!(!analyse_cube(&sch, &bad, None).ok);
}

/// the same case in other methods: only the ones with a different algorithm are listed
#[test]
fn alternatives_of_a_case() {
    use rubik_core::motor::method::alternatives;
    let d = data();
    let adel = d.methods.iter().position(|m| m.id == "adelf").unwrap();
    let std = d.methods.iter().position(|m| m.id == "cfopstd").unwrap();
    let st = d.methods[adel].stages.iter().find(|s| s.name == "F2L").unwrap();
    let i = st.cases.iter().position(|c| c.t == "F2L 23").unwrap();
    let alts = alternatives(&d.methods, adel, "F2L", i);
    assert!(alts.iter().any(|(m, _)| *m == std));
    for (m, j) in &alts {                       // each one is another algorithm of the same picture
        let c = &d.methods[*m].stages.iter().find(|s| s.name == "F2L").unwrap().cases[*j];
        assert_ne!(flat_moves(&c.g), flat_moves(&st.cases[i].g));
    }
    assert!(alts.iter().all(|(m, _)| d.methods[*m].id != "jperm"));      // same algorithm as Adel's: no button
}

/// same case, another algorithm: if B is listed for A, then A's algorithm is listed for B (by B's or by a method sharing A's algorithm);
/// the same algorithm is never listed twice, nor together with the case's own; a partial method wins over a complete one
#[test]
fn alternatives_are_symmetric() {
    use rubik_core::motor::method::alternatives;
    let d = data();
    let case = |m: usize, st: &str, j: usize| &d.methods[m].stages.iter().find(|s| s.name == st).unwrap().cases[j];
    for (m, me) in d.methods.iter().enumerate() { for st in &me.stages { for (i, c) in st.cases.iter().enumerate() {
        let alts = alternatives(&d.methods, m, &st.name, i);
        let mut seen = vec![flat_moves(&c.g)];
        for (k, j) in &alts {
            let o = case(*k, &st.name, *j);
            assert_eq!(o.t, c.t, "the same case must have the same name in every method");
            assert!(!seen.contains(&flat_moves(&o.g)), "{} {} {}: algorithm listed twice", me.id, st.name, c.t);
            seen.push(flat_moves(&o.g));
            let back = alternatives(&d.methods, *k, &st.name, *j);
            let same = |a: Vec<String>, b: Vec<String>| a.iter().map(|x| x.replace("2'", "2")).collect::<Vec<_>>() == b.iter().map(|x| x.replace("2'", "2")).collect::<Vec<_>>();
            assert!(back.iter().any(|(k2, j2)| same(flat_moves(&case(*k2, &st.name, *j2).g), flat_moves(&c.g))), "{} {} {} -> {} but not back", me.id, st.name, c.t, d.methods[*k].id);
        }
    }}}
}

/// F2L 25: Sledge and J Perm share the algorithm: only Sledge (partial) is listed for the others
#[test]
fn alternatives_prefer_partial() {
    use rubik_core::motor::method::alternatives;
    let d = data();
    let idx = |id: &str| d.methods.iter().position(|m| m.id == id).unwrap();
    let (adel, jp, sl) = (idx("adelf"), idx("jperm"), idx("sledge"));
    let st = d.methods[adel].stages.iter().find(|s| s.name == "F2L").unwrap();
    let i = st.cases.iter().position(|c| c.t == "F2L 25").unwrap();
    let ms: Vec<usize> = alternatives(&d.methods, adel, "F2L", i).into_iter().map(|x| x.0).collect();
    assert!(ms.contains(&sl) && !ms.contains(&jp), "{ms:?}");
}

/// algorithms of other stages that solve a case (gray buttons): never repeated, never the case's own, and not always in both directions
#[test]
fn cross_stage_alternatives() {
    use rubik_core::motor::method::all_alts;
    let d = data();
    let find = |m: &str, st: &str, t: &str| { let mi = d.methods.iter().position(|x| x.id == m).unwrap(); let s = d.methods[mi].stages.iter().find(|s| s.name == st).unwrap(); (mi, s.cases.iter().position(|c| c.t == t).unwrap()) };
    for (m, me) in d.methods.iter().enumerate() { for st in &me.stages { for (i, c) in st.cases.iter().enumerate() {
        let alts = all_alts(&d.methods, m, &st.name, i);
        let mut seen = vec![flat_moves(&c.g).iter().map(|x| x.replace("2'", "2")).collect::<Vec<_>>()];
        for a in &alts {
            let f = flat_moves(&a.groups);
            let cf: Vec<String> = f.iter().map(|x| x.replace("2'", "2")).collect();
            assert!(!seen.contains(&cf), "{} {} {}: algorithm listed twice", me.id, st.name, c.t);
            seen.push(cf);
            if a.cross {
                assert_ne!(a.stage, st.name);
                // no turn of the cube is added at the end (only the algorithm's own, if it has one)
                let src = &d.methods[a.method].stages.iter().find(|x| x.name == a.stage).unwrap().cases[a.case];
                let is_rot = |t: &String| matches!(t.chars().next(), Some('x' | 'y' | 'z'));
                let sf = flat_moves(&src.g);
                assert!(!f.last().map(is_rot).unwrap_or(false) || sf.last().map(is_rot).unwrap_or(false), "{} {} {}: turn added at the end", me.id, st.name, c.t);
            } else { assert_eq!(a.stage, st.name); }
        }
        // at most two gray ones, the shortest first
        let turns = |a: &rubik_core::motor::method::Alt| flat_moves(&a.groups).iter().filter(|x| !matches!(x.chars().next(), Some('x' | 'y' | 'z'))).count();
        let cr: Vec<usize> = alts.iter().filter(|a| a.cross).map(turns).collect();
        assert!(cr.len() <= 2 && cr.windows(2).all(|w| w[0] <= w[1]), "{} {} {}: {cr:?}", me.id, st.name, c.t);
        // the plain alternatives come first, the gray ones after
        let first_cross = alts.iter().position(|a| a.cross).unwrap_or(alts.len());
        assert!(alts[first_cross..].iter().all(|a| a.cross), "{} {} {}", me.id, st.name, c.t);
    }}}
    let has = |m: &str, st: &str, t: &str, from_m: &str, from_st: &str, from_t: &str| {
        let (mi, i) = find(m, st, t);
        let (fm, fi) = find(from_m, from_st, from_t);
        all_alts(&d.methods, mi, st, i).iter().any(|a| a.cross && a.method == fm && a.stage == from_st && a.case == fi)
    };
    // the first layer's corner on top (Em cima) is solved by F2L 32 and, being the same algorithm, F2L 32 is solved by it: both ways
    let (mi, i) = find("camadas", "Branco L1", "Em cima");
    assert!(all_alts(&d.methods, mi, "Branco L1", i).iter().any(|a| a.cross && a.stage == "F2L"));
    assert!(has("adelf", "F2L", "F2L 32", "camadas", "Branco L1", "Em cima"));
    // Direita: F2L 34 solves the corner, but the first-layer algorithm would take the edge out of the pair: one way only
    let (mi, i) = find("camadas", "Branco L1", "Direita");
    assert!(all_alts(&d.methods, mi, "Branco L1", i).iter().any(|a| a.cross && a.stage == "F2L"));
    assert!(!has("adelf", "F2L", "F2L 34", "camadas", "Branco L1", "Direita"));
}

/// "do not execute cube turns": the moves after a left-out turn are changed into moves of the cube that did not turn, and the
/// result is the same cube as with the turns, turned back (for every case of every method)
#[test]
fn left_out_turns_give_the_same_cube() {
    use rubik_core::cube::{conj_tok, inv_tok, mat_mul, mat_t, parse_tok, rot_mat, IDENT};
    let d = data(); let sch = scheme6(&d); let mut n = 0;
    for me in &d.methods { for st in &me.stages { for c in &st.cases {
        let seq = flat_moves(&c.g);
        let s0 = start_state(&sch, &seq, &[]);
        let real = apply_seq(&s0, &seq);
        let is_rot = |t: &String| matches!(t.chars().next(), Some('x' | 'y' | 'z'));
        let mut turned = IDENT; let mut muted: Vec<String> = vec![];
        for t in &seq {
            if is_rot(t) { let (sp, q) = parse_tok(t).unwrap(); turned = mat_mul(&rot_mat(sp.axis, sp.deg * q), &turned); }
            else { muted.push(conj_tok(t, &mat_t(&turned))); }
        }
        let back: Vec<String> = seq.iter().rev().filter(|t| is_rot(t)).map(|t| inv_tok(t)).collect();
        let want = apply_seq(&real, &back);                      // with the turns, turned back
        let got = apply_seq(&s0, &muted);                        // without them
        let key = |st: &Vec<rubik_core::cube::Sticker>| { let mut v: Vec<_> = st.iter().map(|s| (s.p, s.n, s.c)).collect(); v.sort(); v };
        assert_eq!(key(&got), key(&want), "{} {} {}", me.id, st.name, c.t);
        n += 1;
    }}}
    assert!(n > 400);
}

/// double turns: X2 turns clockwise and X2' counter-clockwise (the same cube), and the way back turns the other way round;
/// every face, wide turn and slice
#[test]
fn double_turns_direction() {
    use rubik_core::cube::{apply_tok, inv_tok, parse_tok, solved_state};
    let sch = ['Y', 'W', 'R', 'O', 'G', 'B'];
    let solved = solved_state(&sch);
    let key = |st: &Vec<rubik_core::cube::Sticker>| { let mut v: Vec<_> = st.iter().map(|s| (s.p, s.n, s.c)).collect(); v.sort(); v };
    for base in ["U", "D", "R", "L", "F", "B", "Rw", "Lw", "Uw", "Dw", "Fw", "Bw", "r", "l", "u", "d", "f", "b", "M", "E", "S", "x", "y", "z"] {
        let sign = |t: &str| { let (sp, q) = parse_tok(t).unwrap_or_else(|| panic!("{t}")); (sp.deg * q).signum() };
        let (cw, ccw) = (format!("{base}2"), format!("{base}2'"));
        // clockwise and counter-clockwise half turns: opposite directions, same cube
        assert_eq!(sign(&cw), -sign(&ccw), "{base}");
        assert_eq!(key(&apply_tok(&solved, &cw)), key(&apply_tok(&solved, &ccw)), "{base}");
        // the way back turns the other way, for every kind of token
        for t in [base.to_string(), format!("{base}'"), cw.clone(), ccw.clone()] {
            let back = inv_tok(&t);
            assert_eq!(sign(&t), -sign(&back), "{t} -> {back}");
            assert_eq!(key(&apply_tok(&apply_tok(&solved, &t), &back)), key(&solved), "{t} -> {back}");
        }
        assert_eq!(inv_tok(&cw), ccw);
        assert_eq!(inv_tok(&ccw), cw);
    }
    // the source's X2' stays in the data (the Adel F2L list has U2')
    let d = data();
    let any = d.methods.iter().flat_map(|m| m.stages.iter()).flat_map(|s| s.cases.iter()).any(|c| flat_moves(&c.g).iter().any(|t| t.ends_with("2'")));
    assert!(any, "no X2' in the data");
}
