//! What the pictures show, with final colours: the flat top view (OLL / PLL), the 3D sticker list (F2L) and the
//! palette of the 3D cube. Colour variation k: the four side colours shifted k places (same cube, other colours).

use crate::cube::{rot_flat, State};
use crate::data::{Data, Diagram, Flat};
use serde::Serialize;
use serde_json::{json, Value};

pub struct Colours { pub sides: [char; 4], pub table: std::collections::HashMap<String, String>, pub scheme: std::collections::HashMap<char, char> }

impl Colours {
    pub fn new(d: &Data) -> Self {
        let f = |c: char| d.face_colour(c);
        Colours { sides: [f('F'), f('R'), f('B'), f('L')], table: d.colours.clone(), scheme: d.scheme.clone() }
    }
    /// css colour of a code under variation k
    pub fn var(&self, code: &str, k: usize) -> String {
        let ch = code.chars().next().unwrap_or('g');
        let key = match self.sides.iter().position(|s| *s == ch) {
            Some(i) if k % 4 != 0 && code.len() == 1 => self.sides[(i + k) % 4].to_string(),
            _ => code.to_string(),
        };
        self.table.get(&key).cloned().unwrap_or_else(|| "#808080".into())
    }
    /// colours of the 3D cube's materials (Y W R O G B g l corpo) under variation k
    pub fn palette(&self, k: usize) -> Value {
        let mut m = serde_json::Map::new();
        for code in self.table.keys() { m.insert(code.clone(), Value::String(self.var(code, k))); }
        Value::Object(m)
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Cell {
    pub x: f64,
    pub y: f64,
    pub fill: String,
    /// lighter fill inside the ring of a marked sticker
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mark: Option<String>,
}

/// a case's picture under colour variation `vk` (stickers) / `bk` (the four bars), top layer turned `turns` times
pub fn diagram_vm(c: &Colours, d: &Diagram, vk: usize, bk: Option<&[char; 4]>, bkk: usize, turns: usize) -> Value {
    match d {
        Diagram::Persp(list) => {
            let st: Vec<Value> = list.iter().filter(|(_, n, _)| n[1] != -1)
                .map(|(p, n, code)| json!({ "p": p, "n": n, "fill": c.var(&code.to_string(), vk) })).collect();
            json!({ "kind": "persp", "stickers": st, "body": c.var("corpo", 0) })
        }
        Diagram::Flat(f0) => {
            let f: Flat = if turns % 4 != 0 { rot_flat(f0, turns % 4) } else { f0.clone() };
            const G: f64 = 0.208;
            let mut cells = vec![];
            for (r, row) in f.up.iter().enumerate() { for (i, v) in row.iter().enumerate() { cells.push(Cell { x: i as f64, y: r as f64, fill: c.var(v, vk), mark: None }); } }
            for (i, v) in f.back.iter().enumerate() { cells.push(Cell { x: i as f64, y: -1.0 - G, fill: c.var(v, vk), mark: None }); }
            for (i, v) in f.front.iter().enumerate() { cells.push(Cell { x: i as f64, y: 3.0 + G, fill: c.var(v, vk), mark: None }); }
            for (r, v) in f.left.iter().enumerate() { cells.push(Cell { x: -1.0 - G, y: r as f64, fill: c.var(v, vk), mark: None }); }
            for (r, v) in f.right.iter().enumerate() { cells.push(Cell { x: 3.0 + G, y: r as f64, fill: c.var(v, vk), mark: None }); }
            // bars: the centres of the four sides (B F L R), from photo letters or shifted like the stickers
            let bar = |face: char, i: usize| match bk {
                Some(letters) => c.table.get(&letters[i].to_string()).cloned().unwrap_or_default(),
                None => c.var(&c.scheme.get(&face).copied().unwrap_or('g').to_string(), bkk),
            };
            json!({ "kind": "flat", "cells": cells, "bars": { "B": bar('B', 0), "F": bar('F', 1), "L": bar('L', 2), "R": bar('R', 3) }, "arrow": turns % 4 })
        }
    }
}

/// the 3D cube: stickers with their colour code (the palette gives the css colour) and the colour revealed at the end
pub fn scene_stickers(st: &State) -> Value {
    Value::Array(st.iter().map(|s| {
        let mut o = json!({ "p": s.p, "n": s.n, "c": s.c.to_string() });
        if let Some(t) = s.t { o["t"] = Value::String(t.to_string()); }
        o
    }).collect())
}

/// a css colour #RRGGBB taken 55% of the way to white
fn lighter(css: &str) -> String {
    let Some(n) = css.strip_prefix('#').filter(|h| h.len() == 6).and_then(|h| u32::from_str_radix(h, 16).ok()) else { return css.into() };
    let up = |s: u32| { let c = f64::from((n >> s) & 255); (c + (255.0 - c) * 0.55).round() as u32 };
    format!("#{:02x}{:02x}{:02x}", up(16), up(8), up(0))
}

/// the cells of a flat picture, each with whether `mask` ("1") chooses it; the mask turns with the top layer like the picture
fn masked_cells(fig: &mut Value, mask: &Flat, turns: usize, mut f: impl FnMut(&mut Value, bool)) {
    let m = rot_flat(mask, turns % 4);
    let order = m.up.iter().flatten().chain(&m.back).chain(&m.front).chain(&m.left).chain(&m.right);      // the cells' order
    let Some(cells) = fig["cells"].as_array_mut() else { return };
    for (cell, on) in cells.iter_mut().zip(order) { f(cell, on == "1"); }
}

/// mark the chosen stickers (ring and lighter middle)
pub fn mark_cells(fig: &mut Value, mask: &Flat, turns: usize) {
    masked_cells(fig, mask, turns, |cell, on| if on { cell["mark"] = Value::String(lighter(cell["fill"].as_str().unwrap_or(""))); });
}

/// hatch, in `grey`, every coloured sticker that is not chosen (a grey one stays as it is)
pub fn hatch_cells(fig: &mut Value, mask: &Flat, turns: usize, grey: &str) {
    masked_cells(fig, mask, turns, |cell, on| if !on && cell["fill"].as_str() != Some(grey) { cell["hatch"] = Value::String(grey.into()); });
}
