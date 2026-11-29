//! the percentage of every colour offered for the selected sticker(s), derived from the process that already decides
//! which colours are offered and in which order — nothing here changes that process:
//!  * filters (pass or not; they leave the colours offered at 100): the stage's photo rules, the legal pieces, the cube analysis
//!    (piece availability, parity), the 9 stickers per colour;
//!  * the colour already on the sticker is offered first (weight 4);
//!  * the photo's colour distance (the cost that ranks the colours; weight 3), never above a colour offered before it;
//!  * the order the process gives (weight 1), which keeps the final order exactly the offered one.
//! The mark of a colour is the weighted average of its marks; the percentage is its share among the colours offered.
//!
//! With a photo (`cost` given) the percentage is a posterior instead: evidence multiplies, it is not averaged.
//!   P(colour) ∝ exp(−K·cost) × (exp(−K·RULE_PEN) if the stage forbids it), over the colours offered.
//! The photo is the only evidence of the colour: the colour the reading already chose and the order it was offered in are
//! outcomes of that same evidence, so they are not counted again. A stage rule weighs RULE_PEN in the photo's own unit:
//! with two close colours far from the rest, the one the rule allows wins; only a photo that clearly prefers the other
//! one beats the rule. Without a photo (the simulator) the weighted average above is kept.
use crate::motor::pieces::LETTERS;
use crate::motor::reading::RULE_PEN;
use std::collections::BTreeSet;

pub struct Row { pub name: String, pub formula: String, pub applied: String, pub note: i32, pub w: String }
pub struct Odds { pub c: char, pub pct: i32, pub rows: Vec<Row> }
pub struct Filter { pub name: String, pub formula: String, pub applied: String }

const W_CUR: i32 = 4;
const W_PHOTO: i32 = 3;
const W_ORDER: i32 = 1;
/// steepness of the photo evidence: a cost gap of 1 multiplies the odds by e^K
const K_COST: f64 = 1.5;
/// weight (cost units) of a colour that cannot be there for a reason other than the stage's rule
const PIECE_PEN: f64 = 3.0;

/// `order`: the colours as the app offers them (this order is kept); `used`: stickers of a colour already placed elsewhere
/// Always the six colours, most likely first. `legal`: the colours that can be selected (the others still get their
/// percentage, they are only not offered). With a photo all six are scored; without one only the colours offered are,
/// the rest are 0.
pub fn odds(order: &[char], cur: Option<char>, cost: Option<&[f64; 6]>, allowed: Option<&BTreeSet<char>>, legal: Option<&[char]>, used: &dyn Fn(char) -> usize, filters: &[Filter], tx: &dyn Fn(&str) -> String) -> Vec<Odds> {
    if let Some(cs) = cost { return posterior(cs, allowed, legal.unwrap_or(order), used, filters, tx); }
    let mut v = weighted(order, cur, used, filters, tx);
    for c in LETTERS { if !v.iter().any(|o| o.c == c) { v.push(Odds { c, pct: 0, rows: vec![] }); } }
    v
}

