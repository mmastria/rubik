//! The algorithms chosen when only the main ones are in use: one look at a time, in the order of the method (Two Looks),
//! each look finished by its own algorithms, the last one finishing the stage.
use rubik_core::algtext::flat_moves;
use rubik_core::app::{App, Msg};
use rubik_core::cube::{apply_tok, skey, start_state, vis, State, V3};
use rubik_core::data::Stage;
use rubik_core::motor::reading::Reading;
use serde_json::Value;

const TURNS: [&str; 4] = ["", "U", "U2", "U'"];

fn open(method: &str, tab: &str) -> (App, Stage) {
    let mut a = App::new(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/data.json")).unwrap()).unwrap();
    a.update(Msg::Restore { method: Some(method.into()), tab: Some(tab.into()), speed: None, main: Some(true) });
    let st = a.data.methods[a.method].stages.iter().find(|s| s.name == tab).unwrap().clone();
    (a, st)
}
fn see(s0: &State) -> Reading {
    let mut rd = Reading::default();
    for s in s0 { let k = skey(s.p, s.n); if vis().iter().any(|(p, n)| skey(*p, *n) == k) { rd.grid.insert(k, Some(s.c)); } }
    rd
}
/// case `i` as it starts, with the top layer turned
fn start(a: &App, st: &Stage, i: usize, turn: &str) -> State {
    let s = start_state(&a.scheme, &flat_moves(&st.cases[i].g), &[]);
    if turn.is_empty() { s } else { apply_tok(&s, turn) }
}
fn words(v: &Value) -> Vec<String> { v.as_str().unwrap_or("").split_whitespace().map(String::from).collect() }
/// the rows of an answer look by look; None when the photo is answered by a case of its own (or not at all)
fn by_looks(a: &mut App) -> Option<Vec<Value>> {
    let r = a.response_value();
    assert!(r["vm"]["reading"]["groupTitle"].is_null() || r["vm"]["reading"]["rows"][0]["step"].is_null(), "a title over the looks");
    r["vm"]["reading"]["rows"].as_array().filter(|l| l.iter().any(|x| x["step"].is_u64())).cloned()
}
fn idx(row: &Value) -> usize { row["i"].as_u64().unwrap() as usize }
fn names(st: &Stage, rows: &[Value]) -> Vec<String> { rows.iter().map(|r| st.card(idx(r)).unwrap().t.clone()).collect() }
/// the stickers a flat picture shows, in the order of its cells
fn cells() -> Vec<(V3, V3)> {
    let mut v: Vec<(V3, V3)> = vec![];
    for r in -1..=1 { for x in -1..=1 { v.push(([x, 1, r], [0, 1, 0])); } }
    for x in -1..=1 { v.push(([x, 1, -1], [0, 0, -1])); }
    for x in -1..=1 { v.push(([x, 1, 1], [0, 0, 1])); }
    for r in -1..=1 { v.push(([-1, 1, r], [-1, 0, 0])); }
    for r in -1..=1 { v.push(([1, 1, r], [1, 0, 0])); }
    v
}
fn solved(s: &State, tab: &str) -> bool {
    let cen = |n: V3| s.iter().find(|q| q.p == n && q.n == n).unwrap().c;
    s.iter().all(|q| if tab == "OLL" || tab == "OCLL" { q.p[1] == 1 && q.n != [0, 1, 0] || q.c == cen(q.n) } else { q.c == cen(q.n) })
}

/// the photo that showed the failure: OLL 26, then OLL 44 twice. The cross comes first, then the corners, and it is done
#[test]
fn the_photo_with_an_l_and_one_corner() {
    let (mut a, st) = open("adelf", "OLL");
    let (up, front, right) = (["BOY", "YYG", "GYO"], ["YBB", "BBB", "BBB"], ["YYR", "RRR", "RRR"]);
    let mut rd = Reading::default();
    for i in 0..3i8 { for j in 0..3i8 {
        let at = |f: [&str; 3]| f[j as usize].chars().nth(i as usize);
        rd.grid.insert(skey([i - 1, 1, j - 1], [0, 1, 0]), at(up));
        rd.grid.insert(skey([i - 1, 1 - j, 1], [0, 0, 1]), at(front));
        rd.grid.insert(skey([1, 1 - j, 1 - i], [1, 0, 0]), at(right));
    }}
    a.show_reading(rd);
    let rows = by_looks(&mut a).expect("an answer by looks");
    let n = names(&st, &rows);
    eprintln!("{n:?} {:?}", rows.iter().map(|r| r["before"].clone()).collect::<Vec<_>>());
    assert_eq!(n.len(), 2, "{n:?}");
    assert_eq!(n[0], "OLL 44");
    assert!(st.cases[idx(&rows[0])].obs.is_some() && st.cases[idx(&rows[1])].obs.is_none(), "{n:?}");
}

/// every case left out, in the four positions of the top layer: the looks in order, never repeated, the stage solved by the
/// last algorithm, and what each picture asks to observe is what the cube shows at that moment
#[test]
fn looks_come_in_order_and_match_the_cube() {
    let mut bad: Vec<String> = vec![];
    for tab in ["OLL", "PLL"] {
        let (mut a, st) = open("adelf", tab);
        let mut seen = 0;
        for i in 0..st.cases.len() {
            let mut counts = vec![];
            for turn in TURNS {
                let mut s = start(&a, &st, i, turn);
                a.show_reading(see(&s));
                let Some(rows) = by_looks(&mut a) else { continue };
                seen += 1;
                let n = names(&st, &rows);
                let who = format!("{tab} {} {turn}: {n:?}", st.cases[i].t);
                let looks: Vec<i64> = rows.iter().map(|r| st.card(idx(r)).unwrap().gp.as_ref().expect("a main case").0).collect();
                // one step a look, also for the dot (no edge with the top colour up), whose cross is its composite card
                let dot = tab == "OLL" && s.iter().filter(|q| q.n == [0, 1, 0] && q.p[0].abs() + q.p[2].abs() == 1).all(|q| q.c != 'Y');
                if !dot { counts.push(n.len()); }                  // the dot's cross may happen to leave the corners done, and so skip the second look
                let per = |l: i64| looks.iter().filter(|x| **x == l).count();
                if !looks.windows(2).all(|w| w[0] <= w[1]) || per(0) > 1 || per(1) > 1 || dot != n.iter().any(|x| x == "Ponto") { bad.push(format!("order {who}")); continue; }
                for (k, row) in rows.iter().enumerate() {
                    for t in words(&row["before"]) { s = apply_tok(&s, &t); }
                    let c = st.card(idx(row)).unwrap();
                    if row["title"] != c.gp.as_ref().unwrap().1.as_str() { bad.push(format!("title {who} step {k}: {}", row["title"])); }
                    for ((p, nn), cell) in cells().iter().zip(row["fig"]["cells"].as_array().unwrap()) {
                        let got = s.iter().find(|q| q.p == *p && q.n == *nn).unwrap().c;
                        let (fill, grey) = (cell["fill"].as_str().unwrap(), a.data.colours["g"].as_str());
                        if cell["hatch"].is_string() || (c.obs.is_some() && fill == grey) { continue; }
                        let ok = if fill == grey { got != 'Y' } else { fill == a.data.colours[&got.to_string()] };
                        if !ok { bad.push(format!("picture {who} step {k} at {p:?} {nn:?}: {fill} for {got}")); break; }
                    }
                    for t in flat_moves(&c.g).into_iter().chain(words(&row["after"])) { s = apply_tok(&s, &t); }
                }
                if !solved(&s, tab) { bad.push(format!("unsolved {who}")); }
            }
            if counts.windows(2).any(|w| w[0] != w[1]) { bad.push(format!("count {tab} {}: {counts:?}", st.cases[i].t)); }
        }
        assert!(seen > 0);
    }
    assert!(bad.is_empty(), "{} failures:\n{}", bad.len(), bad.join("\n"));
}

/// a stage without looks (ZZ) never chains algorithms to answer a photo: a main case, or none. Algs still solves it, with as
/// few algorithms as possible whatever the turn of the top layer
#[test]
fn without_looks_the_photo_never_chains() {
    use rubik_core::data::Rules;
    use rubik_core::motor::method::solve_by_method;
    for tab in ["OCLL", "PLL"] {
        let (mut a, st) = open("zz", tab);
        let m = a.data.methods[a.method].main_only();
        let rules = Rules::for_method(&a.data, &m);
        for i in 0..st.cases.len() {
            let mut counts = vec![];
            for turn in TURNS {
                let s = start(&a, &st, i, turn);
                a.show_reading(see(&s));
                let who = format!("{tab} {} {turn}", st.cases[i].t);
                let v = a.response_value();
                let rd = &v["vm"]["reading"];
                assert!(rd["rows"].as_array().map(|l| l.len() == 1 && l[0]["step"].is_null() && l[0]["title"].is_null()).unwrap_or(rd["msg"].is_string()), "{who}: {rd}");
                let segs = solve_by_method(&a.scheme, &s, &m, &rules, &|k| a.data.tx(k, &[]), None).unwrap();
                counts.push(segs.iter().filter(|g| g.title.starts_with(&format!("{tab} /"))).count());
            }
            assert!(counts[0] > 0 && counts.windows(2).all(|w| w[0] == w[1]), "{tab} {}: {counts:?}", st.cases[i].t);
        }
    }
}

/// each look is listed under the name of its main group, also when one case answers the photo; never with every case in use
#[test]
fn each_look_has_its_title() {
    let (mut a, st) = open("adelf", "OLL");
    let at = |t: &str| st.cases.iter().position(|c| c.t == t).unwrap();
    let titles = |a: &mut App, i: usize| {
        let s = start(a, &st, i, "");
        a.show_reading(see(&s));
        a.response_value()["vm"]["reading"]["rows"].as_array().unwrap().iter().map(|r| r["title"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>()
    };
    assert_eq!(titles(&mut a, at("OLL 33")), ["Two Looks - Cruz", "Two Looks - Cantos"]);
    assert_eq!(titles(&mut a, at("OLL 27")), ["Two Looks - Cantos"]);
    a.update(Msg::StageMain { stage: "OLL".into() });
    assert_eq!(titles(&mut a, at("OLL 27")), [""]);
    let (mut a, st) = open("adelf", "PLL");
    let s = start(&a, &st, st.cases.iter().position(|c| c.t == "V").unwrap(), "");
    a.show_reading(see(&s));
    let t: Vec<Value> = by_looks(&mut a).unwrap().iter().map(|r| r["title"].clone()).collect();
    assert_eq!(t, ["Two Looks - Cantos", "Two Looks - Meios"]);
}

/// the dot is answered by its card ("Ponto"), with its hatched picture; opened, it plays the card's algorithm
#[test]
fn the_dot_is_answered_by_its_card() {
    let (mut a, st) = open("adelf", "OLL");
    let s = start(&a, &st, st.cases.iter().position(|c| c.t == "OLL 1").unwrap(), "");
    a.show_reading(see(&s));
    let rows = by_looks(&mut a).expect("an answer by looks");
    assert_eq!(names(&st, &rows)[0], "Ponto");
    let i = idx(&rows[0]);
    assert!(i >= st.cases.len());
    assert_eq!(rows[0]["btns"].as_array().unwrap().len(), 1);
    assert!(rows[0]["fig"]["cells"].as_array().unwrap().iter().any(|c| c["hatch"].is_string()));
    a.update(Msg::ReadingOpen { i, step: Some(0) });
    let sim = a.sim.as_ref().expect("the simulator");
    assert_eq!((sim.title.as_str(), &sim.tokens), ("Ponto", &flat_moves(&st.composites[0].g)));
}

/// Algs (free simulator) still lists the two algorithms of the dot, in the order of its card
#[test]
fn algs_lists_the_algorithms_of_the_dot() {
    use rubik_core::data::Rules;
    use rubik_core::motor::method::solve_by_method;
    let (a, st) = open("adelf", "OLL");
    let m = a.data.methods[a.method].main_only();
    let rules = Rules::for_method(&a.data, &m);
    let s = start(&a, &st, st.cases.iter().position(|c| c.t == "OLL 1").unwrap(), "");
    let segs = solve_by_method(&a.scheme, &s, &m, &rules, &|k| a.data.tx(k, &[]), None).unwrap();
    let t: Vec<&str> = segs.iter().filter_map(|g| g.case.as_deref()).collect();
    assert_eq!(t[..2], ["OLL 45", "OLL 44"]);
}

/// only the turn of the top layer missing: no algorithm is used, the turn alone ends the solution (also with every case in use)
#[test]
fn a_turn_alone_needs_no_algorithm() {
    use rubik_core::cube::solved_state;
    use rubik_core::data::Rules;
    use rubik_core::motor::method::{seg_tokens, solve_by_method};
    let (a, _) = open("adelf", "PLL");
    for id in ["adelf", "zz"] {
        let whole = a.data.methods.iter().find(|m| m.id == id).unwrap().clone();
        for m in [whole.main_only(), whole] {
            let rules = Rules::for_method(&a.data, &m);
            let s = apply_tok(&solved_state(&a.scheme), "U");
            let segs = solve_by_method(&a.scheme, &s, &m, &rules, &|k| a.data.tx(k, &[]), None).unwrap();
            assert_eq!(seg_tokens(&segs), ["U'"], "{}", m.id);
        }
    }
}

/// a step opens in the simulator as the list shows it: same colours on every sticker of its picture, the same centres as
/// the photo, held in place (no opening turn)
#[test]
fn a_step_opens_as_the_list_shows_it() {
    let mut bad: Vec<String> = vec![];
    let mut opened = 0;
    for (method, tab) in [("adelf", "OLL"), ("adelf", "PLL")] {
        let (mut a, st) = open(method, tab);
        for i in 0..st.cases.len() { for (turn, view) in TURNS.iter().zip(["", "y", "y2", "y'"]) {
            // the cube held in other ways too: other centres in front
            let mut s = start(&a, &st, i, turn);
            if !view.is_empty() { s = apply_tok(&s, view); }
            a.show_reading(see(&s));
            let Some(rows) = by_looks(&mut a) else { continue };
            let n = names(&st, &rows);
            for (k, row) in rows.iter().enumerate() {
                let who = format!("{method} {tab} {} {turn} {view}: {n:?} step {k}", st.cases[i].t);
                a.show_reading(see(&s));
                a.update(serde_json::from_value(serde_json::json!({ "t": "ReadingOpen", "i": row["i"], "step": row["step"] })).unwrap());
                let arrow = a.response_value()["vm"]["sim"]["scene"]["arrow"].as_f64();
                let sim = a.sim.as_ref().expect("the simulator");
                opened += 1;
                if arrow != Some(0.0) { bad.push(format!("turned {who}")); continue; }
                let css = |q: &rubik_core::cube::Sticker| a.colours.var(&q.c.to_string(), sim.vk);
                let at = |p: V3, nn: V3| sim.states[0].iter().find(|q| q.p == p && q.n == nn).unwrap();
                for ((p, nn), cell) in cells().into_iter().zip(row["fig"]["cells"].as_array().unwrap()) {
                    if cell["fill"] != css(at(p, nn)) { bad.push(format!("colour {who} at {p:?} {nn:?}: {} for {}", css(at(p, nn)), cell["fill"])); break; }
                }
                for nn in [[0, 0, 1], [1, 0, 0]] {
                    let real = s.iter().find(|q| q.p == nn && q.n == nn).unwrap().c.to_string();
                    if css(at(nn, nn)) != a.data.colours[&real] { bad.push(format!("centre {who}")); break; }
                }
                a.update(Msg::SimBack);
            }
        }}
    }
    assert!(opened > 0);
    assert!(bad.is_empty(), "{} failures:\n{}", bad.len(), bad.join("\n"));
}

/// a button chosen in a reading row is the algorithm the simulator opens from that row's picture (the same as on the list card),
/// both when the photo is answered by a case and when it is answered look by look
#[test]
fn chosen_alternative_is_opened() {
    let mk = || { let (mut a, st) = open("adelf", "PLL"); a.update(Msg::Restore { method: None, tab: None, speed: None, main: Some(false) }); a.update(Msg::StageMain { stage: "PLL".into() }); (a, st) };
    let (a0, st) = mk();
    let mut checked = 0;
    for ci in 0..st.cases.len() { for turn in ["", "U'"] {
        let s = start(&a0, &st, ci, turn);
        let (mut a, _) = mk();
        a.show_reading(see(&s));
        let rows = a.response_value()["vm"]["reading"]["rows"].as_array().cloned().unwrap_or_default();
        for row in rows.iter().filter(|r| r["btns"].as_array().unwrap().len() >= 2) {
            let (i, n) = (idx(row), row["btns"].as_array().unwrap().len());
            let step = row["step"].as_u64().map(|x| x as usize);
            let mut seen: Vec<Vec<String>> = vec![];
            for k in 0..n {
                let (mut o, _) = mk();
                o.update(Msg::CardAlg { stage: "PLL".into(), i, k });
                o.update(Msg::CardClick { stage: "PLL".into(), i, key: true });
                let want = o.sim.as_ref().unwrap().tokens.clone();
                let (mut b, _) = mk();
                b.show_reading(see(&s));
                b.update(Msg::ReadingChoose { i, k });
                let _ = b.response_value();
                b.update(Msg::ReadingOpen { i, step });
                let got = b.sim.as_ref().unwrap().tokens.clone();
                assert_eq!(b.sim.as_ref().unwrap().title, row["btns"][k]["name"].as_str().unwrap(), "the title is the chosen button's");
                assert_eq!(o.sim.as_ref().unwrap().title, row["btns"][k]["name"].as_str().unwrap(), "the same from the list card");
                assert_eq!(got, want, "{} button {k} (start {})", st.cases[i].t, st.cases[ci].t);
                assert!(!seen.contains(&got), "{} button {k} plays the same moves as another button", st.cases[i].t);
                seen.push(got);
                checked += 1;
            }
        }
    }}
    assert!(checked > 0);
}
