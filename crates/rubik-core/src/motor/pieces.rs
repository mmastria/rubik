//! The real piece set: 8 corners, 12 edges and 6 centres, each piece used once. Cubelet model after Eigencube
//! (github.com/smolkaj/eigencube, Apache-2.0): a piece is its home vector, its state a rotation matrix; a full state
//! is solvable exactly when corner twists add to 0 mod 3, edge flips to 0 mod 2 and corner / edge permutations
//! have the same parity. Exact analysis of a partly coloured cube: the colours each sticker can still have.

use crate::cube::{dot, face_idx, skey, V3, NORMS6};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::OnceLock;

pub type M3 = [[i8; 3]; 3];

pub fn mulv(m: &M3, v: V3) -> V3 {
    let mut o = [0i8; 3];
    for i in 0..3 { o[i] = m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2]; }
    o
}
pub fn mulvt(m: &M3, v: V3) -> V3 {
    let mut o = [0i8; 3];
    for i in 0..3 { o[i] = m[0][i] * v[0] + m[1][i] * v[1] + m[2][i] * v[2]; }
    o
}

#[derive(Clone, Copy, Debug)]
pub struct OEntry { pub pi: usize, pub o: u8 }

pub struct Tables {
    pub rot24: Vec<M3>,
    /// homes[0] = corners (3 non-zero coords), homes[1] = edges
    pub homes: [Vec<V3>; 2],
    pub idi: usize,
    /// otab[type][hid][mi]: where the piece goes and its twist / flip
    pub otab: [Vec<Vec<OEntry>>; 2],
}

pub fn ti(t: u8) -> usize { if t == 3 { 0 } else { 1 } }

pub fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let perms = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
        let mut rot24 = vec![];
        for pm in perms { for a in [1i8, -1] { for b in [1i8, -1] { for c in [1i8, -1] {
            let mut m = [[0i8; 3]; 3];
            m[0][pm[0]] = a; m[1][pm[1]] = b; m[2][pm[2]] = c;
            let det = m[0][0] as i32 * (m[1][1] as i32 * m[2][2] as i32 - m[1][2] as i32 * m[2][1] as i32)
                - m[0][1] as i32 * (m[1][0] as i32 * m[2][2] as i32 - m[1][2] as i32 * m[2][0] as i32)
                + m[0][2] as i32 * (m[1][0] as i32 * m[2][1] as i32 - m[1][1] as i32 * m[2][0] as i32);
            if det == 1 { rot24.push(m); }
        }}}}
        let mut homes: [Vec<V3>; 2] = [vec![], vec![]];
        for x in -1..=1i8 { for y in -1..=1i8 { for z in -1..=1i8 {
            let t = [x, y, z].iter().filter(|v| **v != 0).count();
            if t == 3 { homes[0].push([x, y, z]); } else if t == 2 { homes[1].push([x, y, z]); }
        }}}
        let idm: M3 = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];
        let idi = rot24.iter().position(|m| *m == idm).unwrap();
        let axis_of = |v: V3| if v[0] != 0 { 0 } else if v[1] != 0 { 1 } else { 2 };
        let mut otab: [Vec<Vec<OEntry>>; 2] = [vec![], vec![]];
        for t in 0..2 {
            for h in homes[t].iter() {
                let row = rot24.iter().map(|m| {
                    let q = mulv(m, *h);
                    let pi = homes[t].iter().position(|x| *x == q).unwrap();
                    let o = if t == 0 {
                        let a = axis_of(mulv(m, [0, h[1], 0]));
                        let c0 = if a == 1 { 0 } else if a == 2 { 1 } else { 2 };
                        let sg = q[0] as i32 * q[1] as i32 * q[2] as i32;
                        if sg > 0 { c0 } else { (3 - c0) % 3 }
                    } else {
                        let a = axis_of(mulv(m, if h[1] != 0 { [0, h[1], 0] } else { [0, 0, h[2]] }));
                        if a == (if q[1] != 0 { 1 } else { 2 }) { 0 } else { 1 }
                    };
                    OEntry { pi, o }
                }).collect();
                otab[t].push(row);
            }
        }
        Tables { rot24, homes, idi, otab }
    })
}

