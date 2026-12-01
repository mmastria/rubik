//! "Algs": solve using only the stages and algorithms of the method in use. The cube is a list of 54 sticker colours
//! (slot order = the solved state); a move or a whole algorithm is a permutation of the slots. Each stage has an
//! objective (data "objetivo") = tests on pieces; a macro = [turn of the cube] [U turn] algorithm [U turn] [turn back],
//! chosen by a short search that raises the tests met without undoing earlier stages. Steps without algorithms
//! (data "intuitivas": cross, EOLine, ZZ blocks) are searched freely on the pieces that matter.

use crate::algtext::flat_moves;
use crate::cube::{apply_tok, skey, solved_state, State, V3, FACE_LETTERS, NORMS6};
use crate::data::{Case, Group, Method, Rules};
use crate::motor::pieces::{cubies_of, tables, Cubies};
use crate::motor::solver::{col_of, moves, mul_moves, search_pieces, PT};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

type Perm = Vec<u8>;

#[derive(Clone, Debug)]
enum Test { Sol(Vec<(usize, usize)>), Ori(usize, usize), Place(Vec<(usize, usize)>) }
impl Test {
    fn ok(&self, a: &[char]) -> bool {
        match self {
            Test::Sol(sl) => sl.iter().all(|(s, c)| a[*s] == a[*c]),
            Test::Ori(up, cu) => a[*up] == a[*cu],
            Test::Place(sl) => sl.iter().all(|(_, c)| sl.iter().any(|(s, _)| a[*s] == a[*c])),
        }
    }
    fn w(&self) -> u32 { if matches!(self, Test::Place(_)) { 5 } else { 1 } }
}

