//! Algorithm text: the lines of moves as shown (grouping, repeat counts, whole-cube turns in the side columns) and the
//! popular names of known sequences ('algs-gatilhos-nomeados'). The sequence of moves played by the simulator comes
//! from the same layout, each move pointing at the cell to highlight.

use crate::data::{Group, Slice, Trigger};
use crate::cube::inv_tok;
use serde::Serialize;

/// a pattern move as written with a modifier: X, X', X2, X2'
fn with_suffix(t: &str, k: &str) -> String {
    match k { "" => t.to_string(), "'" => inv_tok(t), _ => format!("{}{k}", t.trim_end_matches('\'')) }
}

/// the central slice two neighbouring moves turn together, if they do (either order: they commute)
fn slice_of(x: &str, y: &str, slices: &[Slice]) -> Option<String> {
    slices.iter().find_map(|s| ["", "'", "2", "2'"].into_iter().find_map(|k| {
        let (a, b) = (with_suffix(&s.a, k), with_suffix(&s.b, k));
        ((x == a && y == b) || (x == b && y == a)).then(|| format!("{}{k}", s.name))
    }))
}

/// a group with its optional popular name
#[derive(Clone, Debug, PartialEq)]
pub struct Named { pub g: Group, pub name: String, /// (start, length) of a named sequence inside a repeated group of loose moves + that sequence
    pub inner: Option<(usize, usize)> }

/// 'algs-gatilhos-nomeados': sequences with a popular name become a bracketed line of their own with the name at the right.
/// Only the display changes (same moves, same order). Repeated groups (n x) are named only when they ARE the sequence;
/// the other groups are read as one stream between whole-cube turns, so a sequence split over two brackets is still found.
pub fn name_triggers(groups: &[Group], triggers: &[Trigger], on: bool) -> Vec<Named> {
    if !on { return groups.iter().map(|g| Named { g: g.clone(), name: String::new(), inner: None }).collect(); }
    legend_brackets(find_names(groups, triggers))
}

/// Parentheses only around a named sequence (or its mirror). A repeated group that IS the named sequence keeps those
/// parentheses (no square brackets); a repeated group of loose moves, or loose moves + a named sequence, takes square
/// brackets (the named part keeps its own parentheses inside); a group that is not repeated and has no name loses its
/// parentheses but stays one line. Braces go like any other group.
fn legend_brackets(mut v: Vec<Named>) -> Vec<Named> {
    for n in &mut v {
        let bracket = n.g.0 == "(" || n.g.0 == "{";
        if !bracket { continue; }
        n.g.0 = if n.g.2 > 1 { if !n.name.is_empty() && n.inner.is_none() { "(" } else { "[" } } else if !n.name.is_empty() { "(" } else { "-" }.into();
    }
    v
}

/// the two moves that turn a central slice are written as the slice (M, E, S). Applied to the lines as shown (after the
/// popular names), so it only joins moves of one line: those of different lines are different parts of the algorithm
/// and stay as they are. The rows of 5 of a long line are only drawn apart, not different lines.
pub fn central_slices(lines: &mut [Named], slices: &[Slice]) {
    for n in lines {
        let old = std::mem::take(&mut n.g.1);
        let mut inner = n.inner;
        let mut i = 0;
        while i < old.len() {
            // never across the edge of a named sequence inside the line
            let edge = n.inner.map(|(s, l)| i + 1 == s || i + 1 == s + l).unwrap_or(false);
            match old.get(i + 1).filter(|_| !edge).and_then(|next| slice_of(&old[i], next, slices)) {
                Some(m) => {
                    if let (Some((s, _)), Some(x)) = (n.inner, inner.as_mut()) { if i < s { x.0 -= 1; } }
                    n.g.1.push(m); i += 2;
                }
                None => { n.g.1.push(old[i].clone()); i += 1; }
            }
        }
        n.inner = inner;
    }
}

