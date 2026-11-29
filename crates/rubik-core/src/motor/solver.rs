//! Solvers: two-phase (Kociemba) on the cubie arrays; IDA* on a few pieces (with exact distances of piece pairs);
//! partial solve (only the pieces that show a defined colour must end solved).

use crate::cube::{apply_seq, is_centre, skey, State};
use crate::motor::pieces::{centre_scheme, complete_colours, cubie_mul, cubies_of, piece_slots, tables, ti, Col, Cubies, M3};
use std::sync::OnceLock;

pub struct Move { pub name: String, pub face: usize, pub c: Cubies }

fn mm(a: &M3, b: &M3) -> M3 {
    let mut r = [[0i8; 3]; 3];
    for i in 0..3 { for j in 0..3 { r[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j]; } }
    r
}

/// the 18 face moves (face * 3 + turns - 1, faces U R F D L B) as cubie arrays, from the cubelet model
pub fn moves() -> &'static Vec<Move> {
    static M: OnceLock<Vec<Move>> = OnceLock::new();
    M.get_or_init(|| {
        let tb = tables();
        let idm: M3 = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];
        let mut solved: Vec<([i8; 3], M3)> = vec![];
        for c in tb.homes[1].iter().chain(tb.homes[0].iter()) { solved.push((*c, idm)); }
        let faces: [(&str, [i8; 3]); 6] = [("U", [0, 1, 0]), ("R", [1, 0, 0]), ("F", [0, 0, 1]), ("D", [0, -1, 0]), ("L", [-1, 0, 0]), ("B", [0, 0, -1])];
        let mut out = vec![];
        for (fi, (nm, v)) in faces.iter().enumerate() {
            let (x, y, z) = (v[0], v[1], v[2]);
            let cr = [[0, -z, y], [z, 0, -x], [-y, x, 0]];
            let mut m: M3 = [[0; 3]; 3];
            for i in 0..3 { for j in 0..3 { m[i][j] = v[i] * v[j] - cr[i][j]; } }
            let mut cube = solved.clone();
            for k in 1..=3 {
                cube = cube.iter().map(|(c, r)| {
                    let p = crate::motor::pieces::mulv(r, *c);
                    if v[0] as i32 * p[0] as i32 + v[1] as i32 * p[1] as i32 + v[2] as i32 * p[2] as i32 > 0 { (*c, mm(&m, r)) } else { (*c, *r) }
                }).collect();
                let mut cu = Cubies { cp: [0; 8], co: [0; 8], ep: [0; 12], eo: [0; 12] };
                for (c, r) in &cube {
                    let t = c.iter().filter(|x| **x != 0).count();
                    let tix = if t == 3 { 0 } else { 1 };
                    let hid = tb.homes[tix].iter().position(|h| h == c).unwrap();
                    let mi = tb.rot24.iter().position(|q| q == r).unwrap();
                    let e = tb.otab[tix][hid][mi];
                    if t == 3 { cu.cp[e.pi] = hid; cu.co[e.pi] = e.o; } else { cu.ep[e.pi] = hid; cu.eo[e.pi] = e.o; }
                }
                out.push(Move { name: format!("{nm}{}", match k { 1 => "", 2 => "2", _ => "'" }), face: fi, c: cu });
            }
        }
        out
    })
}

fn rank_perm(p: &[usize]) -> usize {
    let n = p.len();
    let mut r = 0;
    for i in 0..n { let mut c = 0; for j in i + 1..n { if p[j] < p[i] { c += 1; } } r = r * (n - i) + c; }
    r
}
fn unrank_perm(mut r: usize, n: usize) -> Vec<usize> {
    let mut c = vec![0; n];
    for i in (0..n).rev() { let b = n - i; c[i] = r % b; r /= b; }
    let mut av: Vec<usize> = (0..n).collect();
    (0..n).map(|i| av.remove(c[i])).collect()
}