struct Ms {
    n: usize,
    idx: HashMap<String, usize>,
    ident: Perm,
    cen: Vec<usize>,
    tests: HashMap<&'static str, Vec<Test>>,
    rots: Vec<(Vec<&'static str>, Perm)>,
    st0: State,
    /// the stickers of each piece position in the top layer
    u_pieces: Vec<Vec<usize>>,
    /// the stickers of every piece position (corners and edges)
    all_pieces: Vec<Vec<usize>>,
}

fn ms() -> &'static Ms {
    static M: OnceLock<Ms> = OnceLock::new();
    M.get_or_init(|| {
        let scheme = ['A', 'B', 'C', 'D', 'E', 'F'];          // any six distinct letters: only slots matter
        let st0 = solved_state(&scheme);
        let n = st0.len();
        let idx: HashMap<String, usize> = st0.iter().enumerate().map(|(i, s)| (skey(s.p, s.n), i)).collect();
        let cen: Vec<usize> = NORMS6.iter().map(|v| idx[&skey(*v, *v)]).collect();
        let cen_u = idx[&skey([0, 1, 0], [0, 1, 0])];
        struct Pc { p: V3, corner: bool, y: i8, sl: Vec<(usize, usize)>, up: usize }
        let mut pcs = vec![];
        for x in -1..=1i8 { for y in -1..=1i8 { for z in -1..=1i8 {
            let p = [x, y, z]; let nz = p.iter().filter(|v| **v != 0).count(); if nz < 2 { continue; }
            let mut sl = vec![];
            for ax in 0..3 { if p[ax] != 0 { let mut v = [0i8; 3]; v[ax] = p[ax]; sl.push((idx[&skey(p, v)], idx[&skey(v, v)])); } }
            pcs.push(Pc { p, corner: nz == 3, y, sl, up: if y == 1 { idx[&skey(p, [0, 1, 0])] } else { 0 } });
        }}}
        let pick = |f: &dyn Fn(&Pc) -> bool| pcs.iter().filter(|q| f(q)).collect::<Vec<_>>();
        let de = pick(&|q| !q.corner && q.y == -1); let dc = pick(&|q| q.corner && q.y == -1); let me = pick(&|q| !q.corner && q.y == 0);
        let ue = pick(&|q| !q.corner && q.y == 1); let uc = pick(&|q| q.corner && q.y == 1);
        let sol = |v: &[&Pc]| v.iter().map(|q| Test::Sol(q.sl.clone())).collect::<Vec<_>>();
        let ori = |v: &[&Pc]| v.iter().map(|q| Test::Ori(q.up, cen_u)).collect::<Vec<_>>();
        let place = |v: &[&Pc]| v.iter().map(|q| Test::Place(q.sl.clone())).collect::<Vec<_>>();
        let cat = |a: Vec<Test>, b: Vec<Test>| { let mut x = a; x.extend(b); x };
        let mut tests: HashMap<&'static str, Vec<Test>> = HashMap::new();
        tests.insert("cross", sol(&de));
        tests.insert("l1", sol(&dc));
        tests.insert("f2l", cat(sol(&dc), sol(&me)));
        tests.insert("l2", sol(&me));
        tests.insert("oll", cat(ori(&ue), ori(&uc)));
        tests.insert("ocll", ori(&uc));
        tests.insert("eoll", ori(&ue));
        tests.insert("cpll", sol(&uc));
        tests.insert("eoline", sol(&de.iter().filter(|q| q.p[0] == 0).copied().collect::<Vec<_>>()));
        tests.insert("zzf2l", cat(cat(sol(&de), sol(&dc)), sol(&me)));
        tests.insert("pll", cat(sol(&ue), sol(&uc)));
        tests.insert("cruzl3", cat(ori(&ue), sol(&ue)));
        tests.insert("quinasl3", cat(place(&uc), ori(&uc)));
        let ident: Perm = (0..n as u8).collect();
        let u_pieces: Vec<Vec<usize>> = pcs.iter().filter(|q| q.y == 1).map(|q| q.sl.iter().map(|x| x.0).chain(std::iter::once(q.up)).collect()).collect();
        let all_pieces: Vec<Vec<usize>> = pcs.iter().map(|q| q.sl.iter().map(|x| x.0).collect()).collect();
        let mut m = Ms { n, idx, ident: ident.clone(), cen, tests, rots: vec![], st0, u_pieces, all_pieces };
        let gens = ["x", "x'", "x2", "y", "y'", "y2"];
        let mut rots: Vec<(Vec<&'static str>, Perm)> = vec![(vec![], ident.clone())];
        let mut seen = vec![ident];
        let mut h = 0;
        while h < rots.len() {
            for g in gens {
                let p = compose(&rots[h].1, &perm_tok(&m, g));
                if !seen.contains(&p) { seen.push(p.clone()); let mut w = rots[h].0.clone(); w.push(g); rots.push((w, p)); }
            }
            h += 1;
        }
        rots.sort_by_key(|r| r.0.len());
        m.rots = rots;
        m
    })
}

fn perm_tok(m: &Ms, t: &str) -> Perm {
    static CACHE: OnceLock<Mutex<HashMap<String, Perm>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(p) = cache.lock().unwrap().get(t) { return p.clone(); }
    let mut p = vec![0u8; m.n];
    for (i, s) in apply_tok(&m.st0, t).iter().enumerate() { p[m.idx[&skey(s.p, s.n)]] = i as u8; }
    cache.lock().unwrap().insert(t.to_string(), p.clone());
    p
}
/// p1 first, then p2
fn compose(p1: &[u8], p2: &[u8]) -> Perm { p2.iter().map(|j| p1[*j as usize]).collect() }
fn perm_of(toks: &[String]) -> Perm {
    let m = ms();
    toks.iter().fold(m.ident.clone(), |p, t| compose(&p, &perm_tok(m, t)))
}
fn apply_p(a: &[char], p: &[u8]) -> Vec<char> { p.iter().map(|i| a[*i as usize]).collect() }

#[derive(Clone, Debug)]
struct Macro { p: Perm, len: usize, ci: usize, setup: Vec<String>, tail: Vec<String> }

/// `post`: with the turns of the top layer after the algorithm, where the objective needs them
fn macros_of(method: &str, stage: &str, obj: &str, cases: &[Case], post: bool) -> Vec<Macro> {
    static CACHE: OnceLock<Mutex<HashMap<String, Vec<Macro>>>> = OnceLock::new();
    let key = format!("{method}|{stage}|{post}");
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(v) = cache.lock().unwrap().get(&key) { return v.clone(); }
    let m = ms();
    let auf: [&[&str]; 4] = [&[], &["U"], &["U2"], &["U'"]];
    let slot_dep = ["f2l", "l1", "l2"].contains(&obj);
    let post_auf = post && ["pll", "cruzl3", "quinasl3"].contains(&obj);
    let rots_pre: Vec<&[&str]> = if slot_dep { vec![&[], &["y"], &["y2"], &["y'"]] } else { vec![&[]] };
    let posts: Vec<&[&str]> = if post_auf { auf.to_vec() } else { vec![&[]] };
    let mut best: HashMap<Perm, Macro> = HashMap::new();
    let mut order: Vec<Perm> = vec![];
    for (ci, c) in cases.iter().enumerate() {
        let flat = flat_moves(&c.g);
        for rot in &rots_pre { for pre in &auf { for pst in &posts {
            let toks: Vec<String> = rot.iter().chain(pre.iter()).map(|s| s.to_string()).chain(flat.iter().cloned()).chain(pst.iter().map(|s| s.to_string())).collect();
            let pa = perm_of(&toks);
            let Some(w) = m.rots.iter().find(|r| { let q = compose(&pa, &r.1); m.cen.iter().all(|s| q[*s] as usize == *s) }) else { continue };
            let p = compose(&pa, &w.1);
            if p == m.ident { continue; }
            let len = toks.len() + w.0.len();
            let cand = Macro { p: p.clone(), len, ci, setup: rot.iter().chain(pre.iter()).map(|s| s.to_string()).collect(), tail: pst.iter().map(|s| s.to_string()).chain(w.0.iter().map(|s| s.to_string())).collect() };
            match best.get(&p) { Some(o) if o.len <= len => {}, Some(_) => { best.insert(p, cand); }, None => { order.push(p.clone()); best.insert(p, cand); } }
        }}}
    }
    let list: Vec<Macro> = order.into_iter().map(|p| best.remove(&p).unwrap()).collect();
    cache.lock().unwrap().insert(key, list.clone());
    list
}

fn search_stage(a0: &[char], tests: &[Test], inv: &[Test], macros: &[Macro]) -> Option<(Vec<Macro>, Vec<char>)> {
    let max: u32 = tests.iter().map(|t| t.w()).sum();
    let score = |b: &[char]| tests.iter().filter(|t| t.ok(b)).map(|t| t.w()).sum::<u32>();
    let ok = |b: &[char]| inv.iter().all(|t| t.ok(b));
    let mut out = vec![];
    let mut a = a0.to_vec();
    let mut sc = score(&a);
    let mut guard = 0;
    let mut visited: std::collections::HashSet<Vec<char>> = std::collections::HashSet::new();
    visited.insert(a.clone());
    while sc < max {
        guard += 1; if guard > 31 { return None; }
        let mut best: Option<(u32, usize, Vec<Macro>, Vec<char>)> = None;
        let take = |s: u32, len: usize, ms: Vec<Macro>, b: Vec<char>, best: &mut Option<(u32, usize, Vec<Macro>, Vec<char>)>| {
            if best.as_ref().map(|x| s > x.0 || (s == x.0 && len < x.1)).unwrap_or(true) { *best = Some((s, len, ms, b)); }
        };
        for m in macros { let b = apply_p(&a, &m.p); if !ok(&b) { continue; } let s = score(&b); if s > sc { take(s, m.len, vec![m.clone()], b, &mut best); } }
        if best.is_none() {
            // no single algorithm helps: breadth-first over sequences of algorithms (up to 3; needed when only the
            // main cases are in use, e.g. a slot reached through a basic insert that first takes the pieces out)
            let mut seen: std::collections::HashSet<Vec<char>> = std::collections::HashSet::new();
            seen.insert(a.clone());
            let mut level: Vec<(Vec<char>, Vec<usize>, usize)> = vec![(a.clone(), vec![], 0)];
            for _depth in 0..3 {
                let mut next = vec![];
                for (b0, path, len0) in &level {
                    for (mi, m) in macros.iter().enumerate() {
                        let b = apply_p(b0, &m.p); if !ok(&b) { continue; }
                        if !seen.insert(b.clone()) { continue; }
                        let mut pth = path.clone(); pth.push(mi);
                        let s = score(&b);
                        if s > sc { take(s, len0 + m.len, pth.iter().map(|i| macros[*i].clone()).collect(), b.clone(), &mut best); }
                        if seen.len() < 400_000 { next.push((b, pth, len0 + m.len)); }
                    }
                }
                if best.is_some() || next.is_empty() { break; }
                level = next;
            }
        }
        // still nothing: one algorithm that keeps what is done and leads somewhere new (pieces taken out of a wrong
        // slot), and search again from there
        // (the one that frees most of the pieces still to place: in the top layer they can be paired and inserted)
        let freed = |b: &[char]| -> usize {
            let um = ms();
            tests.iter().filter(|t| match t {
                Test::Sol(sl) if !t.ok(b) => {
                    let mut want: Vec<char> = sl.iter().map(|(_, c)| b[*c]).collect(); want.sort();
                    um.u_pieces.iter().any(|q| { let mut have: Vec<char> = q.iter().map(|i| b[*i]).collect(); have.sort(); have.dedup(); have == want })
                }
                _ => true,
            }).count()
        };
        let Some((s, _, ms, b)) = best.or_else(|| macros.iter().map(|m| (m, apply_p(&a, &m.p))).filter(|(_, b)| ok(b) && score(b) == sc && !visited.contains(b))
            .max_by(|(m1, b1), (m2, b2)| freed(b1).cmp(&freed(b2)).then(m2.len.cmp(&m1.len))).map(|(m, b)| (sc, m.len, vec![m.clone()], b))) else { return None };
        visited.insert(b.clone());
        out.extend(ms); a = b; sc = s;
    }
    Some((out, a))
}

/// The last layer look by look: each look has its tests and the algorithms that may be used for it. In each one, the fewest
/// algorithms (then the fewest turns, then the order of `macros`) that meet its tests and keep `inv`. A look may end with
/// the top layer turned: the turn that settles it goes before the next algorithm, or, after the last look, comes back as
/// the turn still missing (empty when there is none). A greedy step (as in `search_stage`) would take the algorithm that
/// gains most at once, even one of a later look, and undo the order of the method.
fn search_looks(a0: &[char], looks: &[(&[Test], Vec<Macro>)], inv: &[Test]) -> Option<(Vec<Macro>, &'static str, Vec<char>)> {
    const TURNS: [&str; 4] = ["", "U", "U2", "U'"];
    let turned: Vec<Perm> = TURNS.iter().map(|t| if t.is_empty() { ms().ident.clone() } else { perm_tok(ms(), t) }).collect();
    let met = |tests: &[Test], b: &[char]| (0..4).find(|k| { let c = apply_p(b, &turned[*k]); tests.iter().all(|t| t.ok(&c)) });
    let mut a = a0.to_vec();
    let mut out: Vec<Macro> = vec![];
    for (n, (tests, macros)) in looks.iter().enumerate() {
        let last = n + 1 == looks.len();
        if met(tests, &a).is_some() { continue; }
        let mut seen: std::collections::HashSet<Vec<char>> = [a.clone()].into();
        let mut level: Vec<(Vec<char>, Vec<usize>, usize)> = vec![(a.clone(), vec![], 0)];
        let mut best: Option<(usize, Vec<usize>, Vec<char>)> = None;
        while best.is_none() {
            // the next level: each new state once, by its shortest way
            let mut next: Vec<(Vec<char>, Vec<usize>, usize)> = vec![];
            let mut at: HashMap<Vec<char>, usize> = HashMap::new();
            for (b0, path, len0) in &level { for (mi, mc) in macros.iter().enumerate() {
                let b = apply_p(b0, &mc.p);
                if seen.contains(&b) || !inv.iter().all(|t| t.ok(&b)) { continue; }
                let len = len0 + mc.len;
                let mut pth = path.clone(); pth.push(mi);
                match at.get(&b) {
                    Some(i) => if len < next[*i].2 { next[*i] = (b, pth, len); },
                    None => { at.insert(b.clone(), next.len()); next.push((b, pth, len)); }
                }
            }}
            for (b, path, len) in &next {
                let Some(k) = met(tests, b) else { continue };
                let total = len + (last && k > 0) as usize;
                if best.as_ref().map(|x| total < x.0).unwrap_or(true) { best = Some((total, path.clone(), b.clone())); }
            }
            seen.extend(next.iter().map(|x| x.0.clone()));
            if next.is_empty() || seen.len() > 400_000 { break; }
            level = next;
        }
        let (_, path, b) = best?;
        out.extend(path.iter().map(|i| macros[*i].clone()));
        a = b;
    }
    let k = met(looks.last()?.0, &a)?;
    Some((out, TURNS[k], apply_p(&a, &turned[k])))
}

/// F2L with only a few algorithms (the basic inserts): one slot at a time, a breadth-first search over sequences of
/// them, as intuitive F2L does (take a piece out, pair the two pieces in the top layer, insert). Solved slots and the
/// cross are never broken on the way, so a step's effect on the slot's two pieces depends only on where those two
/// pieces are: the search runs over their positions (at most 24 x 24) and is quick.
fn search_f2l_slots(a0: &[char], tests: &[Test], inv: &[Test], macros: &[Macro]) -> Option<(Vec<Macro>, Vec<char>)> {
    let m = ms();
    let sols: Vec<&Vec<(usize, usize)>> = tests.iter().filter_map(|t| if let Test::Sol(sl) = t { Some(sl) } else { None }).collect();
    let centres = |sl: &Vec<(usize, usize)>| -> Vec<usize> { let mut v: Vec<usize> = sl.iter().map(|x| x.1).collect(); v.sort(); v };
    // slots: a corner and the edge whose two centres are among the corner's
    let mut slots: Vec<(usize, usize)> = vec![];
    for (ci, c) in sols.iter().enumerate() { if c.len() != 3 { continue; }
        for (ei, e) in sols.iter().enumerate() { if e.len() == 2 && centres(e).iter().all(|x| centres(c).contains(x)) { slots.push((ci, ei)); } } }
    let sol_ok = |sl: &Vec<(usize, usize)>, b: &[char]| sl.iter().all(|(s, c)| b[*s] == b[*c]);
    // where a piece is: for each of its colours, the sticker holding it
    let locate = |sl: &Vec<(usize, usize)>, b: &[char]| -> Vec<usize> {
        let want: Vec<char> = sl.iter().map(|x| b[x.1]).collect();
        for q in &m.all_pieces {
            if q.len() != want.len() { continue; }
            let mut have: Vec<char> = q.iter().map(|i| b[*i]).collect(); have.sort();
            let mut w2 = want.clone(); w2.sort();
            if have == w2 { return want.iter().map(|c| *q.iter().find(|i| b[**i] == *c).unwrap()).collect(); }
        }
        vec![]
    };
    let mut a = a0.to_vec();
    let mut out: Vec<Macro> = vec![];
    loop {
        let todo: Vec<&(usize, usize)> = slots.iter().filter(|(c, e)| !(sol_ok(sols[*c], &a) && sol_ok(sols[*e], &a))).collect();
        if todo.is_empty() { return Some((out, a)); }
        let keep: Vec<&Vec<(usize, usize)>> = slots.iter().filter(|(c, e)| sol_ok(sols[*c], &a) && sol_ok(sols[*e], &a)).flat_map(|(c, e)| [sols[*c], sols[*e]]).collect();
        let fine = |b: &[char]| inv.iter().all(|t| t.ok(b)) && keep.iter().all(|sl| sol_ok(sl, b));
        let mut best: Option<(usize, Vec<usize>, Vec<char>)> = None;
        for (c, e) in todo {
            let key = |b: &[char]| { let mut k = locate(sols[*c], b); k.extend(locate(sols[*e], b)); k };
            let mut seen: HashMap<Vec<usize>, ()> = HashMap::new();
            seen.insert(key(&a), ());
            let mut level: Vec<(Vec<char>, Vec<usize>, usize)> = vec![(a.clone(), vec![], 0)];
            let mut found: Option<(usize, Vec<usize>, Vec<char>)> = None;
            for _ in 0..8 {
                let mut next = vec![];
                for (b0, path, l0) in &level {
                    for (mi, mc) in macros.iter().enumerate() {
                        let b = apply_p(b0, &mc.p);
                        if !fine(&b) { continue; }
                        let k = key(&b); if seen.contains_key(&k) { continue; } seen.insert(k, ());
                        let mut p2 = path.clone(); p2.push(mi);
                        if sol_ok(sols[*c], &b) && sol_ok(sols[*e], &b) {
                            if found.as_ref().map(|f| l0 + mc.len < f.0).unwrap_or(true) { found = Some((l0 + mc.len, p2.clone(), b.clone())); }
                        }
                        next.push((b, p2, l0 + mc.len));
                    }
                }
                if found.is_some() || next.is_empty() { break; }
                level = next;
            }
            if let Some(f) = found { if best.as_ref().map(|b| f.0 < b.0).unwrap_or(true) { best = Some(f); } }
        }
        let (_, path, b) = best?;
        out.extend(path.iter().map(|i| macros[*i].clone()));
        a = b;
    }
}

// ---------- steps without algorithms ----------
fn cross_moves(cu: &Cubies) -> Vec<String> {
    static T: OnceLock<(Vec<usize>, Vec<([usize; 12], [u8; 12])>, Vec<i8>)> = OnceLock::new();
    let (ids, dest, dist) = T.get_or_init(|| {
        let mv = moves();
        let ids: Vec<usize> = tables().homes[1].iter().enumerate().filter(|(_, h)| h[1] == -1).map(|(i, _)| i).collect();
        let dest: Vec<([usize; 12], [u8; 12])> = mv.iter().map(|m| { let mut d = [0usize; 12]; let mut o = [0u8; 12]; for i in 0..12 { d[m.c.ep[i]] = i; o[m.c.ep[i]] = m.c.eo[i]; } (d, o) }).collect();
        let mut dist = vec![-1i8; 24usize.pow(4)];
        let start = ids.iter().fold(0, |s, i| s * 24 + (i << 1));
        dist[start] = 0; let mut q = vec![start]; let mut h = 0;
        while h < q.len() { let s = q[h]; h += 1; for mi in 0..18 { let t = step(s, &dest[mi]); if dist[t] < 0 { dist[t] = dist[s] + 1; q.push(t); } } }
        (ids, dest, dist)
    });
    fn step(s: usize, d: &([usize; 12], [u8; 12])) -> usize {
        let mut v = [0usize; 4]; let mut x = s; for k in (0..4).rev() { v[k] = x % 24; x /= 24; }
        v.iter().fold(0, |acc, w| { let (pos, o) = (w >> 1, w & 1); acc * 24 + ((d.0[pos] << 1) | ((o + d.1[pos] as usize) & 1)) })
    }
    let mut s = ids.iter().fold(0, |acc, id| { let pos = cu.ep.iter().position(|e| e == id).unwrap(); acc * 24 + ((pos << 1) | cu.eo[pos] as usize) });
    let mut toks = vec![];
    while dist[s] > 0 {
        for mi in 0..18 { let t = step(s, &dest[mi]); if dist[t] == dist[s] - 1 { toks.push(moves()[mi].name.clone()); s = t; break; } }
    }
    toks
}

fn eoline_moves(cu: &Cubies) -> Vec<String> {
    static T: OnceLock<(Vec<[usize; 12]>, usize, usize, Vec<i8>)> = OnceLock::new();
    let enc = |mk: usize, a: usize, b: usize| (mk * 12 + a) * 12 + b;
    let (dn, lf, lb, dist) = T.get_or_init(|| {
        let mv = moves();
        let dn: Vec<[usize; 12]> = mv.iter().map(|m| { let mut d = [0usize; 12]; for i in 0..12 { d[m.c.ep[i]] = i; } d }).collect();
        let h1 = &tables().homes[1];
        let lf = h1.iter().position(|h| *h == [0, -1, 1]).unwrap();
        let lb = h1.iter().position(|h| *h == [0, -1, -1]).unwrap();
        let mut dist = vec![-1i8; 4096 * 144];
        let st = enc(0, lf, lb); dist[st] = 0; let mut q = vec![st]; let mut h = 0;
        while h < q.len() {
            let x = q[h]; h += 1;
            let (b, a, mk) = (x % 12, (x / 12) % 12, x / 144);
            for mi in 0..18 {
                let m = &mv[mi].c; let mut nm = 0; for i in 0..12 { if ((mk >> m.ep[i]) & 1) ^ m.eo[i] as usize == 1 { nm |= 1 << i; } }
                let y = enc(nm, dn[mi][a], dn[mi][b]); if dist[y] < 0 { dist[y] = dist[x] + 1; q.push(y); }
            }
        }
        (dn, lf, lb, dist)
    });
    let mv = moves();
    let mut mk = 0; for i in 0..12 { if cu.eo[i] == 1 { mk |= 1 << i; } }
    let pos = |id: usize| cu.ep.iter().position(|e| *e == id).unwrap();
    let mut x = enc(mk, pos(*lf), pos(*lb));
    let mut toks = vec![];
    while dist[x] > 0 {
        for mi in 0..18 {
            let m = &mv[mi].c; let cm = x / 144; let mut nm = 0; for i in 0..12 { if ((cm >> m.ep[i]) & 1) ^ m.eo[i] as usize == 1 { nm |= 1 << i; } }
            let y = enc(nm, dn[mi][(x / 12) % 12], dn[mi][x % 12]);
            if dist[y] == dist[x] - 1 { toks.push(mv[mi].name.clone()); x = y; break; }
        }
    }
    toks
}

fn block_moves(cu: &Cubies, cs: &[V3], es: &[V3], faces: &[usize]) -> Option<Vec<String>> {
    let tb = tables();
    let (mut start, mut goal, mut types) = (vec![], vec![], vec![]);
    for p in cs { let k = tb.homes[0].iter().position(|h| h == p).unwrap(); let pos = cu.cp.iter().position(|x| *x == k).unwrap(); start.push(pos * 3 + cu.co[pos] as usize); goal.push(k * 3); types.push(PT::C); }
    for p in es { let k = tb.homes[1].iter().position(|h| h == p).unwrap(); let pos = cu.ep.iter().position(|x| *x == k).unwrap(); start.push(pos * 2 + cu.eo[pos] as usize); goal.push(k * 2); types.push(PT::E); }
    let mv: Vec<usize> = faces.iter().flat_map(|f| (0..3).map(move |k| f * 3 + k)).collect();
    search_pieces(&start, &goal, &types, &mv, 13, u64::MAX)
}

/// the parts of a step without algorithms: (moves, title suffix)
fn free_step(obj: &str, cu: &Cubies, tx: &dyn Fn(&str) -> String) -> Option<Vec<(Vec<String>, String)>> {
    match obj {
        "cross" => Some(vec![(cross_moves(cu), String::new())]),
        "eoline" => Some(vec![(eoline_moves(cu), String::new())]),
        "zzf2l" => {
            let l = block_moves(cu, &[[-1, -1, 1], [-1, -1, -1]], &[[-1, -1, 0], [-1, 0, 1], [-1, 0, -1]], &[0, 1, 4])?;
            let r = block_moves(&mul_moves(cu, &l), &[[1, -1, 1], [1, -1, -1]], &[[1, -1, 0], [1, 0, 1], [1, 0, -1]], &[0, 1])?;
            Some(vec![(l, format!(" / {}", tx("bloco_esquerdo"))), (r, format!(" / {}", tx("bloco_direito")))])
        }
        _ => None,
    }
}

#[derive(Clone, Debug)]
/// `groups` holds the whole piece of the solution; the first `n_pre` groups are the adjustments before the algorithm
/// and the last `n_post` the ones after it (see `with_adjusts`); `case`: the title of the case, when it is an algorithm
pub struct MSeg { pub title: String, pub case: Option<String>, pub gold: bool, pub groups: Vec<Group>, pub n_pre: usize, pub n_post: usize }

/// the pieces of a solution as the simulator lists them: each algorithm with only its own moves, and the turns
/// needed before / after it in a section of their own (`adj` is its title); two such sections in a row become one
pub fn with_adjusts(segs: Vec<MSeg>, adj: &str) -> Vec<(String, bool, Vec<Group>)> {
    let mut out: Vec<(String, bool, Vec<Group>)> = vec![];
    let mut put_adj = |out: &mut Vec<(String, bool, Vec<Group>)>, g: Vec<Group>| {
        if g.is_empty() { return; }
        match out.last_mut() { Some(l) if l.0 == adj && !l.1 => l.2.extend(g), _ => out.push((adj.to_string(), false, g)) }
    };
    fn tidy(g: Vec<Group>) -> Vec<Group> { normalize_turns(g) }
    for sg in segs {
        let mut g = sg.groups;
        let tail = g.split_off(g.len() - sg.n_post);
        let mid = g.split_off(sg.n_pre);
        put_adj(&mut out, g);
        out.push((sg.title, sg.gold, mid));
        put_adj(&mut out, tail);
    }
    for o in out.iter_mut() { if o.0 == adj && !o.1 { o.2 = tidy(std::mem::take(&mut o.2)); } }
    out
}

/// cube turns (x, y, z) never get a line of their own while the section has moves of the cube's layers: a turn
/// before the moves goes in the first line's "before" column, one after them in the last line's "after" column.
/// A section with only turns is one line: the first ones before, the others after (the empty middle)
pub fn normalize_turns(groups: Vec<Group>) -> Vec<Group> {
    let mut rows: Vec<Group> = vec![];
    let mut carry: Vec<String> = vec![];        // turns waiting for the next line that has moves
    let mut only: Vec<Vec<String>> = vec![];    // turn-only lines, in case no line has moves
    for g in groups {
        if g.1.is_empty() {
            let t: Vec<String> = g.3.iter().chain(g.4.iter()).cloned().collect();
            if rows.is_empty() { only.push(t.clone()); carry.extend(t); } else { let l = rows.len() - 1; rows[l].4.extend(t); }
            continue;
        }
        let mut g = g;
        if !carry.is_empty() { g.3 = carry.drain(..).chain(g.3.iter().cloned()).collect(); }
        rows.push(g);
    }
    if rows.is_empty() {
        let mut it = only.into_iter();
        let pre = it.next().unwrap_or_default();
        let post: Vec<String> = it.flatten().collect();
        if pre.is_empty() && post.is_empty() { return rows; }
        return vec![Group("l".into(), vec![], 1, pre, post)];
    }
    rows
}

/// one algorithm of a solution: its preparation (cube turn, U turn), the algorithm, the turns after; titled
/// "stage / case"
fn mseg(st: &crate::data::Stage, mc: &Macro) -> MSeg {
    let c = &st.cases[mc.ci];
    // columns: the "turn before/after" columns only hold cube turns (x, y, z); face turns of the preparation or of the
    // tail go in the move columns, in a line of their own, so every line's first move sits in the first move column
    let rot = |t: &String| matches!(t.chars().next(), Some('x' | 'y' | 'z'));
    let mut groups: Vec<Group> = vec![];
    let (mut pre, mut loose): (Vec<String>, Vec<String>) = (vec![], vec![]);
    for t in &mc.setup {
        if rot(t) {
            if !loose.is_empty() { groups.push(Group("l".into(), std::mem::take(&mut loose), 1, std::mem::take(&mut pre), vec![])); }
            pre.push(t.clone());
        } else { loose.push(t.clone()); }
    }
    if !loose.is_empty() { groups.push(Group("l".into(), std::mem::take(&mut loose), 1, std::mem::take(&mut pre), vec![])); }
    if !pre.is_empty() { groups.push(Group("l".into(), vec![], 1, std::mem::take(&mut pre), vec![])); }   // cube turns only
    let n_pre = groups.len();
    groups.extend(c.g.iter().cloned());
    if groups.len() == n_pre { groups.push(Group("l".into(), vec![], 1, vec![], vec![])); }
    let mid_end = groups.len();
    let (mut post, mut last_loose, mut lead_rots): (Vec<String>, Vec<String>, Vec<String>) = (vec![], vec![], vec![]);
    let mut lead = true;
    for t in &mc.tail {
        if rot(t) { if lead { lead_rots.push(t.clone()); } else { post.push(t.clone()); } }
        else {
            if lead && !lead_rots.is_empty() { groups.push(Group("l".into(), vec![], 1, std::mem::take(&mut lead_rots), vec![])); }
            if !last_loose.is_empty() && !post.is_empty() { groups.push(Group("l".into(), std::mem::take(&mut last_loose), 1, vec![], std::mem::take(&mut post))); }
            lead = false; last_loose.push(t.clone());
        }
    }
    if !lead_rots.is_empty() { groups.push(Group("l".into(), vec![], 1, lead_rots, vec![])); }
    if !last_loose.is_empty() { groups.push(Group("l".into(), last_loose, 1, vec![], post)); }
    let n_post = groups.len() - mid_end;
    let rest = c.t.strip_prefix(&format!("{} ", st.name)).unwrap_or("");
    let an = if !rest.is_empty() && !rest.chars().next().unwrap().is_ascii_digit() { rest.to_string() } else { c.t.clone() };
    MSeg { title: format!("{} / {}", st.name, an), case: Some(c.t.clone()), gold: true, groups, n_pre, n_post }
}

pub fn seg_tokens(segs: &[MSeg]) -> Vec<String> { segs.iter().flat_map(|s| flat_moves(&s.groups)).collect() }

/// solve a full cube with the method's stages and algorithms, under the method's `rules`; `enough(tokens)` stops as soon as it holds
pub fn solve_by_method(scheme: &[char; 6], state: &State, method: &Method, rules: &Rules, tx: &dyn Fn(&str) -> String, enough: Option<&dyn Fn(&[String]) -> bool>) -> Result<Vec<MSeg>, &'static str> {
    let m = ms();
    let cu0 = cubies_of(scheme, &col_of(state))?;
    let _ = cu0;
    let mut a: Vec<char> = vec!['g'; m.n];
    for s in state { a[m.idx[&skey(s.p, s.n)]] = s.c; }
    if method.stages.iter().any(|s| !m.tests.contains_key(s.objective.as_str()) || s.looks.iter().any(|o| !m.tests.contains_key(o.as_str()))) || method.intuitive.iter().any(|f| !["cross", "eoline", "zzf2l"].contains(&f.objetivo.as_str())) { return Err("algs"); }
    let mut segs: Vec<MSeg> = vec![];
    let mut done: Vec<&str> = vec![];
    let col_from = |a: &[char]| -> crate::motor::pieces::Col { state.iter().map(|s| (skey(s.p, s.n), a[m.idx[&skey(s.p, s.n)]])).collect() };
    for f in &method.intuitive {
        let cu = cubies_of(scheme, &col_from(&a))?;
        let parts = free_step(&f.objetivo, &cu, tx).ok_or("algs")?;
        if let Some(e) = enough { if e(&seg_tokens(&segs)) { return Ok(segs); } }
        for (toks, suf) in parts {
            if toks.is_empty() { continue; }
            a = apply_p(&a, &perm_of(&toks));
            segs.push(MSeg { title: format!("{}{}", f.nome, suf), case: None, gold: false, groups: vec![Group("l".into(), toks, 1, vec![], vec![])], n_pre: 0, n_post: 0 });
        }
        done.push(f.objetivo.as_str());
    }
    for st in &method.stages {
        if let Some(e) = enough { if e(&seg_tokens(&segs)) { return Ok(segs); } }
        let inv: Vec<Test> = done.iter().flat_map(|o| m.tests[o].clone()).collect();
        let tests = &m.tests[st.objective.as_str()];
        if !tests.iter().all(|t| t.ok(&a)) && rules.has(Some(&st.name), "solucao-por-olhares") {
            let mut macros = macros_of(&method.id, &st.name, &st.objective, &st.cases, false);
            macros.sort_by_key(|mc| st.cases[mc.ci].o);
            // the looks hold when only their cases are in use; with others too, one algorithm does the whole stage
            let place = |mc: &Macro| st.cases[mc.ci].gp.as_ref().map(|g| g.0);
            let by_look = !st.looks.is_empty() && st.cases.iter().all(|c| c.gp.is_some());
            let looks: Vec<(&[Test], Vec<Macro>)> = if by_look {
                st.looks.iter().enumerate().map(|(k, o)| (m.tests[o.as_str()].as_slice(), macros.iter().filter(|mc| place(mc) == Some(k as i64)).cloned().collect())).collect()
            } else { vec![(tests.as_slice(), macros)] };
            let (ms_, turn, a2) = search_looks(&a, &looks, &inv).ok_or("algs")?;
            for mc in ms_ {
                segs.push(mseg(st, &mc));
                if let Some(e) = enough { if e(&seg_tokens(&segs)) { return Ok(segs); } }
            }
            if !turn.is_empty() {
                let g = Group("l".into(), vec![turn.to_string()], 1, vec![], vec![]);
                match segs.last_mut() {
                    Some(sg) => { sg.groups.push(g); sg.n_post += 1; }
                    None => segs.push(MSeg { title: tx("ajustes"), case: None, gold: false, groups: vec![g], n_pre: 0, n_post: 0 }),
                }
            }
            a = a2;
        } else if !tests.iter().all(|t| t.ok(&a)) {
            let macros = macros_of(&method.id, &st.name, &st.objective, &st.cases, true);
            // F2L with only the basic inserts goes straight to the slot-by-slot search; otherwise it is the fallback
            let few = st.objective == "f2l" && st.cases.len() <= 8;
            let found = if few { search_f2l_slots(&a, tests, &inv, &macros) } else { None }
                .or_else(|| search_stage(&a, tests, &inv, &macros))
                .or_else(|| if st.objective == "f2l" && !few { search_f2l_slots(&a, tests, &inv, &macros) } else { None });
            let Some((ms_, a2)) = found else { return Err("algs") };
            for mc in ms_ {
                segs.push(mseg(st, &mc));
                if let Some(e) = enough { if e(&seg_tokens(&segs)) { return Ok(segs); } }
            }
            a = a2;
        }
        done.push(st.objective.as_str());
    }
    let _ = FACE_LETTERS;
    Ok(segs)
}