pub fn parity_of(perm: &[usize]) -> usize {
    let mut seen = vec![false; perm.len()];
    let mut cyc = 0;
    for i in 0..perm.len() {
        if seen[i] { continue; }
        cyc += 1;
        let mut j = i;
        while !seen[j] { seen[j] = true; j = perm[j]; }
    }
    (perm.len() - cyc) & 1
}

/// colour of the face with normal n in the colour scheme
pub fn colour_of(scheme: &[char; 6], n: V3) -> char { scheme[face_idx(n)] }

/// colour map of a cube: sticker key -> known colour (absent = not known)
pub type Col = HashMap<String, char>;

#[derive(Clone, Debug)]
pub struct CentreScheme { pub cen: [Option<char>; 6], pub turns: Vec<[char; 6]> }

/// colours of the six centres for every turn of the scheme that agrees with the known centres
pub fn centre_scheme(scheme: &[char; 6], col: &Col) -> Option<CentreScheme> {
    let t = tables();
    let known: Vec<Option<char>> = NORMS6.iter().map(|n| col.get(&skey(*n, *n)).copied()).collect();
    let turns: Vec<[char; 6]> = t.rot24.iter().map(|m| {
        let mut c = ['g'; 6];
        for (i, n) in NORMS6.iter().enumerate() { c[i] = colour_of(scheme, mulvt(m, *n)); }
        c
    }).filter(|c| c.iter().enumerate().all(|(i, l)| known[i].map(|k| k == *l).unwrap_or(true))).collect();
    if turns.is_empty() { return None; }
    let mut cen = [None; 6];
    for i in 0..6 { if turns.iter().all(|c| c[i] == turns[0][i]) { cen[i] = Some(turns[0][i]); } }
    Some(CentreScheme { cen, turns })
}

#[derive(Clone, Debug)]
pub struct Opt { pub piece: u8, pub t: u8, pub hid: usize, pub mi: usize, pub l: Vec<char> }

#[derive(Clone, Debug)]
pub struct Slot { pub p: V3, pub t: u8, pub idx: usize, pub ns: Vec<V3>, pub keys: Vec<String>, pub raw: Vec<Opt>, pub opts: Vec<Opt> }

pub fn piece_id(t: u8, hid: usize) -> u8 { if t == 3 { hid as u8 } else { 8 + hid as u8 } }

/// one slot per corner / edge position: every (piece, turn) that can sit there and the colours it shows on the slot's stickers
pub fn piece_slots(cen: &[char; 6]) -> Vec<Slot> {
    let tb = tables();
    let mut slots = vec![];
    for (tix, t) in [(0usize, 3u8), (1, 2)] {
        for (idx, q) in tb.homes[tix].iter().enumerate() {
            let ns: Vec<V3> = NORMS6.iter().filter(|n| dot(**n, *q) == 1).copied().collect();
            let mut raw = vec![];
            for (hid, h) in tb.homes[tix].iter().enumerate() {
                for (mi, m) in tb.rot24.iter().enumerate() {
                    if mulv(m, *h) != *q { continue; }
                    raw.push(Opt { piece: piece_id(t, hid), t, hid, mi, l: ns.iter().map(|n| cen[face_idx(mulvt(m, *n))]).collect() });
                }
            }
            let keys = ns.iter().map(|n| skey(*q, *n)).collect();
            slots.push(Slot { p: *q, t, idx, ns, keys, opts: raw.clone(), raw });
        }
    }
    slots
}