fn weighted(order: &[char], cur: Option<char>, used: &dyn Fn(char) -> usize, filters: &[Filter], tx: &dyn Fn(&str) -> String) -> Vec<Odds> {
    let cost: Option<&[f64; 6]> = None;
    let n = order.len().max(1) as i32;
    let ci = |c: char| LETTERS.iter().position(|x| *x == c).unwrap_or(0);
    // photo marks: 100 / (1 + cost), never above the previous colour's (the first is the current colour: it does not count there)
    let mut photo: Vec<(i32, bool)> = vec![];
    if let Some(cs) = cost {
        let mut prev = 100;
        for (i, c) in order.iter().enumerate() {
            let own = (100.0 / (1.0 + cs[ci(*c)])).round() as i32;
            if i == 0 && cur == Some(*c) { photo.push((own, false)); continue; }
            let v = own.min(prev); photo.push((v, v < own)); prev = v;
        }
    }
    let mut rows_all: Vec<(f64, Vec<Row>)> = vec![];
    for (i, c) in order.iter().enumerate() {
        let mut rows = vec![];
        for f in filters { rows.push(Row { name: f.name.clone(), formula: f.formula.clone(), applied: f.applied.clone(), note: 100, w: tx("prob_filtro") }); }
        rows.push(Row { name: tx("prob_estoque"), formula: tx("prob_estoque_f"), applied: format!("{}÷9", used(*c)), note: 100, w: tx("prob_filtro") });
        let (mut num, mut den) = (0, 0);
        if let Some(cu) = cur {
            let n0 = if cu == *c { 100 } else { 0 };
            rows.push(Row { name: tx("prob_atual"), formula: tx("prob_atual_f"), applied: if cu == *c { "sim".into() } else { "não".into() }, note: n0, w: format!("×{W_CUR}") });
            num += n0 * W_CUR; den += W_CUR;
        }
        if cost.is_some() {
            let (v, clamped) = photo[i];
            let cs = cost.unwrap();
            rows.push(Row { name: tx("prob_foto"), formula: tx("prob_foto_f"), applied: format!("{}÷(1+{:.1}){}", 100, cs[ci(*c)], if clamped { " ≤ ant." } else { "" }), note: v, w: format!("×{W_PHOTO}") });
            num += v * W_PHOTO; den += W_PHOTO;
        }
        let pos = 100 * (n - i as i32) / n;
        rows.push(Row { name: tx("prob_ordem"), formula: tx("prob_ordem_f"), applied: format!("{}÷{}", n - i as i32, n), note: pos, w: format!("×{W_ORDER}") });
        num += pos * W_ORDER; den += W_ORDER;
        let applied = rows.iter().filter(|r| r.w.starts_with('×')).map(|r| format!("{}{}", r.note, r.w)).collect::<Vec<_>>().join("+");
        let score = num as f64 / den as f64;
        rows.push(Row { name: tx("prob_nota"), formula: tx("prob_nota_f"), applied: format!("({applied})÷{den}"), note: score.round() as i32, w: "=".into() });
        rows_all.push((score, rows));
    }
    let total: f64 = rows_all.iter().map(|r| r.0).sum();
    rows_all.into_iter().enumerate().map(|(i, (s, mut rows))| {
        let pct = if total > 0.0 { (100.0 * s / total).round() as i32 } else { (100.0 / n as f64).round() as i32 };
        rows.push(Row { name: tx("prob_percentual"), formula: tx("prob_percentual_f"), applied: format!("{}÷{}", s.round() as i32, total.round() as i32), note: pct, w: "%".into() });
        Odds { c: order[i], pct, rows }
    }).collect()
}

fn posterior(cs: &[f64; 6], allowed: Option<&BTreeSet<char>>, legal: &[char], used: &dyn Fn(char) -> usize, filters: &[Filter], tx: &dyn Fn(&str) -> String) -> Vec<Odds> {
    let ci = |c: char| LETTERS.iter().position(|x| *x == c).unwrap_or(0);
    let ruled = allowed.filter(|s| !s.is_empty());
    // a colour the stage forbids weighs RULE_PEN; one that cannot be there for another reason (pieces, cube) weighs more, but
    // a colour that is both counts only once: in a stage the pieces' limit is the same rule, so OLL and PLL agree
    let scored: Vec<(char, f64, f64, &str)> = LETTERS.iter().map(|c| {
        let photo = (-K_COST * cs[ci(*c)]).exp();
        let (w, why) = if ruled.map(|s| !s.contains(c)).unwrap_or(false) { (RULE_PEN, "proibida") } else if !legal.contains(c) { (PIECE_PEN, "impossível") } else { (0.0, "permitida") };
        (*c, photo, (-K_COST * w).exp(), why)
    }).collect();
    let total: f64 = scored.iter().map(|x| x.1 * x.2).sum();
    let mut out: Vec<Odds> = scored.iter().map(|(c, photo, rule, why)| {
        let mut rows = vec![];
        for f in filters { rows.push(Row { name: f.name.clone(), formula: f.formula.clone(), applied: f.applied.clone(), note: 100, w: tx("prob_filtro") }); }
        rows.push(Row { name: tx("prob_estoque"), formula: tx("prob_estoque_f"), applied: format!("{}÷9", used(*c)), note: 100, w: tx("prob_filtro") });
        rows.push(Row { name: tx("prob_foto"), formula: tx("prob_foto_f"), applied: format!("e^(−{K_COST}×{:.1})", cs[ci(*c)]), note: (100.0 * photo).round() as i32, w: "×".into() });
        rows.push(Row { name: tx("prob_regra"), formula: tx("prob_regra_f"), applied: why.to_string(), note: (100.0 * rule).round() as i32, w: "×".into() });
        let score = photo * rule;
        rows.push(Row { name: tx("prob_nota"), formula: tx("prob_nota_f"), applied: format!("{}%×{}%", (100.0 * photo).round() as i32, (100.0 * rule).round() as i32), note: (100.0 * score).round() as i32, w: "=".into() });
        let pct = if total > 0.0 { (100.0 * score / total).round() as i32 } else { 17 };
        rows.push(Row { name: tx("prob_percentual"), formula: tx("prob_percentual_f"), applied: format!("{:.0}÷{:.0}", 100.0 * score, 100.0 * total), note: pct, w: "%".into() });
        Odds { c: *c, pct, rows }
    }).collect();
    out.sort_by(|a, b| b.pct.cmp(&a.pct));          // most likely first (stable: ties keep the colour order)
    out
}