#[cfg(test)]
mod turn_tests {
    use super::*;
    fn g(m: &[&str], pre: &[&str], post: &[&str]) -> Group {
        let v = |a: &[&str]| a.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        Group("l".into(), v(m), 1, v(pre), v(post))
    }
    #[test]
    fn turns_join_lines_with_moves() {
        let r = normalize_turns(vec![g(&[], &["y"], &[]), g(&["U", "R"], &[], &[]), g(&[], &["x"], &[])]);
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].3.clone(), r[0].1.clone(), r[0].4.clone()), (vec!["y".to_string()], vec!["U".to_string(), "R".to_string()], vec!["x".to_string()]));
    }
    #[test]
    fn only_turns_make_one_line() {
        let r = normalize_turns(vec![g(&[], &["y"], &[]), g(&[], &["x"], &[])]);
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].3.clone(), r[0].4.clone()), (vec!["y".to_string()], vec!["x".to_string()]));
    }
}

/// the same picture of a case (the 3D stickers in any order, or the flat top view)
fn same_picture(a: &crate::data::Diagram, b: &crate::data::Diagram) -> bool {
    use crate::data::Diagram::{Flat, Persp};
    match (a, b) {
        (Flat(x), Flat(y)) => x == y,
        (Persp(x), Persp(y)) => { let (mut x, mut y) = (x.clone(), y.clone()); x.sort(); y.sort(); x == y }
        _ => false,
    }
}