struct Tabs {
    slp: Vec<usize>, nsp: Vec<usize>, sl_idx: Vec<usize>, ns_idx: Vec<usize>,
    mask_idx: Vec<u16>, goal_sl: usize, g2: Vec<usize>,
    tw: Vec<u16>, fl: Vec<u16>, sl: Vec<u16>, cp: Vec<u16>, ep: Vec<u16>, sp: Vec<u8>,
    pt_s: Vec<i8>, pf_s: Vec<i8>, pc_s: Vec<i8>, pe_s: Vec<i8>,
}

fn tabs() -> &'static Tabs {
    static T: OnceLock<Tabs> = OnceLock::new();
    T.get_or_init(|| {
        let mv = moves();
        let tb = tables();
        let (mut slp, mut nsp) = (vec![], vec![]);
        for (i, h) in tb.homes[1].iter().enumerate() { if h[1] == 0 { slp.push(i) } else { nsp.push(i) } }
        let mut sl_idx = vec![usize::MAX; 12]; for (i, p) in slp.iter().enumerate() { sl_idx[*p] = i; }
        let mut ns_idx = vec![usize::MAX; 12]; for (i, p) in nsp.iter().enumerate() { ns_idx[*p] = i; }
        let masks: Vec<usize> = (0..4096usize).filter(|m| m.count_ones() == 4).collect();
        let mut mask_idx = vec![u16::MAX; 4096]; for (i, m) in masks.iter().enumerate() { mask_idx[*m] = i as u16; }
        let goal_sl = mask_idx[slp.iter().fold(0, |a, p| a | (1 << p))] as usize;
        const NT: usize = 2187; const NF: usize = 2048; const NS: usize = 495; const NM: usize = 18;
        let mut tw = vec![0u16; NT * NM]; let mut fl = vec![0u16; NF * NM]; let mut sl = vec![0u16; NS * NM];
        for t in 0..NT {
            let mut co = [0usize; 8]; let (mut s, mut x) = (0, t);
            for i in (0..7).rev() { co[i] = x % 3; x /= 3; s += co[i]; }
            co[7] = (3 - s % 3) % 3;
            for (mi, m) in mv.iter().enumerate() { let mut r = 0; for i in 0..7 { r = r * 3 + (co[m.c.cp[i]] + m.c.co[i] as usize) % 3; } tw[t * NM + mi] = r as u16; }
        }
        for f in 0..NF {
            let mut eo = [0usize; 12]; let (mut s, mut x) = (0, f);
            for i in (0..11).rev() { eo[i] = x & 1; x >>= 1; s += eo[i]; }
            eo[11] = s & 1;
            for (mi, m) in mv.iter().enumerate() { let mut r = 0; for i in 0..11 { r = r * 2 + (eo[m.c.ep[i]] + m.c.eo[i] as usize) % 2; } fl[f * NM + mi] = r as u16; }
        }
        for s in 0..NS {
            let mk = masks[s];
            for (mi, m) in mv.iter().enumerate() { let mut n = 0; for i in 0..12 { if mk >> m.c.ep[i] & 1 == 1 { n |= 1 << i; } } sl[s * NM + mi] = mask_idx[n]; }
        }
        let g2: Vec<usize> = (0..18).filter(|mi| { let f = mv[*mi].face; f == 0 || f == 3 || mi % 3 == 1 }).collect();
        let g = g2.len();
        const N8: usize = 40320;
        let mut cp = vec![0u16; N8 * g]; let mut ep = vec![0u16; N8 * g]; let mut sp = vec![0u8; 24 * g];
        for r in 0..N8 {
            let p = unrank_perm(r, 8);
            for (gi, mi) in g2.iter().enumerate() {
                let m = &mv[*mi].c;
                cp[r * g + gi] = rank_perm(&m.cp.iter().map(|src| p[*src]).collect::<Vec<_>>()) as u16;
                ep[r * g + gi] = rank_perm(&nsp.iter().map(|pos| p[ns_idx[m.ep[*pos]]]).collect::<Vec<_>>()) as u16;
            }
        }
        for r in 0..24 {
            let p = unrank_perm(r, 4);
            for (gi, mi) in g2.iter().enumerate() { let m = &mv[*mi].c; sp[r * g + gi] = rank_perm(&slp.iter().map(|pos| p[sl_idx[m.ep[*pos]]]).collect::<Vec<_>>()) as u8; }
        }
        fn bfs(n1: usize, n2: usize, t1: &dyn Fn(usize, usize) -> usize, t2: &dyn Fn(usize, usize) -> usize, s1: usize, s2: usize, nmv: usize) -> Vec<i8> {
            let mut d = vec![-1i8; n1 * n2];
            let mut q = Vec::with_capacity(n1 * n2);
            d[s1 * n2 + s2] = 0; q.push(s1 * n2 + s2);
            let mut h = 0;
            while h < q.len() {
                let x = q[h]; h += 1;
                let (a, b, dd) = (x / n2, x % n2, d[x]);
                for k in 0..nmv { let y = t1(a, k) * n2 + t2(b, k); if d[y] < 0 { d[y] = dd + 1; q.push(y); } }
            }
            d
        }
        let pt_s = bfs(NT, NS, &|a, k| tw[a * NM + k] as usize, &|b, k| sl[b * NM + k] as usize, 0, goal_sl, 18);
        let pf_s = bfs(NF, NS, &|a, k| fl[a * NM + k] as usize, &|b, k| sl[b * NM + k] as usize, 0, goal_sl, 18);
        let pc_s = bfs(N8, 24, &|a, k| cp[a * g + k] as usize, &|b, k| sp[b * g + k] as usize, 0, 0, g);
        let pe_s = bfs(N8, 24, &|a, k| ep[a * g + k] as usize, &|b, k| sp[b * g + k] as usize, 0, 0, g);
        Tabs { slp, nsp, sl_idx, ns_idx, mask_idx, goal_sl, g2, tw, fl, sl, cp, ep, sp, pt_s, pf_s, pc_s, pe_s }
    })
}