/// naked / hidden singles over the slots
pub fn propagate_slots(slots: &mut [Slot]) -> bool {
    let mut ch = true;
    while ch {
        ch = false;
        if slots.iter().any(|s| s.opts.is_empty()) { return false; }
        for i in 0..slots.len() {
            let ps: BTreeSet<u8> = slots[i].opts.iter().map(|o| o.piece).collect();
            if ps.len() != 1 { continue; }
            let pc = *ps.iter().next().unwrap();
            let t = slots[i].t;
            for j in 0..slots.len() {
                if j != i && slots[j].t == t && slots[j].opts.iter().any(|o| o.piece == pc) {
                    slots[j].opts.retain(|o| o.piece != pc);
                    ch = true;
                }
            }
        }
        for (t, n) in [(3u8, 8usize), (2, 12)] {
            for hid in 0..n {
                let pc = piece_id(t, hid);
                let where_: Vec<usize> = (0..slots.len()).filter(|&j| slots[j].t == t && slots[j].opts.iter().any(|o| o.piece == pc)).collect();
                if where_.is_empty() { return false; }
                if where_.len() == 1 && slots[where_[0]].opts.iter().any(|o| o.piece != pc) {
                    slots[where_[0]].opts.retain(|o| o.piece == pc);
                    ch = true;
                }
            }
        }
    }
    slots.iter().all(|s| !s.opts.is_empty())
}

/// first-solution search over the slots (most constrained slot first, each piece once, twist / flip checked as soon as
/// their last slot is filled, parity at the end); `extra` adds a check on the full assignment (the stage's hidden pieces)
pub struct Search<'a> {
    pub slots: &'a [Slot],
    pub pick: Vec<Option<usize>>,
    used: u32,
    tw: i32, fl: i32, open_c: i32, open_e: i32,
    nodes: u64, lim: u64,
    pub total: u64,
    check_twist: bool,
    extra: Option<&'a dyn Fn(&[Slot], &[Option<usize>]) -> bool>,
}

pub enum Found { Yes, No, Over }

impl<'a> Search<'a> {
    pub fn new(slots: &'a [Slot], check_twist: bool, extra: Option<&'a dyn Fn(&[Slot], &[Option<usize>]) -> bool>) -> Self {
        let c = slots.iter().filter(|s| s.t == 3).count() as i32;
        Search { slots, pick: vec![None; slots.len()], used: 0, tw: 0, fl: 0, open_c: c, open_e: slots.len() as i32 - c, nodes: 0, lim: 0, total: 0, check_twist, extra }
    }
    fn place(&mut self, i: usize, oi: usize, s: i32) {
        let sl = &self.slots[i];
        let o = &sl.opts[oi];
        let e = tables().otab[ti(sl.t)][o.hid][o.mi];
        if sl.t == 3 { self.tw += s * e.o as i32; self.open_c -= s; } else { self.fl += s * e.o as i32; self.open_e -= s; }
    }
    fn parity_ok(&self) -> bool {
        let mut pc = vec![0usize; 8];
        let mut pe = vec![0usize; 12];
        for (i, sl) in self.slots.iter().enumerate() {
            let o = &sl.opts[self.pick[i].unwrap()];
            if sl.t == 3 { pc[sl.idx] = o.hid; } else { pe[sl.idx] = o.hid; }
        }
        parity_of(&pc) == parity_of(&pe)
    }
    fn dfs(&mut self, left: usize) -> Result<bool, ()> {
        if self.check_twist && ((self.open_c == 0 && self.tw % 3 != 0) || (self.open_e == 0 && self.fl % 2 != 0)) { return Ok(false); }
        if left == 0 {
            if let Some(f) = self.extra { return Ok(f(self.slots, &self.pick)); }
            return Ok(self.parity_ok());
        }
        let n = self.slots.len();
        let (mut bi, mut bc) = (usize::MAX, usize::MAX);
        for i in 0..n {
            if self.pick[i].is_some() { continue; }
            let mut c = 0;
            for o in &self.slots[i].opts { if self.used & (1 << o.piece) == 0 { c += 1; if c >= bc { break; } } }
            if c < bc { bc = c; bi = i; if c == 0 { return Ok(false); } }
        }
        for oi in 0..self.slots[bi].opts.len() {
            let pc = self.slots[bi].opts[oi].piece;
            if self.used & (1 << pc) != 0 { continue; }
            self.nodes += 1;
            if self.nodes > self.lim { return Err(()); }
            self.used |= 1 << pc; self.pick[bi] = Some(oi); self.place(bi, oi, 1);
            if self.dfs(left - 1)? { return Ok(true); }
            self.place(bi, oi, -1); self.used &= !(1 << pc); self.pick[bi] = None;
        }
        Ok(false)
    }
    /// a first legal arrangement with slot `fi` forced to option `fo` (or nothing forced)
    pub fn solve(&mut self, forced: Option<(usize, usize)>, budget: u64) -> Found {
        self.used = 0; self.pick.iter_mut().for_each(|p| *p = None); self.nodes = 0; self.lim = budget;
        self.tw = 0; self.fl = 0;
        self.open_c = self.slots.iter().filter(|s| s.t == 3).count() as i32;
        self.open_e = self.slots.len() as i32 - self.open_c;
        let n = self.slots.len();
        let left = if let Some((fi, fo)) = forced {
            self.used |= 1 << self.slots[fi].opts[fo].piece; self.pick[fi] = Some(fo); self.place(fi, fo, 1); n - 1
        } else { n };
        let r = self.dfs(left);
        self.total += self.nodes;
        match r { Ok(true) => Found::Yes, Ok(false) => Found::No, Err(()) => Found::Over }
    }
}