/// the other methods that have, in the same stage, the same case (same picture) with another algorithm: (method index, case index).
/// Cases with the same algorithm count once: the one of a partial method wins over a complete one, and among equals the first in the
/// order of the methods. The algorithm of the case itself is never listed (the methods that share it are hidden).
pub fn alternatives(methods: &[Method], m: usize, stage: &str, i: usize) -> Vec<(usize, usize)> {
    let Some(c) = methods[m].stages.iter().find(|s| s.name == stage).and_then(|s| s.cases.get(i)) else { return vec![] };
    let own = canon(flat_moves(&c.g));
    let mut reps: Vec<(Vec<String>, usize, usize)> = vec![];                  // one entry per algorithm: (moves, method, case)
    for (k, o) in methods.iter().enumerate() {
        if k == m { continue; }
        let Some(st) = o.stages.iter().find(|s| s.name == stage) else { continue };
        let Some(j) = st.cases.iter().position(|x| same_picture(&x.d, &c.d)) else { continue };
        let t = canon(flat_moves(&st.cases[j].g));
        if t == own { continue; }
        match reps.iter_mut().find(|r| r.0 == t) {
            Some(r) => if o.partial && !methods[r.1].partial { r.1 = k; r.2 = j; },     // methods come in order: only a partial one displaces a complete one
            None => reps.push((t, k, j)),
        }
    }
    let mut out: Vec<(usize, usize)> = reps.into_iter().map(|r| (r.1, r.2)).collect();
    out.sort();
    out
}