fn find_names(groups: &[Group], triggers: &[Trigger]) -> Vec<Named> {
    if triggers.is_empty() { return groups.iter().map(|g| Named { g: g.clone(), name: String::new(), inner: None }).collect(); }
    let mut out: Vec<Named> = vec![];
    let mut run: Vec<(String, usize)> = vec![];          // (move, index of its source group)
    let flush = |run: &mut Vec<(String, usize)>, out: &mut Vec<Named>| {
        if run.is_empty() { return; }
        let n = run.len();
        let mut hit: Vec<Option<usize>> = vec![None; n];   // trigger index
        let mut i = 0;
        while i < n {
            if let Some(ti) = triggers.iter().position(|t| i + t.seq.len() <= n && t.seq.iter().enumerate().all(|(j, x)| run[i + j].0.replace("2'", "2") == *x)) {     // X2' and X2 are the same move for the names
                for j in 0..triggers[ti].seq.len() { hit[i + j] = Some(ti); }
                i += triggers[ti].seq.len();
            } else { i += 1; }
        }
        if hit.iter().all(|h| h.is_none()) {
            let mut seen: Vec<usize> = vec![];
            for (_, gi) in run.iter() { if !seen.contains(gi) { seen.push(*gi); } }
            for gi in seen { out.push(Named { g: groups[gi].clone(), name: String::new(), inner: None }); }
            run.clear();
            return;
        }
        let pre = groups[run[0].1].3.clone();
        let post = groups[run[n - 1].1].4.clone();
        let mut pieces: Vec<Named> = vec![];
        let mut i = 0;
        while i < n {
            if let Some(ti) = hit[i] {
                let l = triggers[ti].seq.len();
                pieces.push(Named { g: Group("(".into(), run[i..i + l].iter().map(|r| r.0.clone()).collect(), 1, vec![], vec![]), name: triggers[ti].name.clone(), inner: None });
                i += l;
                continue;
            }
            let mut j = i;
            while j < n && hit[j].is_none() && run[j].1 == run[i].1 { j += 1; }
            let g = &groups[run[i].1];
            let toks: Vec<String> = run[i..j].iter().map(|r| r.0.clone()).collect();
            let kind = if toks.len() == g.1.len() { g.0.clone() } else { "l".into() };
            pieces.push(Named { g: Group(kind, toks, 1, vec![], vec![]), name: String::new(), inner: None });
            i = j;
        }
        pieces[0].g.3 = pre;
        let last = pieces.len() - 1;
        pieces[last].g.4 = post;
        out.extend(pieces);
        run.clear();
    };
    for (gi, g) in groups.iter().enumerate() {
        if g.1.is_empty() { flush(&mut run, &mut out); out.push(Named { g: g.clone(), name: String::new(), inner: None }); continue; }   // only cube turns
        if g.is_bracket() && g.2 > 1 {
            flush(&mut run, &mut out);
            let name = triggers.iter().find(|t| t.seq == g.1).map(|t| t.name.clone()).unwrap_or_default();
            // not the whole sequence, but one with a name inside it (the longest first): loose moves + the named sequence
            let inner = if !name.is_empty() { None } else {
                triggers.iter().find_map(|t| { let l = t.seq.len(); (0..=g.1.len().saturating_sub(l)).find(|i| l > 0 && i + l <= g.1.len() && g.1[*i..*i + l] == t.seq[..]).map(|i| (i, l, t.name.clone())) })
            };
            match inner {
                Some((i, l, nm)) => out.push(Named { g: g.clone(), name: nm, inner: Some((i, l)) }),
                None => out.push(Named { g: g.clone(), name, inner: None }),
            }
            continue;
        }
        if !g.3.is_empty() { flush(&mut run, &mut out); }
        for t in &g.1 { run.push((t.clone(), gi)); }
        if !g.4.is_empty() { flush(&mut run, &mut out); }
    }
    flush(&mut run, &mut out);
    out
}