/// two-phase solution for cubie arrays (token names), or None when the search budget ran out
pub fn solve_cubies(c0: &Cubies) -> Option<Vec<String>> {
    let t = tabs();
    let mv = moves();
    const NM: usize = 18;
    let g = t.g2.len();
    let mut twist = 0; for i in 0..7 { twist = twist * 3 + c0.co[i] as usize; }
    let mut flip = 0; for i in 0..11 { flip = flip * 2 + c0.eo[i] as usize; }
    let mut mk = 0; for i in 0..12 { if t.slp.contains(&c0.ep[i]) { mk |= 1 << i; } }
    let sl0 = t.mask_idx[mk] as usize;
    struct S<'a> { t: &'a Tabs, mv: &'a Vec<Move>, c0: &'a Cubies, path: Vec<usize>, nodes: u64, over: bool, total: usize, result: Option<Vec<usize>> }
    const LIMIT: u64 = 60_000_000;
    fn phase2(s: &mut S, cub: &Cubies, depth_max: usize) -> Option<Vec<usize>> {
        let t = s.t;
        let g = t.g2.len();
        let cp_r = rank_perm(&cub.cp);
        let e8 = rank_perm(&t.nsp.iter().map(|pos| t.ns_idx[cub.ep[*pos]]).collect::<Vec<_>>());
        let sp = rank_perm(&t.slp.iter().map(|pos| t.sl_idx[cub.ep[*pos]]).collect::<Vec<_>>());
        let mut p2 = vec![];
        fn go(s: &mut S, p2: &mut Vec<usize>, a: usize, b: usize, c: usize, left: usize, last: i32, g: usize) -> bool {
            let t = s.t;
            let h = (t.pc_s[a * 24 + c] as i32).max(t.pe_s[b * 24 + c] as i32);
            if h as usize > left { return false; }
            if left == 0 { return a == 0 && b == 0 && c == 0; }
            s.nodes += 1; if s.nodes > LIMIT { s.over = true; return false; }
            for k in 0..g {
                let mi = t.g2[k]; let f = s.mv[mi].face as i32;
                if f == last || (last >= 0 && f % 3 == last % 3 && f < last) { continue; }
                p2.push(mi);
                if go(s, p2, t.cp[a * g + k] as usize, t.ep[b * g + k] as usize, t.sp[c * g + k] as usize, left - 1, f, g) { return true; }
                p2.pop(); if s.over { return false; }
            }
            false
        }
        let last = s.path.last().map(|mi| s.mv[*mi].face as i32).unwrap_or(-1);
        for d in 0..=depth_max { if go(s, &mut p2, cp_r, e8, sp, d, last, g) { return Some(p2); } if s.over { return None; } }
        None
    }
    fn p1(s: &mut S, tw: usize, fl: usize, sl: usize, left: usize, last: i32) -> bool {
        let t = s.t;
        let h = (t.pt_s[tw * 495 + sl] as i32).max(t.pf_s[fl * 495 + sl] as i32);
        if h as usize > left { return false; }
        if left == 0 {
            if tw != 0 || fl != 0 || sl != t.goal_sl { return false; }
            let mut cub = s.c0.clone();
            for mi in s.path.clone() { cub = cubie_mul(&cub, &s.mv[mi].c); }
            let dm = 18.min(s.total.saturating_sub(s.path.len()));
            if let Some(r) = phase2(s, &cub, dm) { let mut all = s.path.clone(); all.extend(r); s.result = Some(all); return true; }
            return false;
        }
        s.nodes += 1; if s.nodes > LIMIT { s.over = true; return false; }
        for mi in 0..NM {
            let f = s.mv[mi].face as i32;
            if f == last || (last >= 0 && f % 3 == last % 3 && f < last) { continue; }
            s.path.push(mi);
            if p1(s, t.tw[tw * NM + mi] as usize, t.fl[fl * NM + mi] as usize, t.sl[sl * NM + mi] as usize, left - 1, f) { return true; }
            s.path.pop(); if s.over { return false; }
        }
        false
    }
    let _ = g;
    let mut s = S { t, mv, c0, path: vec![], nodes: 0, over: false, total: 30, result: None };
    for cap in [21, 25, 30] {
        s.total = cap;
        let mut d = 0;
        while d <= 12 && s.result.is_none() && !s.over { s.path.clear(); p1(&mut s, twist, flip, sl0, d, -1); d += 1; }
        if s.result.is_some() || s.over { break; }
    }
    s.result.map(|r| r.iter().map(|mi| mv[*mi].name.clone()).collect())
}