/// the moves for comparing two algorithms: the half turn clockwise and counter-clockwise are the same move
fn canon(v: Vec<String>) -> Vec<String> { v.into_iter().map(|t| t.replace("2'", "2")).collect() }

/// a button of a case: another algorithm for it. `cross`: it comes from another stage (it solves the case, but the case is not its own)
#[derive(Clone, Debug)]
pub struct Alt { pub method: usize, pub stage: String, pub case: usize, pub cross: bool, pub groups: Vec<Group> }

/// the objectives that come before `obj` in the methods that have it (the cross, the first layer...): what an algorithm must not undo
fn prereqs(methods: &[Method], obj: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for me in methods {
        let mut done: Vec<String> = me.intuitive.iter().map(|f| f.objetivo.clone()).collect();
        for st in &me.stages {
            if st.objective == obj { for d in done { if !out.contains(&d) { out.push(d); } } break; }
            done.push(st.objective.clone());
        }
    }
    out
}

/// how an algorithm may be used for a stage: turns of the cube before, top-layer turns before and after (as the stage's own macros)
struct Prep { p: Perm, len: usize, setup: Vec<String>, tail: Vec<String> }
fn preps(methods: &[Method], k: usize, stage: &str, case: usize, slot_dep: bool, post_auf: bool) -> Vec<Prep> {
    static CACHE: OnceLock<Mutex<HashMap<String, std::sync::Arc<Vec<Prep>>>>> = OnceLock::new();
    let key = format!("{}|{}|{}|{}|{}", methods[k].id, stage, case, slot_dep, post_auf);
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(v) = cache.lock().unwrap().get(&key) { return v.iter().map(|x| Prep { p: x.p.clone(), len: x.len, setup: x.setup.clone(), tail: x.tail.clone() }).collect(); }
    let m = ms();
    let st = methods[k].stages.iter().find(|s| s.name == stage).unwrap();
    let flat = flat_moves(&st.cases[case].g);
    let auf: [&[&str]; 4] = [&[], &["U"], &["U2"], &["U'"]];
    let rots: Vec<&[&str]> = if slot_dep { vec![&[], &["y"], &["y2"], &["y'"]] } else { vec![&[]] };
    let posts: Vec<&[&str]> = if post_auf { auf.to_vec() } else { vec![&[]] };
    let mut out = vec![];
    for rot in &rots { for pre in &auf { for pst in &posts {
        let setup: Vec<String> = rot.iter().chain(pre.iter()).map(|s| s.to_string()).collect();
        let toks: Vec<String> = setup.iter().cloned().chain(flat.iter().cloned()).chain(pst.iter().map(|s| s.to_string())).collect();
        let pa = perm_of(&toks);
        let Some(w) = m.rots.iter().find(|r| { let q = compose(&pa, &r.1); m.cen.iter().all(|s| q[*s] as usize == *s) }) else { continue };
        let p = compose(&pa, &w.1);
        let tail: Vec<String> = pst.iter().map(|s| s.to_string()).collect();          // the turn of the cube that puts the centres back is not shown: the algorithms listed never end with one
        out.push(Prep { p, len: setup.len() + flat.len() + tail.len(), setup, tail });
    }}}
    let arc = std::sync::Arc::new(out);
    cache.lock().unwrap().insert(key, arc.clone());
    arc.iter().map(|x| Prep { p: x.p.clone(), len: x.len, setup: x.setup.clone(), tail: x.tail.clone() }).collect()
}

