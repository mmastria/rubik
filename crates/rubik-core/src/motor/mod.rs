//! THE engine. The only place that knows the rules: it reads the data (through `data`), the cube with its physical
//! facts (positions, colours), the method and the stage, and answers everything that follows from them: solutions,
//! the real piece set, colours certain / probable / impossible for each cell, recognised cases.
//! The shell (`app`) and the pixel reader (`photo`) only call it.
pub mod pieces;
pub mod solver;
pub mod method;
pub mod odds;
pub mod reading;

use crate::cube::{skey, State, Sticker, V3};
use crate::data::{Diagram, Rules};
use std::collections::HashMap;

/// stickers that are not part of the case are grey, as in the pictures
pub fn gray_out(rules: &Rules, stage: &str, d: &Diagram, par: &[([i8; 3], [i8; 3], char)], st: &State) -> State {
    let mut map: HashMap<String, char> = HashMap::new();
    match d {
        Diagram::Persp(list) => {
            // the picture is only a drawing (its greys, its solved layers, its light-grey destination are not part of the case).
            // The case defines the pair's pieces and the centres, and the stage its preconditions (cross...): nothing else is coloured in the simulator
            if rules.has(Some(stage), "simulador-caso-centros-e-pecas-definidos") {
                let cen = |n: V3| st.iter().find(|s| s.p == n && s.n == n).map(|s| s.c).unwrap_or('g');
                let sr = reading::StageRules { rules, stage: Some(stage) };
                // what the stage presupposes (F2L: the white cross, side stickers matching the centres) ...
                for (k, c) in reading::precondition_cells(&sr, &|n| cen(n), false, st) { map.insert(k, c); }
                // ... and the pair's pieces
                for (p, n, c) in par { map.insert(skey(*p, *n), *c); }
                return st.iter().map(|s| Sticker { c: if crate::cube::is_centre(s) { s.c } else { *map.get(&skey(s.p, s.n)).unwrap_or(&'g') }, ..*s }).collect();
            }
            for (p, n, c) in list { map.insert(skey(*p, *n), if "YWROGB".contains(*c) { *c } else { 'g' }); }
            st.iter().map(|s| Sticker { c: *map.get(&skey(s.p, s.n)).unwrap_or(&'g'), ..*s }).collect()
        }
        Diagram::Flat(f) => {
            let ch = |v: &String| v.chars().next().unwrap_or('g');
            for (r, row) in f.up.iter().enumerate() { for (i, v) in row.iter().enumerate() { map.insert(skey([i as i8 - 1, 1, r as i8 - 1], [0, 1, 0]), ch(v)); } }
            for (i, v) in f.back.iter().enumerate() { map.insert(skey([i as i8 - 1, 1, -1], [0, 0, -1]), ch(v)); }
            for (i, v) in f.front.iter().enumerate() { map.insert(skey([i as i8 - 1, 1, 1], [0, 0, 1]), ch(v)); }
            for (r, v) in f.left.iter().enumerate() { map.insert(skey([-1, 1, r as i8 - 1], [-1, 0, 0]), ch(v)); }
            for (r, v) in f.right.iter().enumerate() { map.insert(skey([1, 1, r as i8 - 1], [1, 0, 0]), ch(v)); }
            let reveal = rules.has(Some(stage), "simulador-revelar-cores-no-fim");
            st.iter().map(|s| match map.get(&skey(s.p, s.n)) {
                Some('g') => Sticker { c: 'g', t: if reveal { Some(s.c) } else { None }, ..*s },
                _ => *s,
            }).collect()
        }
    }
}