#[derive(Clone, Debug)]
pub struct Analysis { pub ok: bool, pub why: &'static str, pub dom: HashMap<String, Vec<char>>, pub exact: bool, pub cen: [Option<char>; 6] }

/// colours every sticker can have, given the colours known; `only`: the stickers whose colours are wanted (all when None).
/// Every (sticker, colour) pair needs ONE legal cube showing it: first-solution searches with that option forced; each cube
/// found covers every pair it shows. A search out of budget keeps its pair (nothing right is ever removed).
pub fn analyse_cube(scheme: &[char; 6], col: &Col, only: Option<&HashSet<String>>) -> Analysis {
    let Some(cs) = centre_scheme(scheme, col) else { return Analysis { ok: false, why: "centros", dom: HashMap::new(), exact: false, cen: [None; 6] } };
    let mut dom: HashMap<String, BTreeSet<char>> = HashMap::new();
    let union = |dom: &mut HashMap<String, BTreeSet<char>>, k: &str, l: char| { dom.entry(k.to_string()).or_default().insert(l); };
    for (i, n) in NORMS6.iter().enumerate() {
        let k = skey(*n, *n);
        if let Some(c) = cs.cen[i] { union(&mut dom, &k, c); } else { for c in &cs.turns { union(&mut dom, &k, c[i]); } }
    }
    let cands: Option<Vec<[char; 6]>> = if cs.cen.iter().all(|c| c.is_some()) { Some(vec![cs.cen.map(|c| c.unwrap())]) } else if cs.turns.len() <= 4 { Some(cs.turns.clone()) } else { None };
    let mut exact = true;
    let mut feasible = false;
    match &cands {
        None => exact = false,
        Some(list) => for cen in list {
            let mut slots = piece_slots(cen);
            for sl in slots.iter_mut() {
                let keys = sl.keys.clone();
                sl.opts = sl.raw.iter().filter(|o| o.l.iter().enumerate().all(|(i, l)| col.get(&keys[i]).map(|v| v == l).unwrap_or(true))).cloned().collect();
            }
            if !propagate_slots(&mut slots) { continue; }
            let mut seen: HashMap<String, BTreeSet<char>> = HashMap::new();
            let mut s = Search::new(&slots, true, None);
            let record = |s: &Search, seen: &mut HashMap<String, BTreeSet<char>>| {
                for (a, sl) in s.slots.iter().enumerate() {
                    let o = &sl.opts[s.pick[a].unwrap()];
                    for (j, k) in sl.keys.iter().enumerate() { seen.entry(k.clone()).or_default().insert(o.l[j]); }
                }
            };
            match s.solve(None, 300_000) {
                Found::No => continue,
                Found::Over => {
                    exact = false; feasible = true;
                    for sl in &slots { for (j, k) in sl.keys.iter().enumerate() { for o in &sl.opts { union(&mut dom, k, o.l[j]); } } }
                    continue;
                }
                Found::Yes => record(&s, &mut seen),
            }
            for i in 0..slots.len() {
                let sl = &slots[i];
                if let Some(only) = only { if !sl.keys.iter().any(|k| only.contains(k)) { continue; } }
                for oi in 0..sl.opts.len() {
                    let o = &sl.opts[oi];
                    if sl.keys.iter().enumerate().all(|(j, k)| seen.get(k).map(|x| x.contains(&o.l[j])).unwrap_or(false)) { continue; }
                    let r = if s.total < 2_500_000 { s.solve(Some((i, oi)), 60_000) } else { Found::Over };
                    match r {
                        Found::Yes => record(&s, &mut seen),
                        Found::Over => { exact = false; for (j, k) in sl.keys.iter().enumerate() { seen.entry(k.clone()).or_default().insert(o.l[j]); } }
                        Found::No => {}
                    }
                }
            }
            feasible = true;
            for (k, set) in seen { for l in set { union(&mut dom, &k, l); } }
        },
    }
    if cands.is_some() && !feasible { return Analysis { ok: false, why: "pecas", dom: HashMap::new(), exact, cen: cs.cen }; }
    Analysis { ok: true, why: "", dom: dom.into_iter().map(|(k, s)| (k, s.into_iter().collect())).collect(), exact, cen: cs.cen }
}

/// the colours that can be told for sure, for the stickers still without colour
pub fn deduce_colours(scheme: &[char; 6], col: &Col, all_keys: &[String]) -> Result<HashMap<String, char>, &'static str> {
    let a = analyse_cube(scheme, col, None);
    if !a.ok { return Err(a.why); }
    let mut found = HashMap::new();
    for k in all_keys {
        if col.contains_key(k) { continue; }
        if let Some(list) = a.dom.get(k) { if list.len() == 1 { found.insert(k.clone(), list[0]); } }
    }
    Ok(found)
}