/// the algorithms of other stages (of any method) that solve the case: applied to its starting position (after turns of the top layer
/// or of the cube) they reach the stage's objective without undoing what came before. A case's algorithm may solve another's
/// without the opposite being true. `listed`: the algorithms already offered (never repeated).
fn cross_alts(methods: &[Method], m: usize, stage: &str, i: usize, listed: &[Vec<String>]) -> Vec<Alt> {
    let ms = ms();
    let Some(st) = methods[m].stages.iter().find(|s| s.name == stage) else { return vec![] };
    let Some(c) = st.cases.get(i) else { return vec![] };
    let obj = st.objective.as_str();
    let Some(tests) = ms.tests.get(obj) else { return vec![] };
    let inv_objs = prereqs(methods, obj);
    let inv: Vec<&Test> = inv_objs.iter().filter_map(|o| ms.tests.get(o.as_str())).flatten().collect();
    let scheme = ['A', 'B', 'C', 'D', 'E', 'F'];
    let mut a: Vec<char> = vec!['g'; ms.n];
    for s in &crate::cube::start_state(&scheme, &flat_moves(&c.g), &[]) { a[ms.idx[&skey(s.p, s.n)]] = s.c; }
    if tests.iter().all(|t| t.ok(&a)) { return vec![]; }
    let (slot_dep, post_auf) = (["f2l", "l1", "l2"].contains(&obj), ["pll", "cruzl3", "quinasl3"].contains(&obj));
    let mut found: Vec<(Vec<String>, Alt)> = vec![];
    for (k, o) in methods.iter().enumerate() { for ys in &o.stages { if ys.name == stage { continue; } for (j, yc) in ys.cases.iter().enumerate() {
        let mut best: Option<Prep> = None;
        for pp in preps(methods, k, &ys.name, j, slot_dep, post_auf) {
            if best.as_ref().map(|b| pp.len >= b.len).unwrap_or(false) { continue; }
            let b = apply_p(&a, &pp.p);
            if tests.iter().all(|t| t.ok(&b)) && inv.iter().all(|t| t.ok(&b)) { best = Some(pp); }
        }
        let Some(pp) = best else { continue };
        let toks: Vec<String> = canon(pp.setup.iter().cloned().chain(flat_moves(&yc.g)).chain(pp.tail.iter().cloned()).collect());
        if listed.contains(&toks) { continue; }
        let mut groups = vec![];
        if !pp.setup.is_empty() { groups.push(Group("l".into(), pp.setup.clone(), 1, vec![], vec![])); }
        groups.extend(yc.g.iter().cloned());
        if !pp.tail.is_empty() { groups.push(Group("l".into(), pp.tail.clone(), 1, vec![], vec![])); }
        let alt = Alt { method: k, stage: ys.name.clone(), case: j, cross: true, groups };
        match found.iter_mut().find(|f| f.0 == toks) {
            Some(f) => if o.partial && !methods[f.1.method].partial { f.1 = alt; },       // the same algorithm twice: a partial method wins, then the first
            None => found.push((toks, alt)),
        }
    }}}
    // at most two, the ones with fewer turns of the faces (turns of the whole cube do not count); equal ones keep the order of the methods
    let turns = |t: &Vec<String>| t.iter().filter(|x| !matches!(x.chars().next(), Some('x' | 'y' | 'z'))).count();
    found.sort_by_key(|f| turns(&f.0));
    found.truncate(MAX_CROSS);
    found.into_iter().map(|f| f.1).collect()
}