// ---------- IDA* on a few pieces ----------
pub struct PieceTabs { pub c: Vec<[usize; 24]>, pub e: Vec<[usize; 24]> }
pub fn piece_tables() -> &'static PieceTabs {
    static P: OnceLock<PieceTabs> = OnceLock::new();
    P.get_or_init(|| {
        let mut c = vec![]; let mut e = vec![];
        for m in moves() {
            let mut dc = [0usize; 8]; for i in 0..8 { dc[m.c.cp[i]] = i; }
            let mut de = [0usize; 12]; for i in 0..12 { de[m.c.ep[i]] = i; }
            let mut cc = [0usize; 24]; let mut ee = [0usize; 24];
            for q in 0..8 { for o in 0..3 { let i = dc[q]; cc[q * 3 + o] = i * 3 + (o + m.c.co[i] as usize) % 3; } }
            for q in 0..12 { for o in 0..2 { let i = de[q]; ee[q * 2 + o] = i * 2 + (o + m.c.eo[i] as usize) % 2; } }
            c.push(cc); e.push(ee);
        }
        PieceTabs { c, e }
    })
}

#[derive(Clone, Copy, PartialEq)]
pub enum PT { C, E }

/// shortest moves (from `moves`) taking each piece state (position * 3 + twist / position * 2 + flip) to its goal; None past budget / depth
pub fn search_pieces(start: &[usize], goal: &[usize], types: &[PT], mvs: &[usize], max_d: usize, budget: u64) -> Option<Vec<String>> {
    let pt = piece_tables();
    let tab = |t: PT, mi: usize, v: usize| -> usize { match t { PT::C => pt.c[mi][v], PT::E => pt.e[mi][v] } };
    let n = start.len();
    let dist: Vec<Vec<i8>> = (0..n).map(|k| {
        let mut d = vec![-1i8; 24]; d[goal[k]] = 0; let mut q = vec![goal[k]]; let mut h = 0;
        while h < q.len() { let x = q[h]; h += 1; for &mi in mvs { let y = tab(types[k], mi, x); if d[y] < 0 { d[y] = d[x] + 1; q.push(y); } } }
        d
    }).collect();
    let mut pairs: Vec<(usize, usize, Vec<i8>)> = vec![];
    if n >= 3 {
        for a in 0..n { for c in a + 1..n {
            let mut d = vec![-1i8; 576]; let s0 = goal[a] * 24 + goal[c]; d[s0] = 0; let mut q = vec![s0]; let mut h = 0;
            while h < q.len() { let x = q[h]; h += 1; let (xa, xc) = (x / 24, x % 24); for &mi in mvs { let y = tab(types[a], mi, xa) * 24 + tab(types[c], mi, xc); if d[y] < 0 { d[y] = d[x] + 1; q.push(y); } } }
            pairs.push((a, c, d));
        }}
    }
    struct Ctx<'a> { types: &'a [PT], mvs: &'a [usize], dist: &'a [Vec<i8>], pairs: &'a [(usize, usize, Vec<i8>)], nodes: u64, budget: u64, path: Vec<usize> }
    fn dfs(c: &mut Ctx, st: &[usize], d: usize, last: i32) -> Result<bool, ()> {
        c.nodes += 1; if c.nodes > c.budget { return Err(()); }
        let mut h = 0i32;
        for k in 0..st.len() { let v = c.dist[k][st[k]]; if v < 0 { return Ok(false); } h = h.max(v as i32); }
        for (a, b, dd) in c.pairs { let v = dd[st[*a] * 24 + st[*b]]; if v < 0 { return Ok(false); } h = h.max(v as i32); }
        if h as usize > d { return Ok(false); }
        if d == 0 { return Ok(true); }
        let pt = piece_tables();
        for &mi in c.mvs {
            let f = (mi / 3) as i32;
            if f == last || (last >= 0 && f == (last + 3) % 6 && f < last) { continue; }
            let nst: Vec<usize> = st.iter().enumerate().map(|(k, v)| match c.types[k] { PT::C => pt.c[mi][*v], PT::E => pt.e[mi][*v] }).collect();
            c.path.push(mi);
            if dfs(c, &nst, d - 1, f)? { return Ok(true); }
            c.path.pop();
        }
        Ok(false)
    }
    let mut c = Ctx { types, mvs, dist: &dist, pairs: &pairs, nodes: 0, budget, path: vec![] };
    for d in 0..=max_d {
        c.path.clear();
        match dfs(&mut c, start, d, -1) { Ok(true) => return Some(c.path.iter().map(|mi| moves()[*mi].name.clone()).collect()), Ok(false) => {}, Err(()) => return None }
    }
    None
}

