//! Sticker model of the cube (same conventions as the PDF simulator): 54 stickers, each with the position of its
//! cubie (x, y, z in -1..1), its outward normal and its colour letter. A move turns the stickers that satisfy the
//! move's layer condition. The sticker list keeps its order (index = sticker id of the solved cube).

use crate::data::Data;

pub type V3 = [i8; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sticker {
    pub p: V3,
    pub n: V3,
    /// colour letter: Y W R O G B, or 'g' (not known / not part of the case)
    pub c: char,
    /// the colour revealed at the end of a case (rule 'simulador-revelar-cores-no-fim'), when the sticker is grey
    pub t: Option<char>,
}

pub type State = Vec<Sticker>;

pub const NORMS6: [V3; 6] = [[0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1], [1, 0, 0], [-1, 0, 0]];
pub const FACE_LETTERS: [char; 6] = ['U', 'D', 'F', 'B', 'R', 'L'];

pub fn dot(a: V3, b: V3) -> i32 { a[0] as i32 * b[0] as i32 + a[1] as i32 * b[1] as i32 + a[2] as i32 * b[2] as i32 }
pub fn skey(p: V3, n: V3) -> String { format!("{},{},{}|{},{},{}", p[0], p[1], p[2], n[0], n[1], n[2]) }
pub fn is_centre(s: &Sticker) -> bool { s.p == s.n }
pub fn face_idx(n: V3) -> usize { NORMS6.iter().position(|m| *m == n).unwrap() }

/// colour scheme in face order (U, D, F, B, R, L)
pub fn scheme6(d: &Data) -> [char; 6] {
    let mut out = ['g'; 6];
    for (i, f) in FACE_LETTERS.iter().enumerate() { out[i] = d.face_colour(*f); }
    out
}

pub fn solved_state(scheme: &[char; 6]) -> State {
    let mut st = vec![];
    for (fi, n) in NORMS6.iter().enumerate() {
        for x in -1..=1 { for y in -1..=1 { for z in -1..=1 {
            let p = [x, y, z];
            if dot(p, *n) == 1 { st.push(Sticker { p, n: *n, c: scheme[fi], t: None }); }
        }}}
    }
    st
}

pub fn rotv(v: V3, axis: V3, deg: i32) -> V3 {
    let k = (((deg / 90) % 4) + 4) % 4;
    let c = [1, 0, -1, 0][k as usize];
    let s = [0, 1, 0, -1][k as usize];
    let (v0, v1, v2) = (v[0] as i32, v[1] as i32, v[2] as i32);
    let (a0, a1, a2) = (axis[0] as i32, axis[1] as i32, axis[2] as i32);
    let cr = [a1 * v2 - a2 * v1, a2 * v0 - a0 * v2, a0 * v1 - a1 * v0];
    let d = (a0 * v0 + a1 * v1 + a2 * v2) * (1 - c);
    let a = [a0, a1, a2];
    let vv = [v0, v1, v2];
    let mut out = [0i8; 3];
    for i in 0..3 { out[i] = (vv[i] * c + cr[i] * s + a[i] * d) as i8; }
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Layer { Face(V3), Wide(V3), Slice(usize), All }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spec { pub axis: V3, pub deg: i32, pub layer: Layer }

impl Spec {
    pub fn cond(&self, p: V3) -> bool {
        match self.layer {
            Layer::Face(n) => dot(p, n) == 1,
            Layer::Wide(n) => dot(p, n) >= 0,
            Layer::Slice(i) => p[i] == 0,
            Layer::All => true,
        }
    }
}

fn face_turn(l: char) -> Option<V3> {
    Some(match l { 'R' => [1, 0, 0], 'L' => [-1, 0, 0], 'U' => [0, 1, 0], 'D' => [0, -1, 0], 'F' => [0, 0, 1], 'B' => [0, 0, -1], _ => return None })
}

pub fn spec(l: char) -> Option<Spec> {
    if let Some(n) = face_turn(l) { return Some(Spec { axis: n, deg: -90, layer: Layer::Face(n) }); }
    if "rludfb".contains(l) { let n = face_turn(l.to_ascii_uppercase())?; return Some(Spec { axis: n, deg: -90, layer: Layer::Wide(n) }); }
    Some(match l {
        'M' => Spec { axis: [1, 0, 0], deg: 90, layer: Layer::Slice(0) },
        'E' => Spec { axis: [0, 1, 0], deg: 90, layer: Layer::Slice(1) },
        'S' => Spec { axis: [0, 0, 1], deg: -90, layer: Layer::Slice(2) },
        'x' => Spec { axis: [1, 0, 0], deg: -90, layer: Layer::All },
        'y' => Spec { axis: [0, 1, 0], deg: -90, layer: Layer::All },
        'z' => Spec { axis: [0, 0, 1], deg: -90, layer: Layer::All },
        _ => return None,
    })
}

/// a move token (R, U', F2, Rw, r, M, x ...) -> its spec and quarter turns (1, 2 or -1)
pub fn parse_tok(t: &str) -> Option<(Spec, i32)> {
    let ch: Vec<char> = t.chars().collect();
    if ch.is_empty() { return None; }
    let (base, rest) = if ch.len() >= 2 && ch[1] == 'w' && "RLUDFB".contains(ch[0]) { (ch[0].to_ascii_lowercase(), &ch[2..]) } else { (ch[0], &ch[1..]) };
    let turns = match rest { [] => 1, ['2'] => 2, ['2', '\''] => -2, ['\''] => -1, _ => return None };
    Some((spec(base)?, turns))
}

pub fn apply_tok(state: &State, tok: &str) -> State {
    let Some((sp, turns)) = parse_tok(tok) else { return state.clone() };
    state.iter().map(|s| if sp.cond(s.p) {
        Sticker { p: rotv(s.p, sp.axis, sp.deg * turns), n: rotv(s.n, sp.axis, sp.deg * turns), c: s.c, t: s.t }
    } else { *s }).collect()
}

pub fn apply_seq<S: AsRef<str>>(state: &State, seq: &[S]) -> State {
    let mut st = state.clone();
    for t in seq { st = apply_tok(&st, t.as_ref()); }
    st
}

pub fn inv_tok(t: &str) -> String {
    // the way back turns the other way: X2 <-> X2', X <-> X'
    if t.ends_with("2'") { t[..t.len() - 1].to_string() } else if t.ends_with('2') { format!("{t}'") } else if let Some(x) = t.strip_suffix('\'') { x.to_string() } else { format!("{t}'") }
}
pub fn inv_seq(seq: &[String]) -> Vec<String> { seq.iter().rev().map(|t| inv_tok(t)).collect() }

pub fn rot_all(v: V3, r: &[&str]) -> V3 {
    let mut w = v;
    for t in r { let sp = spec(t.chars().next().unwrap()).unwrap(); w = rotv(w, sp.axis, sp.deg); }
    w
}

/// start state: standard orientation, such that running the algorithm solves the cube (up to the net whole-cube rotation);
/// `pre`: top-layer moves made before the inverse algorithm (the case as seen in a photo)
pub fn start_state(scheme: &[char; 6], seq: &[String], pre: &[String]) -> State {
    let solved = solved_state(scheme);
    let end = apply_seq(&solved, seq);
    let centre = |st: &State, c: char| st.iter().find(|s| s.c == c && s.p == s.n).map(|s| s.n).unwrap();
    let ny = centre(&end, scheme[0]);
    let nr = centre(&end, scheme[2]);
    // breadth-first over whole-cube rotations built from x and y
    let mut seqs: Vec<Vec<&str>> = vec![vec![]];
    let sig = |r: &[&str]| (rot_all([0, 1, 0], r), rot_all([0, 0, 1], r));
    let mut seen = vec![sig(&[])];
    let mut q: std::collections::VecDeque<Vec<&str>> = std::collections::VecDeque::from(vec![vec![]]);
    while let Some(r) = q.pop_front() {
        for g in ["x", "y"] {
            let mut nr2 = r.clone(); nr2.push(g);
            let s2 = sig(&nr2);
            if !seen.contains(&s2) { seen.push(s2); q.push_back(nr2.clone()); seqs.push(nr2); }
        }
    }
    let found = seqs.into_iter().find(|r| rot_all([0, 1, 0], r) == ny && rot_all([0, 0, 1], r) == nr).unwrap_or_default();
    let f = apply_seq(&solved, &found);
    apply_seq(&apply_seq(&f, pre), &inv_seq(seq))
}


/// top layer of a flat picture turned k quarter-turns clockwise (U)
pub fn rot_flat(d: &crate::data::Flat, k: usize) -> crate::data::Flat {
    let mut u = d.up.clone();
    let mut ring: Vec<String> = d.back.iter().cloned()
        .chain(d.right.iter().cloned())
        .chain(d.front.iter().rev().cloned())
        .chain(d.left.iter().rev().cloned()).collect();
    for _ in 0..k {
        u = (0..3).map(|r| (0..3).map(|c| u[2 - c][r].clone()).collect()).collect();
        let mut nr = ring[9..].to_vec(); nr.extend_from_slice(&ring[..9]); ring = nr;
    }
    crate::data::Flat {
        up: u,
        back: ring[0..3].to_vec(),
        right: ring[3..6].to_vec(),
        front: ring[6..9].iter().rev().cloned().collect(),
        left: ring[9..12].iter().rev().cloned().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SCH: [char; 6] = ['Y', 'W', 'R', 'O', 'G', 'B'];
    #[test]
    fn sexy_six_times_is_identity() {
        let s0 = solved_state(&SCH);
        let six: Vec<String> = (0..6).flat_map(|_| ["R", "U", "R'", "U'"].map(String::from)).collect();
        assert_eq!(apply_seq(&s0, &six), s0);
    }
    #[test]
    fn inverse_undoes() {
        let s0 = solved_state(&SCH);
        let seq: Vec<String> = "R U2 Rw' M x F' S E y z2 l".split(' ').map(String::from).collect();
        assert_eq!(apply_seq(&apply_seq(&s0, &seq), &inv_seq(&seq)), s0);
    }
}

/// the 27 stickers a photo shows (top, front and right faces) as (position, normal)
pub fn vis() -> Vec<(V3, V3)> {
    let mut v = vec![];
    for x in -1..=1i8 { for y in -1..=1i8 { for z in -1..=1i8 {
        if y == 1 { v.push(([x, y, z], [0, 1, 0])); }
        if z == 1 { v.push(([x, y, z], [0, 0, 1])); }
        if x == 1 { v.push(([x, y, z], [1, 0, 0])); }
    }}}
    v
}

/// the colour opposite another in a colour scheme
pub fn opp_of(c: char, scheme: &[char; 6]) -> char { let i = scheme.iter().position(|x| *x == c).unwrap_or(0); scheme[i ^ 1] }

pub fn rot_y(v: V3) -> V3 { [v[2], v[1], -v[0]] }

/// the six colour letters
pub const LETTERS: [char; 6] = ['Y', 'W', 'R', 'O', 'G', 'B'];

/// a rotation of the whole cube as a 3x3 matrix (rows); `mat_apply(m, v)` = the turn applied to v
pub type Mat = [[i8; 3]; 3];
pub const IDENT: Mat = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];
pub fn rot_mat(axis: V3, deg: i32) -> Mat {
    let mut m = [[0i8; 3]; 3];
    for c in 0..3 { let mut e = [0i8; 3]; e[c] = 1; let v = rotv(e, axis, deg); for r in 0..3 { m[r][c] = v[r]; } }
    m
}
pub fn mat_apply(m: &Mat, v: V3) -> V3 {
    let mut o = [0i8; 3];
    for r in 0..3 { o[r] = (0..3).map(|c| m[r][c] as i32 * v[c] as i32).sum::<i32>() as i8; }
    o
}
/// a first, then b
pub fn mat_mul(b: &Mat, a: &Mat) -> Mat {
    let mut m = [[0i8; 3]; 3];
    for r in 0..3 { for c in 0..3 { m[r][c] = (0..3).map(|k| b[r][k] as i32 * a[k][c] as i32).sum::<i32>() as i8; } }
    m
}
pub fn mat_t(a: &Mat) -> Mat { let mut m = [[0i8; 3]; 3]; for r in 0..3 { for c in 0..3 { m[r][c] = a[c][r]; } } m }

fn quarter_suffix(q: i32) -> &'static str { match q { 1 => "", 2 => "2", -2 => "2'", -1 | 3 => "'", _ => "" } }

/// a move written for a turned cube, as the move on the cube that did not turn: `inv` is the inverse of the turn so far.
/// The face (or slice, or axis) is the one `inv` takes the written one to; the sense of the turn is the same.
pub fn conj_tok(tok: &str, inv: &Mat) -> String {
    let Some((sp, turns)) = parse_tok(tok) else { return tok.to_string() };
    let letter = |n: V3| FACE_LETTERS[face_idx(n)];
    match sp.layer {
        Layer::Face(n) => format!("{}{}", letter(mat_apply(inv, n)), quarter_suffix(turns)),
        Layer::Wide(n) => format!("{}w{}", letter(mat_apply(inv, n)), quarter_suffix(turns)),
        Layer::Slice(_) => {
            let a = mat_apply(inv, sp.axis);
            let j = (0..3).find(|i| a[*i] != 0).unwrap();
            let sign = a[j] as i32;
            let (name, conv) = [('M', 1), ('E', 1), ('S', -1)][j];       // M and E turn like +90 about their axis, S like -90
            let q = sp.deg / 90 * turns * sign * conv;
            format!("{}{}", name, quarter_suffix(q))
        }
        Layer::All => tok.to_string(),
    }
}