/// how many gray buttons (algorithms from other stages) a case offers at most
pub const MAX_CROSS: usize = 2;

/// every button of a case after its own: the other methods' algorithms for the same case, then (gray) the ones from other stages that solve it
pub fn all_alts(methods: &[Method], m: usize, stage: &str, i: usize) -> Vec<Alt> {
    static CACHE: OnceLock<Mutex<HashMap<String, Vec<Alt>>>> = OnceLock::new();
    let key = format!("{}|{}|{}", methods[m].id, stage, i);
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(v) = cache.lock().unwrap().get(&key) { return v.clone(); }
    let mut out: Vec<Alt> = vec![];
    let mut listed: Vec<Vec<String>> = vec![];
    if let Some(c) = methods[m].stages.iter().find(|s| s.name == stage).and_then(|s| s.cases.get(i)) {
        listed.push(canon(flat_moves(&c.g)));
        for (k, j) in alternatives(methods, m, stage, i) {
            let oc = &methods[k].stages.iter().find(|s| s.name == stage).unwrap().cases[j];
            listed.push(canon(flat_moves(&oc.g)));
            out.push(Alt { method: k, stage: stage.to_string(), case: j, cross: false, groups: oc.g.clone() });
        }
        out.extend(cross_alts(methods, m, stage, i, &listed));
    }
    cache.lock().unwrap().insert(key, out.clone());
    out
}