/// one cell holding a move (an id the shell gives to the span it draws)
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Cell { pub id: usize, pub tok: String, #[serde(skip_serializing_if = "is_false")] pub off: bool }
fn is_false(b: &bool) -> bool { !*b }

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Row {
    pub pre: Vec<Cell>,
    /// "(" (named sequence) / "[" (repeated) / "{" for a bracketed line, "" otherwise
    pub open: String,
    pub moves: Vec<Cell>,
    pub close: String,
    pub mul: u32,
    pub post: Vec<Cell>,
    pub name: String,
    /// (start, length) of the moves of a named sequence inside a repeated group: drawn with its own parentheses
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inner: Option<(usize, usize)>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct AlgLayout {
    pub rows: Vec<Row>,
    pub n_move: usize,
    pub has_grp: bool,
    pub has_mul: bool,
    pub has_post: bool,
    pub name_len: usize,
}

/// a move of the sequence played: the token, the cell it lights, its line
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct SeqItem { pub tok: String, pub cell: usize, pub line: usize }

/// layout of the lines: [turn before] [open bracket] [up to 8 move columns] [close bracket] [repeat count] [turn after] [name]
pub fn layout(groups: &[Named], first_cell: usize) -> (AlgLayout, Vec<SeqItem>) {
    struct R { kind: String, grp: bool, cnt: u32, nm: String, toks: Vec<String>, pre: Vec<String>, post: Vec<String>, inner: Option<(usize, usize)> }
    let mut rows: Vec<R> = vec![];
    for n in groups {
        let g = &n.g;
        let grp = g.is_bracket();
        let parts: Vec<Vec<String>> = if grp || g.0 == "-" { vec![g.1.clone()] } else { g.1.chunks(5).map(|c| c.to_vec()).collect() };
        let parts = if parts.is_empty() { vec![vec![]] } else { parts };
        let last = parts.len() - 1;
        for (ri, toks) in parts.into_iter().enumerate() {
            rows.push(R { kind: g.0.clone(), grp, cnt: g.2, nm: n.name.clone(), inner: if grp { n.inner } else { None }, toks, pre: if ri == 0 { g.3.clone() } else { vec![] }, post: if ri == last { g.4.clone() } else { vec![] } });
        }
    }
    let n_move = rows.iter().map(|r| r.toks.len()).max().unwrap_or(0).max(1);
    let has_grp = rows.iter().any(|r| r.grp);
    let has_mul = rows.iter().any(|r| r.grp && r.cnt > 1);
    let has_post = rows.iter().any(|r| !r.post.is_empty());
    let name_len = rows.iter().map(|r| r.nm.chars().count()).max().unwrap_or(0);
    let mut cell = first_cell;
    let mut seq = vec![];
    let mut out = vec![];
    for (line, r) in rows.iter().enumerate() {
        let mut mk = |t: &String| { let c = Cell { id: cell, tok: t.clone(), off: false }; cell += 1; c };
        let pre: Vec<Cell> = r.pre.iter().map(&mut mk).collect();
        let moves: Vec<Cell> = r.toks.iter().map(&mut mk).collect();
        let post: Vec<Cell> = r.post.iter().map(&mut mk).collect();
        for c in &pre { seq.push(SeqItem { tok: c.tok.clone(), cell: c.id, line }); }
        let reps = if r.grp { r.cnt.max(1) } else { 1 };
        for _ in 0..reps { for c in &moves { seq.push(SeqItem { tok: c.tok.clone(), cell: c.id, line }); } }
        for c in &post { seq.push(SeqItem { tok: c.tok.clone(), cell: c.id, line }); }
        out.push(Row {
            pre, moves, post,
            open: if r.grp { r.kind.clone() } else { String::new() },
            close: if r.grp { match r.kind.as_str() { "(" => ")", "[" => "]", _ => "}" }.into() } else { String::new() },
            mul: if r.grp && r.cnt > 1 { r.cnt } else { 0 },
            name: r.nm.clone(),
            inner: r.inner,
        });
    }
    (AlgLayout { rows: out, n_move, has_grp, has_mul, has_post, name_len }, seq)
}

/// the moves of a case, in the order played
pub fn flat_moves(groups: &[Group]) -> Vec<String> {
    let mut out = vec![];
    for g in groups {
        out.extend(g.3.iter().cloned());
        let reps = if g.is_bracket() { g.2.max(1) } else { 1 };
        for _ in 0..reps { out.extend(g.1.iter().cloned()); }
        out.extend(g.4.iter().cloned());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn g(k: &str, t: &str, n: u32) -> Group { Group(k.into(), t.split_whitespace().map(String::from).collect(), n, vec![], vec![]) }
    fn trig() -> Vec<Trigger> {
        let mut v = vec![
            Trigger { name: "Sune".into(), seq: "R U R' U R U2 R'".split(' ').map(String::from).collect() },
            Trigger { name: "Fruruf".into(), seq: "F R U R' U' F'".split(' ').map(String::from).collect() },
            Trigger { name: "sexy-move".into(), seq: "R U R' U'".split(' ').map(String::from).collect() },
            Trigger { name: "sledge".into(), seq: "R' F R F'".split(' ').map(String::from).collect() },
        ];
        v.sort_by(|a, b| b.seq.len().cmp(&a.seq.len()));
        v
    }
    fn slices() -> Vec<Slice> {
        [("M", "Rw' R"), ("M", "Lw L'"), ("E", "Dw D'"), ("E", "Uw' U"), ("S", "Fw F'"), ("S", "Bw' B")].iter()
            .map(|(n, p)| { let (a, b) = p.split_once(' ').unwrap(); Slice { name: n.to_string(), a: a.into(), b: b.into() } }).collect()
    }
    fn shown(gs: &[Group], t: &[Trigger]) -> Vec<Named> { let mut v = name_triggers(gs, t, true); central_slices(&mut v, &slices()); v }
    fn cs(t: &str) -> String { shown(&[g("l", t, 1)], &[])[0].g.1.join(" ") }
    #[test]
    fn two_moves_become_the_central_slice() {
        assert_eq!(cs("Rw' R"), "M");
        assert_eq!(cs("R Rw'"), "M");                       // the two turn about the same axis: either order
        assert_eq!(cs("Rw R'"), "M'");
        assert_eq!(cs("Rw2 R2"), "M2");
        assert_eq!(cs("Rw2' R2'"), "M2'");
        assert_eq!(cs("Lw L'"), "M");
        assert_eq!(cs("Dw D' Dw' D"), "E E'");
        assert_eq!(cs("Uw' U"), "E");
        assert_eq!(cs("F' Fw"), "S");
        assert_eq!(cs("Bw' B"), "S");
        assert_eq!(cs("U Rw' R U'"), "U M U'");
        // not a slice: same sense, different amounts, opposite faces
        assert_eq!(cs("Rw R"), "Rw R");
        assert_eq!(cs("R2 Rw'"), "R2 Rw'");
        assert_eq!(cs("R L'"), "R L'");
    }
    #[test]
    fn slices_never_join_two_lines() {
        let r = shown(&[g("(", "Rw U Rw'", 1), g("(", "R U R'", 1)], &[]);
        assert_eq!(r.iter().map(|n| n.g.1.join(" ")).collect::<Vec<_>>(), ["Rw U Rw'", "R U R'"]);
        // one line of loose moves is split in rows of 5 only on screen: the pair is still found across that break
        assert_eq!(cs("U U U U Rw' R U"), "U U U U M U");
        // a named sequence takes its moves first: what is left outside it is another line
        let r = shown(&[g("l", "F R U R' U'", 1), g("l", "F' Fw", 1)], &trig());
        assert_eq!(r.iter().map(|n| n.g.1.join(" ")).collect::<Vec<_>>(), ["F R U R' U' F'", "Fw"]);
    }
    #[test]
    fn sune_split_over_brackets() {
        let gs = vec![g("(", "R U R'", 1), g("(", "U R U2 R'", 1)];
        let n = name_triggers(&gs, &trig(), true);
        assert_eq!(n.len(), 1);
        assert_eq!(n[0].name, "Sune");
        assert_eq!(flat_moves(&n.iter().map(|x| x.g.clone()).collect::<Vec<_>>()), flat_moves(&gs));
    }
    #[test]
    fn longest_wins_and_repeat() {
        let gs = vec![g("(", "F R U R' U' F'", 1), g("(", "R U R' U'", 3)];
        let n = name_triggers(&gs, &trig(), true);
        assert_eq!(n[0].name, "Fruruf");
        assert_eq!(n[1].name, "sexy-move");
        assert_eq!(n[1].g.2, 3);
    }
    #[test]
    fn mirror_names_and_brackets_of_the_legend() {
        use crate::data::mirror_move;
        assert_eq!("R U R' U'".split(' ').map(mirror_move).collect::<Vec<_>>().join(" "), "L' U' L U");
        assert_eq!("U R U' R'".split(' ').map(mirror_move).collect::<Vec<_>>().join(" "), "U' L' U L");
        let mut t = trig();
        t.push(Trigger { name: "sexy reverso".into(), seq: "U R U' R'".split(' ').map(String::from).collect() });
        t.push(Trigger { name: "sexy reverso esquerda".into(), seq: "U' L' U L".split(' ').map(String::from).collect() });
        // a named sequence split over two lines is one parenthesised group, after the loose move before it
        let gs = vec![g("l", "U'", 1), g("(", "L' U L", 1)];
        let n = name_triggers(&gs, &t, true);
        assert_eq!(n.len(), 1); assert_eq!(n[0].name, "sexy reverso esquerda"); assert_eq!(n[0].g.0, "(");
        assert_eq!(n[0].g.1.join(" "), "U' L' U L");
        // a group with no name loses its parentheses (one line); a repeated one takes square brackets
        let gs = vec![g("(", "R' U2 R", 1), g("(", "F D F'", 3)];
        let n = name_triggers(&gs, &t, true);
        assert_eq!(n[0].g.0, "-"); assert_eq!(n[1].g.0, "["); assert_eq!(n[1].g.2, 3);
        let (lay, _) = layout(&n, 0);
        assert_eq!(lay.rows[0].open, ""); assert_eq!((lay.rows[1].open.as_str(), lay.rows[1].close.as_str()), ("[", "]"));
    }
    #[test]
    fn repeats_keep_the_named_parentheses_and_braces_go() {
        let mut t = trig();
        t.push(Trigger { name: "Niklas".into(), seq: "R U' L' U R' U' L".split(' ').map(String::from).collect() });
        t.sort_by(|a, b| b.seq.len().cmp(&a.seq.len()));
        // a repeated group that IS a named sequence keeps its parentheses (no square brackets), with the name
        let n = name_triggers(&[g("(", "R U R' U'", 3)], &t, true);
        assert_eq!((n[0].g.0.as_str(), n[0].g.2, n[0].name.as_str(), n[0].inner), ("(", 3, "sexy-move", None));
        // loose moves + a named sequence, repeated: square brackets around the whole, the named part keeps its own
        let n = name_triggers(&[g("(", "U R U' L' U R' U' L", 2)], &t, true);
        assert_eq!((n[0].g.0.as_str(), n[0].name.as_str(), n[0].inner), ("[", "Niklas", Some((1, 7))));
        let (lay, _) = layout(&n, 0);
        assert_eq!(lay.rows[0].inner, Some((1, 7))); assert_eq!(lay.rows[0].mul, 2);
        // repeated and unnamed: square brackets only
        let n = name_triggers(&[g("(", "R U2 R' U'", 2)], &t, true);
        assert_eq!((n[0].g.0.as_str(), n[0].name.as_str(), n[0].inner), ("[", "", None));
        // braces become a plain line
        let n = name_triggers(&[g("{", "D U'", 1)], &t, true);
        assert_eq!(n[0].g.0, "-");
    }
}