/// colours a sticker may take, the others staying as they are; empty when the others already break a rule
pub fn colour_options(scheme: &[char; 6], col: &Col, key: &str) -> Vec<char> {
    let mut c2 = col.clone();
    c2.remove(key);
    let only: HashSet<String> = [key.to_string()].into_iter().collect();
    let a = analyse_cube(scheme, &c2, Some(&only));
    if !a.ok { return vec![]; }
    a.dom.get(key).cloned().unwrap_or_else(|| LETTERS.to_vec())
}

/// the colours that can go on all the given stickers at once (each one legal, and all of them together legal);
/// the stickers' current colours do not count
pub fn colour_options_many(scheme: &[char; 6], col: &Col, keys: &[String]) -> Vec<char> {
    if keys.len() == 1 { return colour_options(scheme, col, &keys[0]); }
    let mut c2 = col.clone();
    for k in keys { c2.remove(k); }
    let only: HashSet<String> = keys.iter().cloned().collect();
    let a = analyse_cube(scheme, &c2, Some(&only));
    if !a.ok { return vec![]; }
    let none: HashSet<String> = HashSet::new();
    LETTERS.iter().copied()
        .filter(|l| keys.iter().all(|k| a.dom.get(k).map(|d| d.contains(l)).unwrap_or(true)))
        .filter(|l| { let mut c3 = c2.clone(); for k in keys { c3.insert(k.clone(), *l); } analyse_cube(scheme, &c3, Some(&none)).ok })
        .collect()
}

pub use crate::cube::LETTERS;

/// cubie arrays (corner / edge permutation and orientation), positions and pieces numbered as the homes
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cubies { pub cp: [usize; 8], pub co: [u8; 8], pub ep: [usize; 12], pub eo: [u8; 12] }

pub fn cubie_mul(a: &Cubies, b: &Cubies) -> Cubies {
    let mut r = Cubies { cp: [0; 8], co: [0; 8], ep: [0; 12], eo: [0; 12] };
    for i in 0..8 { r.cp[i] = a.cp[b.cp[i]]; r.co[i] = (a.co[b.cp[i]] + b.co[i]) % 3; }
    for i in 0..12 { r.ep[i] = a.ep[b.ep[i]]; r.eo[i] = (a.eo[b.ep[i]] + b.eo[i]) % 2; }
    r
}