pub fn mul_moves(cu: &Cubies, toks: &[String]) -> Cubies {
    let mv = moves();
    toks.iter().fold(cu.clone(), |c, t| match mv.iter().find(|m| &m.name == t) { Some(m) => cubie_mul(&c, &m.c), None => c })
}

/// every defined colour on the face of its own centre after the moves
pub fn defined_solved(st0: &State, toks: &[String]) -> bool {
    let st = apply_seq(st0, toks);
    let mut cen = std::collections::HashMap::new();
    for s in &st { if is_centre(s) { cen.insert(s.n, s.c); } }
    st.iter().all(|s| s.c == 'g' || Some(&s.c) == cen.get(&s.n))
}

pub use crate::motor::pieces::col_of;

/// a full cube: two-phase solution
pub fn solve_state(scheme: &[char; 6], st: &State) -> Result<Vec<String>, &'static str> {
    let cu = cubies_of(scheme, &col_of(st))?;
    solve_cubies(&cu).ok_or("tempo")
}

/// colours still open: complete into one legal cube, then solve only the pieces showing a defined colour (exact search
/// for up to 8 pieces, the full solver otherwise)
pub fn solve_partial(scheme: &[char; 6], st: &State) -> Result<Vec<String>, &'static str> {
    let col = col_of(st);
    let cs = centre_scheme(scheme, &col).ok_or("centros")?;
    if cs.cen.iter().any(|c| c.is_none()) { return Err("centros"); }
    let full = complete_colours(scheme, &col).ok_or("peca")?;
    let cu = cubies_of(scheme, &full)?;
    if defined_solved(st, &[]) { return Ok(vec![]); }
    let (mut start, mut goal, mut types) = (vec![], vec![], vec![]);
    for sl in piece_slots(&cs.cen.map(|c| c.unwrap())) {
        if !sl.keys.iter().any(|k| col.contains_key(k)) { continue; }
        if sl.t == 3 { let h = cu.cp[sl.idx]; start.push(sl.idx * 3 + cu.co[sl.idx] as usize); goal.push(h * 3); types.push(PT::C); }
        else { let h = cu.ep[sl.idx]; start.push(sl.idx * 2 + cu.eo[sl.idx] as usize); goal.push(h * 2); types.push(PT::E); }
    }
    let _ = ti(3);
    let mut toks = None;
    if types.len() <= 8 { toks = search_pieces(&start, &goal, &types, &(0..18).collect::<Vec<_>>(), 14, 3_000_000); }
    if toks.is_none() { toks = solve_cubies(&cu); }
    toks.ok_or("tempo")
}

