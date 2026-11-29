//! The engine (`src/motor`) is the only place that knows rules and pieces. These tests fail if that leaks.
use std::fs;
fn src(f: &str) -> String { fs::read_to_string(format!("{}/src/{}", env!("CARGO_MANIFEST_DIR"), f)).unwrap() }

#[test]
fn pixel_and_view_modules_know_no_rules_or_pieces() {
    for f in ["photo.rs", "pose.rs", "grabcut.rs", "view.rs", "algtext.rs", "cube.rs"] {
        let s = src(f);
        assert!(!s.contains("\"foto-"), "{f} names a photo rule id: it belongs to the motor");
        assert!(!s.contains("motor::"), "{f} calls the motor: pixels and geometry must not depend on rules");
        assert!(!s.contains(".has("), "{f} queries rules: it belongs to the motor");
    }
}

#[test]
fn photo_rule_ids_are_read_only_inside_the_motor() {
    // app.rs may route a few, but never decide on photo rules itself again: the count may only go down
    let n = src("app.rs").matches("\"foto-").count();
    assert!(n <= 0, "app.rs reads {n} photo rule ids; move them into motor::reading");
}

#[test]
fn no_second_copy_of_small_helpers() {
    let all: Vec<String> = ["app.rs", "photo.rs", "pose.rs", "cube.rs", "motor/reading.rs", "motor/pieces.rs", "motor/solver.rs"].iter().map(|f| src(f)).collect();
    for def in ["fn vis(", "fn opp_of(", "fn rot_y(", "fn col_of(", "fn ban_for("] {
        let n: usize = all.iter().map(|s| s.matches(def).count()).sum();
        assert_eq!(n, 1, "{def} defined {n} times");
    }
}

// ---- the engine answers without any photo ----
use rubik_core::cube::{skey, solved_state, vis};
use rubik_core::motor::pieces::{analyse_cube, Col};
use rubik_core::motor::reading::{free_from_reading, Reading, Scheme};

#[test]
fn engine_deduces_hidden_cells_from_visible_ones() {
    let sch = Scheme { s: ['Y', 'W', 'G', 'B', 'R', 'O'] };
    let mut rd = Reading::default();
    for st in solved_state(&sch.s) { let k = skey(st.p, st.n); if vis().iter().any(|(p, n)| skey(*p, *n) == k) { rd.grid.insert(k, Some(st.c)); } }
    let (_st, n) = free_from_reading(&rd, &sch);
    assert!(n > 0, "the 27 visible cells of a solved cube settle some hidden ones");
}

#[test]
fn engine_rejects_an_impossible_cell() {
    let sch = Scheme { s: ['Y', 'W', 'G', 'B', 'R', 'O'] };
    let mut col: Col = solved_state(&sch.s).iter().map(|s| (skey(s.p, s.n), s.c)).collect();
    let k = skey([1, 1, 1], [0, 1, 0]);
    col.insert(k.clone(), 'R'); col.insert(skey([1, 1, 1], [1, 0, 0]), 'R');   // a corner with two reds
    assert!(!analyse_cube(&sch.s, &col, None).ok);
}