/// a full colouring -> cubie arrays, or the name of what is wrong
pub fn cubies_of(scheme: &[char; 6], col: &Col) -> Result<Cubies, &'static str> {
    let cs = centre_scheme(scheme, col).ok_or("centros")?;
    if cs.cen.iter().any(|c| c.is_none()) { return Err("centros"); }
    let cen = cs.cen.map(|c| c.unwrap());
    let slots = piece_slots(&cen);
    let mut c = Cubies { cp: [0; 8], co: [0; 8], ep: [0; 12], eo: [0; 12] };
    let mut used = 0u32;
    for sl in &slots {
        let got: Vec<Option<char>> = sl.keys.iter().map(|k| col.get(k).copied()).collect();
        if got.iter().any(|g| g.is_none()) { return Err("incompleto"); }
        let o = sl.raw.iter().find(|r| r.l.iter().enumerate().all(|(i, l)| Some(*l) == got[i])).ok_or("peca")?;
        if used & (1 << o.piece) != 0 { return Err("repetida"); }
        used |= 1 << o.piece;
        let e = tables().otab[ti(sl.t)][o.hid][o.mi];
        if sl.t == 3 { c.cp[sl.idx] = o.hid; c.co[sl.idx] = e.o; } else { c.ep[sl.idx] = o.hid; c.eo[sl.idx] = e.o; }
    }
    if c.co.iter().map(|x| *x as u32).sum::<u32>() % 3 != 0 { return Err("quina_torcida"); }
    if c.eo.iter().map(|x| *x as u32).sum::<u32>() % 2 != 0 { return Err("aresta_virada"); }
    if parity_of(&c.cp) != parity_of(&c.ep) { return Err("paridade"); }
    Ok(c)
}

/// complete a partly coloured cube into one legal cube (open pieces preferably at home and untwisted)
pub fn complete_colours(scheme: &[char; 6], col: &Col) -> Option<Col> {
    let cs = centre_scheme(scheme, col)?;
    if cs.cen.iter().any(|c| c.is_none()) { return None; }
    let cen = cs.cen.map(|c| c.unwrap());
    let fc = |k: &str| { let n: Vec<i8> = k.split('|').nth(1).unwrap().split(',').map(|x| x.parse().unwrap()).collect(); cen[face_idx([n[0], n[1], n[2]])] };
    let mut slots = piece_slots(&cen);
    for sl in slots.iter_mut() {
        let keys = sl.keys.clone();
        sl.opts = sl.raw.iter().filter(|o| o.l.iter().enumerate().all(|(i, l)| col.get(&keys[i]).map(|v| v == l).unwrap_or(true))).cloned().collect();
        let solved = |o: &Opt| o.l.iter().enumerate().all(|(i, l)| *l == fc(&keys[i]));
        sl.opts.sort_by_key(|o| if solved(o) { 0 } else { 1 });
    }
    if !propagate_slots(&mut slots) { return None; }
    let mut s = Search::new(&slots, true, None);
    match s.solve(None, 500_000) { Found::Yes => {}, _ => return None }
    let mut out = col.clone();
    for (i, sl) in slots.iter().enumerate() {
        let o = &sl.opts[s.pick[i].unwrap()];
        for (j, k) in sl.keys.iter().enumerate() { out.insert(k.clone(), o.l[j]); }
    }
    Some(out)
}

/// Completes a partly seen cube for the photo: the pieces chosen for the visible slots, the stage's known hidden cubelets
/// (solved rows, cross edges home), the others left over in every position and twist. True when some completion is solvable.
#[derive(Clone, Copy, Debug)]
pub struct CompleterCtx { pub rows: Option<i8>, pub cross: bool, pub top_only: bool }