pub fn full_state(st: &State, full: &Col) -> State {
    st.iter().map(|s| crate::cube::Sticker { c: *full.get(&skey(s.p, s.n)).unwrap_or(&s.c), ..*s }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cube::solved_state;
    const SCH: [char; 6] = ['Y', 'W', 'R', 'O', 'G', 'B'];
    fn seq(s: &str) -> Vec<String> { s.split(' ').map(String::from).collect() }
    #[test]
    fn moves_match_sticker_model() {
        // the cubie version of each move agrees with the sticker version
        let s0 = solved_state(&SCH);
        for m in moves() {
            let st = apply_seq(&s0, &[m.name.clone()]);
            assert_eq!(cubies_of(&SCH, &col_of(&st)).unwrap(), m.c, "{}", m.name);
        }
    }
    #[test]
    fn two_phase_solves() {
        let s0 = solved_state(&SCH);
        for sc in ["R U F' L2 D B' R2 U' F L' D2 B U2 R' F2 L D' B2", "F2 U' R B2 L D F' U2 R2 B' D L2 F U R'"] {
            let st = apply_seq(&s0, &seq(sc));
            let sol = solve_state(&SCH, &st).unwrap();
            assert!(sol.len() <= 30);
            assert_eq!(apply_seq(&st, &sol), s0);
        }
    }
    #[test]
    fn partial_cross() {
        let s0 = solved_state(&SCH);
        let tag: State = s0.iter().map(|s| if is_centre(s) || (s.p[1] == -1 && s.p.iter().filter(|v| **v != 0).count() == 2) { *s } else { crate::cube::Sticker { c: 'g', ..*s } }).collect();
        let st = apply_seq(&tag, &seq("R U F' L2 D B' R2 U' F L'"));
        let sol = solve_partial(&SCH, &st).unwrap();
        assert!(sol.len() <= 8, "{sol:?}");
        assert!(defined_solved(&st, &sol));
    }
}