pub fn complete_hidden(ctx: &CompleterCtx, items: &[(V3, &Opt)]) -> bool {
    let tb = tables();
    let mut at: [Vec<Option<(usize, usize)>>; 2] = [vec![None; 8], vec![None; 12]];
    let mut used: [Vec<bool>; 2] = [vec![false; 8], vec![false; 12]];
    let (mut tw, mut fl) = (0i32, 0i32);
    for (p, o) in items {
        let t = ti(o.t);
        let Some(pi) = tb.homes[t].iter().position(|h| h == p) else { return false };
        if used[t][o.hid] { return false; }
        at[t][pi] = Some((o.hid, o.mi)); used[t][o.hid] = true;
        let e = tb.otab[t][o.hid][o.mi];
        if t == 0 { tw += e.o as i32; } else { fl += e.o as i32; }
    }
    let known = |t: usize, q: V3| (ctx.rows.map(|r| q[1] <= r).unwrap_or(false)) || (ctx.cross && t == 1 && q[1] == -1);
    let mut free: Vec<(usize, usize)> = vec![];
    for t in 0..2 {
        for i in 0..tb.homes[t].len() {
            if at[t][i].is_some() { continue; }
            if known(t, tb.homes[t][i]) {
                if used[t][i] { return false; }
                at[t][i] = Some((i, tb.idi)); used[t][i] = true; continue;
            }
            free.push((t, i));
        }
    }
    let mut left: [Vec<usize>; 2] = [vec![], vec![]];
    for t in 0..2 {
        for h in 0..tb.homes[t].len() {
            if used[t][h] { continue; }
            if known(t, tb.homes[t][h]) { return false; }
            left[t].push(h);
        }
    }
    if left[0].len() != free.iter().filter(|f| f.0 == 0).count() || left[1].len() != free.iter().filter(|f| f.0 == 1).count() { return false; }
    fn rec(k: usize, tw: i32, fl: i32, free: &[(usize, usize)], left: &[Vec<usize>; 2], at: &mut [Vec<Option<(usize, usize)>>; 2], taken: &mut [Vec<bool>; 2], ctx: &CompleterCtx) -> bool {
        let tb = tables();
        if k == free.len() {
            if tw % 3 != 0 || fl % 2 != 0 { return false; }
            let pc: Vec<usize> = at[0].iter().map(|a| a.unwrap().0).collect();
            let pe: Vec<usize> = at[1].iter().map(|a| a.unwrap().0).collect();
            return parity_of(&pc) == parity_of(&pe);
        }
        let (t, i) = free[k];
        let q = tb.homes[t][i];
        for &h in &left[t] {
            if taken[t][h] { continue; }
            if ctx.top_only && q[1] == 1 && tb.homes[t][h][1] != 1 { continue; }
            for mi in 0..24 {
                let e = tb.otab[t][h][mi];
                if e.pi != i { continue; }
                taken[t][h] = true; at[t][i] = Some((h, mi));
                let ok = rec(k + 1, tw + if t == 0 { e.o as i32 } else { 0 }, fl + if t == 1 { e.o as i32 } else { 0 }, free, left, at, taken, ctx);
                taken[t][h] = false; at[t][i] = None;
                if ok { return true; }
            }
        }
        false
    }
    let mut taken: [Vec<bool>; 2] = [vec![false; 8], vec![false; 12]];
    rec(0, tw, fl, &free, &left, &mut at, &mut taken, ctx)
}

/// Colours the real piece set allows for every open sticker of a photo reading (grid: key -> colour, None = open),
/// over the slots of the visible positions; `ctx` completes the hidden cubelets. Same witness method as analyse_cube.
pub fn legal_colours(grid: &HashMap<String, Option<char>>, slots: &[Slot], ctx: Option<&CompleterCtx>) -> HashMap<String, Vec<char>> {
    let nulls: HashSet<String> = grid.iter().filter(|(_, v)| v.is_none()).map(|(k, _)| k.clone()).collect();
    let mut out = HashMap::new();
    if nulls.is_empty() { return out; }
    let sl2: Vec<Slot> = slots.iter().map(|sl| {
        let mut s = sl.clone();
        s.opts = sl.raw.iter().filter(|o| o.l.iter().enumerate().all(|(i, l)| match grid.get(&sl.keys[i]) { Some(Some(v)) => v == l, _ => true })).cloned().collect();
        s
    }).collect();
    if sl2.iter().any(|s| s.opts.is_empty()) { return out; }
    let extra_fn = |slots: &[Slot], pick: &[Option<usize>]| -> bool {
        match ctx {
            Some(c) => { let items: Vec<(V3, &Opt)> = slots.iter().enumerate().map(|(a, s)| (s.p, &s.opts[pick[a].unwrap()])).collect(); complete_hidden(c, &items) }
            None => true,
        }
    };
    let mut seen: HashMap<String, BTreeSet<char>> = nulls.iter().map(|k| (k.clone(), BTreeSet::new())).collect();
    let mut s = Search::new(&sl2, false, Some(&extra_fn));
    let record = |s: &Search, seen: &mut HashMap<String, BTreeSet<char>>| {
        for (a, sl) in s.slots.iter().enumerate() {
            let o = &sl.opts[s.pick[a].unwrap()];
            for (j, k) in sl.keys.iter().enumerate() { if let Some(x) = seen.get_mut(k) { x.insert(o.l[j]); } }
        }
    };
    match s.solve(None, 400_000) { Found::No => return out, Found::Yes => record(&s, &mut seen), Found::Over => {} }
    for i in 0..sl2.len() {
        let ks: Vec<(usize, String)> = sl2[i].keys.iter().enumerate().filter(|(_, k)| nulls.contains(*k)).map(|(j, k)| (j, k.clone())).collect();
        if ks.is_empty() { continue; }
        for oi in 0..sl2[i].opts.len() {
            let l = sl2[i].opts[oi].l.clone();
            if ks.iter().all(|(j, k)| seen[k].contains(&l[*j])) { continue; }
            let r = if s.total < 3_000_000 { s.solve(Some((i, oi)), 100_000) } else { Found::Over };
            match r {
                Found::Yes => record(&s, &mut seen),
                Found::Over => for (j, k) in &ks { seen.get_mut(k).unwrap().insert(l[*j]); },
                Found::No => {}
            }
        }
    }
    for (k, set) in seen { if !set.is_empty() { out.insert(k, set.into_iter().collect()); } }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cube::{apply_seq, solved_state};
    const SCH: [char; 6] = ['Y', 'W', 'R', 'O', 'G', 'B'];
    use super::col_of;
    #[test]
    fn solved_cube_cubies() {
        let c = cubies_of(&SCH, &col_of(&solved_state(&SCH))).unwrap();
        assert_eq!(c.cp, [0, 1, 2, 3, 4, 5, 6, 7]);
        assert!(c.co.iter().all(|x| *x == 0));
    }
    #[test]
    fn scrambled_is_legal_and_options_exact() {
        let seq: Vec<String> = "R U F' L2 D B' R2 U' F L' D2 B U2 R' F2 L D' B2".split(' ').map(String::from).collect();
        let st = apply_seq(&solved_state(&SCH), &seq);
        let col = col_of(&st);
        assert!(cubies_of(&SCH, &col).is_ok());
        // remove a third of the stickers: the true colour must always be offered, and each option must keep the cube legal
        let keys: Vec<String> = st.iter().map(|s| skey(s.p, s.n)).collect();
        let mut part = col.clone();
        for k in keys.iter().step_by(3) { if !k.starts_with("0,0,") && !k.starts_with("0,1,0|0,1") { part.remove(k); } }
        for s in &st {
            let k = skey(s.p, s.n);
            let o = colour_options(&SCH, &part, &k);
            assert!(o.contains(&s.c), "{k} {:?} {}", o, s.c);
            for l in o { let mut c2 = part.clone(); c2.insert(k.clone(), l); assert!(analyse_cube(&SCH, &c2, Some(&[k.clone()].into_iter().collect())).ok); }
        }
    }
}

/// the coloured stickers of a state as a colour map (unknown 'g' cells left out)
pub fn col_of(st: &crate::cube::State) -> Col { st.iter().filter(|s| s.c != 'g').map(|s| (skey(s.p, s.n), s.c)).collect() }
