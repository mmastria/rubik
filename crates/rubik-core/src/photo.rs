//! Reading a cube from a photo, PIXELS ONLY: perspective camera of the cube, sticker sampling and colour costs.
//! Everything that decides what those colours mean (rules, pieces, stage, cases, options) lives in `motor`.

use crate::cube::{LETTERS, dot, skey, vis, V3};
use std::collections::HashMap;

pub const PCAM0: [f64; 12] = [0.055099, -0.030535, -0.109437, 0.391161, 0.00741, -0.096864, 0.009869, 0.429612, -0.060071, -0.060686, -0.058106, 0.791378];
pub type P2 = [f64; 2];

pub struct Img { pub w: usize, pub h: usize, pub px: Vec<u8> }
impl Img {
    fn at(&self, x: i64, y: i64) -> [u8; 3] {
        if x < 0 || y < 0 || x >= self.w as i64 || y >= self.h as i64 { return [0, 0, 0]; }   // like getImageData outside the canvas
        let i = (y as usize * self.w + x as usize) * 4;
        [self.px[i], self.px[i + 1], self.px[i + 2]]
    }
}

/// where the photo sits in the square analysis canvas (fractions)
#[derive(Clone, Copy, Debug, serde::Deserialize, serde::Serialize, PartialEq)]
pub struct Rect { pub ox: f64, pub oy: f64, pub w: f64, pub h: f64 }
impl Rect { pub fn map(&self, q: P2) -> P2 { [self.ox + q[0] * self.w, self.oy + q[1] * self.h] } }

pub fn cam_proj(c: &[f64; 12], x: f64, y: f64, z: f64) -> P2 {
    let q0 = c[0] * x + c[1] * y + c[2] * z + c[3];
    let q1 = c[4] * x + c[5] * y + c[6] * z + c[7];
    let q2 = c[8] * x + c[9] * y + c[10] * z + c[11];
    [q0 / q2, q1 / q2]
}

/// the 27 stickers a photo shows (U, F, R faces)

pub fn sticker_corners(c: &[f64; 12], p: V3, n: V3) -> (P2, [P2; 4]) {
    let ax: Vec<[f64; 3]> = (0..3).filter(|i| n[*i] == 0).map(|i| { let mut a = [0.0; 3]; a[i] = 1.0; a }).collect();
    let ctr: [f64; 3] = [0, 1, 2].map(|i| p[i] as f64 + 0.5 * n[i] as f64);
    let mut quad = [[0.0; 2]; 4];
    for (k, (s, t)) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().enumerate() {
        let v: [f64; 3] = [0, 1, 2].map(|i| ctr[i] + 0.47 * (s * ax[0][i] + t * ax[1][i]));
        quad[k] = cam_proj(c, v[0], v[1], v[2]);
    }
    (cam_proj(c, ctr[0], ctr[1], ctr[2]), quad)
}

pub fn rgb2hsv(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let (r, g, b) = (r / 255.0, g / 255.0, b / 255.0);
    let mx = r.max(g).max(b); let mn = r.min(g).min(b); let d = mx - mn;
    let mut h = 0.0;
    if d != 0.0 {
        h = if mx == r { ((g - b) / d) % 6.0 } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
        h *= 60.0; if h < 0.0 { h += 360.0; }
    }
    (h, if mx != 0.0 { d / mx } else { 0.0 }, mx)
}

#[derive(Clone, Copy, Debug)]
pub struct Ref { pub rg: f64, pub h: f64 }

pub fn hue_dist(a: f64, b: f64) -> f64 { let d = (a - b).abs(); if d > 180.0 { 360.0 - d } else { d } }
pub fn near_ref(h: f64, s: f64, r: Option<Ref>) -> bool { r.map(|r| s >= 0.18 && hue_dist(h, r.h) <= 15.0).unwrap_or(false) }

/// photo context: colour scheme, top colour, the colour banned from the visible stickers, the top-centre reference
#[derive(Clone, Copy)]
pub struct Ctx { pub top: char, pub ban: Option<char>, pub rf: Option<Ref>, pub opp: fn(char, &[char; 6]) -> char, pub scheme: [char; 6] }


pub fn classify0(rgb: [f64; 3], cx: &Ctx) -> Option<char> {
    let [r, g, b] = rgb;
    let mx = r.max(g).max(b); let mn = r.min(g).min(b); let v = mx / 255.0; let sat = if mx != 0.0 { (mx - mn) / mx } else { 0.0 };
    if v < 0.15 { return None; }
    if sat < 0.42 && v >= 0.30 && near_ref(rgb2hsv(r, g, b).0, sat, cx.rf) { return Some(cx.top); }
    if sat < 0.42 { return if v < 0.30 { None } else { Some('W') }; }
    let h = rgb2hsv(r, g, b).0;
    if h < 70.0 || h >= 330.0 { return Some(if h < 11.5 || h >= 330.0 { 'R' } else if h < 37.0 { 'O' } else { 'Y' }); }
    let thr = cx.rf.map(|f| 0.78f64.min(0.5 * (f.rg + 0.67))).unwrap_or(0.78);
    if h < 170.0 { return Some(if r / g.max(1.0) >= thr { 'Y' } else { 'G' }); }
    if h < 280.0 { return Some('B'); }
    Some('R')
}
pub fn classify(rgb: [f64; 3], cx: &Ctx) -> Option<char> {
    let c = classify0(rgb, cx);
    if cx.ban.is_none() || c != cx.ban { return c; }
    let h = rgb2hsv(rgb[0], rgb[1], rgb[2]).0;
    if cx.top == 'Y' && (40.0..130.0).contains(&h) { Some(cx.top) } else { None }
}

pub type Costs = [f64; 6];
pub fn li(l: char) -> usize { LETTERS.iter().position(|x| *x == l).unwrap() }

pub fn col_costs(rgb: [f64; 3], cx: &Ctx) -> Costs {
    let [r, g, _b] = rgb;
    let (h, s, v) = rgb2hsv(rgb[0], rgb[1], rgb[2]);
    if v < 0.15 { return [1.0; 6]; }
    let pale = near_ref(h, s, cx.rf);
    let hd = |c: f64, t: f64| hue_dist(h, c) / t;
    let sc = if s < 0.55 && !pale { (0.55 - s) / 0.2 } else { 0.0 };
    let thr = cx.rf.map(|f| 0.78f64.min(0.5 * (f.rg + 0.67))).unwrap_or(0.78);
    let yg = (r / g.max(1.0) - thr) / 0.10;
    let mut o = [0.0; 6];
    o[li('W')] = ((s - 0.22) / 0.22).clamp(0.0, 3.0) + if v < 0.3 { 1.0 } else { 0.0 } + if (180.0..270.0).contains(&h) && s > 0.28 { (s - 0.28) * 8.0 } else { 0.0 } + if pale { 2.0 } else { 0.0 };
    o[li('R')] = hd(5.0, 6.0) + sc;
    o[li('O')] = hd(21.0, 8.0) + sc;
    // a yellow in shadow turns brownish (more red than green), never olive: dark and not clearly red-over-green is no yellow
    let dark_olive = if v < 0.45 && r / g.max(1.0) < 0.9 { (0.9 - r / g.max(1.0)) / 0.1 } else { 0.0 };
    o[li('Y')] = (if h < 56.0 { (56.0 - h) / 14.0 } else { 0.0 }).max((-yg).max(0.0)).max(if h > 100.0 && h < 300.0 { (h - 100.0) / 22.0 } else { 0.0 }).max(if h >= 300.0 { 5.0 } else { 0.0 }) + dark_olive + sc;
    // between yellow and green (hue 56-100) red/green decides: a dark olive green under warm light has a yellowish hue
    // but much less red than any yellow
    o[li('G')] = (if h < 56.0 { (100.0 - h) / 22.0 } else if h < 100.0 { (100.0 - h) / 60.0 } else if h > 130.0 { (h - 130.0) / 25.0 } else { 0.0 }).max(yg.max(0.0)) + sc;
    o[li('B')] = (if h >= 100.0 { hd(215.0, 35.0).max(0.0) } else { 5.0 }) + sc;
    if let Some(bn) = cx.ban { o[li(bn)] = 9.0; }
    o
}

pub fn cost_of(rgb: [f64; 3], samp: Option<&Vec<[f64; 3]>>, cx: &Ctx) -> Costs {
    let Some(sm) = samp else { return col_costs(rgb, cx) };
    let cs: Vec<Costs> = sm.iter().map(|v| col_costs(*v, cx)).collect();
    let mut out = [0.0; 6]; let mut share = [0.0; 6];
    for c in &cs {
        let mut b = 0; for l in 0..6 { if c[l] < c[b] { b = l; } }
        share[b] += 1.0;
        for l in 0..6 { out[l] += c[l].min(3.0); }
    }
    for l in 0..6 { out[l] /= cs.len() as f64; share[l] /= cs.len() as f64; }
    if let Some(bn) = cx.ban { out[li(bn)] = 9.0; share[li(bn)] = 0.0; }
    if share.iter().cloned().fold(0.0, f64::max) < 0.6 { for l in 0..6 { out[l] = if share[l] >= 0.2 { 0.8 } else { 2.8 }; } }
    out
}
pub fn order(c: &Costs) -> Vec<usize> { let mut o: Vec<usize> = (0..6).collect(); o.sort_by(|a, b| c[*a].partial_cmp(&c[*b]).unwrap()); o }

// ---------- geometry: the cube's outline -> camera ----------
fn solve_ls(a: &[Vec<f64>], b: &[f64]) -> Option<Vec<f64>> {
    let n = a[0].len();
    let mut m = vec![vec![0.0; n + 1]; n];
    for (r, row) in a.iter().enumerate() { for i in 0..n { for j in 0..n { m[i][j] += row[i] * row[j]; } m[i][n] += row[i] * b[r]; } }
    for i in 0..n {
        let mut p = i; for r in i + 1..n { if m[r][i].abs() > m[p][i].abs() { p = r; } }
        m.swap(i, p); if m[i][i].abs() < 1e-12 { return None; }
        for r in 0..n { if r != i { let f = m[r][i] / m[i][i]; for c in i..=n { m[r][c] -= f * m[i][c]; } } }
    }
    Some((0..n).map(|i| m[i][n] / m[i][i]).collect())
}
const CUBE7: [[f64; 3]; 7] = [[-1.5, 1.5, 1.5], [-1.5, -1.5, 1.5], [1.5, -1.5, 1.5], [1.5, -1.5, -1.5], [1.5, 1.5, -1.5], [-1.5, 1.5, -1.5], [1.5, 1.5, 1.5]];
fn inner_vertex(h: &[P2]) -> P2 {
    let hm = |p: P2| [p[0], p[1], 1.0];
    let cr = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let l = |a: P2, b: P2| cr(hm(a), hm(b));
    let vx = cr(l(h[2], h[1]), l(h[4], h[5])); let vy = cr(l(h[0], h[1]), l(h[4], h[3]));
    let v = cr(cr(hm(h[0]), vx), cr(hm(h[2]), vy));
    if v[2].abs() < 1e-9 * (v[0].abs() + v[1].abs() + 1e-9) { return [h[0][0] + h[2][0] - h[1][0], h[0][1] + h[2][1] - h[1][1]]; }
    [v[0] / v[2], v[1] / v[2]]
}
pub fn fit_camera(h7: &[P2]) -> Option<[f64; 12]> {
    let (mut a, mut b) = (vec![], vec![]);
    for (i, q) in h7.iter().enumerate() {
        let [x, y, z] = CUBE7[i];
        a.push(vec![x, y, z, 1.0, 0.0, 0.0, 0.0, 0.0, -q[0] * x, -q[0] * y, -q[0] * z]); b.push(q[0]);
        a.push(vec![0.0, 0.0, 0.0, 0.0, x, y, z, 1.0, -q[1] * x, -q[1] * y, -q[1] * z]); b.push(q[1]);
    }
    let p = solve_ls(&a, &b)?;
    let mut out = [1.0; 12]; out[..11].copy_from_slice(&p); Some(out)
}
fn hex_from_hull(hh: &[P2]) -> Option<Vec<P2>> {
    let n = hh.len(); if n < 6 { return None; }
    use std::f64::consts::PI;
    let ang = |i: usize| { let a = hh[i]; let b = hh[(i + 1) % n]; (b[1] - a[1]).atan2(b[0] - a[0]) };
    let da = |a: f64, b: f64| { let mut d = a - b; while d > PI { d -= 2.0 * PI; } while d < -PI { d += 2.0 * PI; } d };
    let (mut st, mut mx) = (0, 0.0);
    for i in 0..n { let d = da(ang(i), ang((i + n - 1) % n)).abs(); if d > mx { mx = d; st = i; } }
    struct Run { pts: Vec<P2>, len: f64, first: f64, last: f64 }
    let mut runs: Vec<Run> = vec![];
    for k in 0..n {
        let i = (st + k) % n; let a = hh[i]; let b = hh[(i + 1) % n]; let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        let cont = runs.last().map(|c| da(ang(i), c.last).abs() < 0.21 && da(ang(i), c.first).abs() < 0.45).unwrap_or(false);
        if cont { let c = runs.last_mut().unwrap(); c.pts.push(b); c.len += len; c.last = ang(i); }
        else { runs.push(Run { pts: vec![a, b], len, first: ang(i), last: ang(i) }); }
    }
    if runs.len() < 6 { return None; }
    let mut idx: Vec<usize> = (0..runs.len()).collect();
    idx.sort_by(|a, b| runs[*b].len.partial_cmp(&runs[*a].len).unwrap());
    let mut top: Vec<usize> = idx[..6].to_vec(); top.sort();
    let lines: Vec<(P2, P2)> = top.iter().map(|i| {
        let p = &runs[*i].pts; let cx = p.iter().map(|q| q[0]).sum::<f64>() / p.len() as f64; let cy = p.iter().map(|q| q[1]).sum::<f64>() / p.len() as f64;
        let (mut sxx, mut sxy, mut syy) = (0.0, 0.0, 0.0);
        for q in p { let x = q[0] - cx; let y = q[1] - cy; sxx += x * x; sxy += x * y; syy += y * y; }
        let th = 0.5 * (2.0 * sxy).atan2(sxx - syy); ([cx, cy], [th.cos(), th.sin()])
    }).collect();
    let gc = [hh.iter().map(|p| p[0]).sum::<f64>() / n as f64, hh.iter().map(|p| p[1]).sum::<f64>() / n as f64];
    let rad = hh.iter().map(|p| (p[0] - gc[0]).hypot(p[1] - gc[1])).fold(0.0, f64::max);
    let mut out = vec![];
    for i in 0..6 {
        let (ac, ad) = lines[i]; let (bc, bd) = lines[(i + 1) % 6];
        let det = ad[0] * bd[1] - ad[1] * bd[0]; if det.abs() < 0.05 { return None; }
        let t = ((bc[0] - ac[0]) * bd[1] - (bc[1] - ac[1]) * bd[0]) / det;
        let q = [ac[0] + ad[0] * t, ac[1] + ad[1] * t];
        if (q[0] - gc[0]).hypot(q[1] - gc[1]) > 1.35 * rad { return None; }
        out.push(q);
    }
    Some(out)
}
/// nudge the 7 anchor points so that each sticker's inside is as uniform in colour as possible
fn refine7(h7: &[P2], img: &Img, r: &Rect) -> Vec<P2> {
    let s = img.w as f64;
    let cams: Vec<([f64; 3], Vec<[f64; 3]>)> = vis().iter().map(|(p, n)| {
        let ax = (0..3).filter(|i| n[*i] == 0).map(|i| { let mut a = [0.0; 3]; a[i] = 1.0; a }).collect();
        ([0, 1, 2].map(|i| p[i] as f64 + 0.5 * n[i] as f64), ax)
    }).collect();
    let mut offs = vec![]; for a in -2..=2 { for b in -2..=2 { offs.push((a as f64 * 0.14, b as f64 * 0.14)); } }
    let px = |x: f64, y: f64| { let xx = ((r.ox + x * r.w) * s).round().clamp(0.0, s - 1.0) as i64; let yy = ((r.oy + y * r.h) * s).round().clamp(0.0, s - 1.0) as i64; let c = img.at(xx, yy); [c[0] as f64 / 255.0, c[1] as f64 / 255.0, c[2] as f64 / 255.0] };
    let h0: Vec<P2> = h7.to_vec();
    let cost = |h: &[P2]| -> f64 {
        let Some(p) = fit_camera(h) else { return 1e9 };
        let mut tot = 0.0;
        for (ctr, ax) in &cams {
            let mut m = [0.0; 3]; let mut smp = vec![];
            for (sa, tb) in &offs { let v: [f64; 3] = [0, 1, 2].map(|i| ctr[i] + sa * ax[0][i] + tb * ax[1][i]); let q = cam_proj(&p, v[0], v[1], v[2]); let rgb = px(q[0], q[1]); for k in 0..3 { m[k] += rgb[k] / offs.len() as f64; } smp.push(rgb); }
            let mut var = [0.0; 3]; for rgb in &smp { for k in 0..3 { var[k] += (rgb[k] - m[k]).powi(2) / offs.len() as f64; } }
            tot += var[0] + var[1] + var[2];
        }
        let reg: f64 = h.iter().zip(&h0).map(|(q, o)| (q[0] - o[0]).powi(2) + (q[1] - o[1]).powi(2)).sum();
        tot + 0.5 * reg
    };
    let mut h = h0.clone(); let mut best = cost(&h);
    for st in [0.016, 0.008, 0.004, 0.002] {
        for _ in 0..3 {
            let mut moved = false;
            for i in 0..h.len() { for a in 0..2 { for sg in [-1.0, 1.0] {
                let q = h[i][a]; h[i][a] = q + sg * st; let cc = cost(&h);
                if cc < best - 1e-9 { best = cc; moved = true; } else { h[i][a] = q; }
            }}}
            if !moved { break; }
        }
    }
    h
}

/// the seed mask for GrabCut (labels 0 bg, 1 fg, 2 probable bg, 3 probable fg on a 240x240 grid), from a colour mask
/// of the cube on a 160x160 copy of the image; None when no plausible cube shape is found
pub fn grabcut_seed(img: &Img, r: &Rect) -> Option<Vec<u8>> {
    const W: usize = 160; let n = W * W;
    let k = img.w / W;
    let mut px = vec![[0f64; 3]; n];
    for y in 0..W { for x in 0..W {                                // box average to 160 px
        let mut acc = [0.0; 3];
        for dy in 0..k { for dx in 0..k { let c = img.at((x * k + dx) as i64, (y * k + dy) as i64); for i in 0..3 { acc[i] += c[i] as f64; } } }
        px[y * W + x] = acc.map(|v| v / (k * k) as f64);
    }}
    let (x0, x1, y0, y1) = (r.ox * W as f64, (r.ox + r.w) * W as f64, r.oy * W as f64, (r.oy + r.h) * W as f64);
    let mut m = vec![0u8; n];
    for y in 0..W { for x in 0..W {
        let i = y * W + x; let [rr, g, b] = px[i];
        let (xf, yf) = (x as f64, y as f64);
        if xf < x0 + 1.0 || xf > x1 - 2.0 || yf < y0 + 1.0 || yf > y1 - 2.0 { continue; }
        let (h, s, v) = rgb2hsv(rr, g, b);
        let chroma = if (45.0..330.0).contains(&h) { s >= 0.55 && v > 0.15 } else if (8.0..45.0).contains(&h) { s >= 0.82 && v >= 0.6 } else { s >= 0.7 && v >= 0.2 };
        if chroma { m[i] = 1; }
    }}
    let morph = |src: &[u8], rad: i64, grow: bool| -> Vec<u8> {
        let mut out = vec![0u8; n];
        for y in 0..W as i64 { for x in 0..W as i64 {
            let (mut any, mut all) = (false, true);
            for dy in -rad..=rad { for dx in -rad..=rad { let (xx, yy) = (x + dx, y + dy); let v = if xx < 0 || yy < 0 || xx >= W as i64 || yy >= W as i64 { 0 } else { src[(yy * W as i64 + xx) as usize] }; if v != 0 { any = true; } else { all = false; } } }
            out[(y * W as i64 + x) as usize] = if grow { any as u8 } else { all as u8 };
        }}
        out
    };
    let c = morph(&morph(&morph(&morph(&m, 2, false), 2, true), 3, true), 3, false);
    let mut lab = vec![0i32; n]; let (mut best_l, mut best_n, mut nl) = (0, 0, 0);
    for i in 0..n { if c[i] != 0 && lab[i] == 0 {
        nl += 1; let mut cnt = 0; let mut stack = vec![i]; lab[i] = nl;
        while let Some(q) = stack.pop() {
            cnt += 1; let (x, y) = ((q % W) as i64, (q / W) as i64);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] { let (xx, yy) = (x + dx, y + dy); if xx < 0 || yy < 0 || xx >= W as i64 || yy >= W as i64 { continue; } let j = (yy * W as i64 + xx) as usize; if c[j] != 0 && lab[j] == 0 { lab[j] = nl; stack.push(j); } }
        }
        if cnt > best_n { best_n = cnt; best_l = nl; }
    }}
    if (best_n as f64) < n as f64 * 0.01 || (best_n as f64) > n as f64 * 0.7 { return None; }
    let comp: Vec<u8> = lab.iter().map(|l| (*l == best_l) as u8).collect();
    let near = morph(&comp, 6, true); let far = morph(&comp, 16, true); let core = morph(&comp, 4, false);
    const S: usize = 240;
    let (ex0, ex1, ey0, ey1) = (r.ox * S as f64, (r.ox + r.w) * S as f64, r.oy * S as f64, (r.oy + r.h) * S as f64);
    let mut d = vec![0u8; S * S];
    for y in 0..S { for x in 0..S {
        let j = (y * W / S) * W + (x * W / S);
        let (xf, yf) = (x as f64, y as f64);
        d[y * S + x] = if xf < ex0 + 2.0 || xf > ex1 - 3.0 || yf < ey0 + 2.0 || yf > ey1 - 3.0 || far[j] == 0 { 0 } else if core[j] != 0 { 1 } else if near[j] != 0 { 3 } else { 2 };
    }}
    Some(d)
}

/// the cube's outline (GrabCut's convex hull, fractions of the canvas) -> the camera of the photo (photo-relative)
/// The outline of a cube seen from a corner is a hexagon whose opposite sides are parallel and about the same length
/// (a little shorter at the back). When the mask leaks into a background of a face's colour (a pink mat next to the red
/// face), one corner runs away and both sides meeting there disagree with their opposite sides. The parallel test
/// cannot tell that corner from the opposite one, so the colour mask decides: the runaway corner is the one far from
/// the cube's sure part (`core`: the GrabCut seed, label 1, `cs` x `cs`). That corner is put back where the opposite
/// sides say it is. Order: the cube's 6 outer corners (CUBE7[0..6]); points in canvas fractions.
pub fn regular_hex(h: Vec<P2>, core: Option<(&[u8], usize)>) -> Vec<P2> {
    let Some((core, cs)) = core else { return h };
    let sub = |a: P2, b: P2| [a[0] - b[0], a[1] - b[1]];
    let add = |a: P2, b: P2| [a[0] + b[0], a[1] + b[1]];
    let len = |a: P2| a[0].hypot(a[1]);
    let e = |i: usize| sub(h[(i + 1) % 6], h[i % 6]);                  // side i: corner i -> corner i+1
    // how far side i is from its opposite side i+3 (reversed): length ratio and angle
    let bad = |i: usize| -> f64 {
        let (a, b) = (e(i), e(i + 3));
        let (la, lb) = (len(a), len(b));
        if la < 1e-9 || lb < 1e-9 { return 9.0; }
        let cos = -(a[0] * b[0] + a[1] * b[1]) / (la * lb);
        (la / lb).ln().abs() + cos.clamp(-1.0, 1.0).acos()
    };
    let score: Vec<f64> = (0..6).map(|k| bad((k + 5) % 6).min(bad(k))).collect();   // both sides at corner k are off
    let k = (0..6).max_by(|a, b| score[*a].partial_cmp(&score[*b]).unwrap()).unwrap();
    if score[k] < 0.65 { return h; }                                     // within perspective (real photos: up to 0.5): keep it
    let dist = |q: P2| -> f64 {
        let mut best = f64::INFINITY;
        for y in 0..cs { for x in 0..cs { if core[y * cs + x] == 1 {
            let d = ((x as f64 + 0.5) / cs as f64 - q[0]).hypot((y as f64 + 0.5) / cs as f64 - q[1]);
            if d < best { best = d; }
        }}}
        best
    };
    let (da, db) = (dist(h[k]), dist(h[(k + 3) % 6]));
    let k = if da >= db { k } else { (k + 3) % 6 };
    let (far, near) = (da.max(db), da.min(db));
    if far < 0.03 || far < 1.5 * near { return h; }                     // no corner clearly outside the cube's colours
    // corner k from each neighbour, along the opposite side of the side between them
    let from_prev = add(h[(k + 5) % 6], sub(h[(k + 2) % 6], h[(k + 3) % 6]));
    let from_next = add(h[(k + 1) % 6], sub(h[(k + 4) % 6], h[(k + 3) % 6]));
    let mut out = h; out[k] = [(from_prev[0] + from_next[0]) / 2.0, (from_prev[1] + from_next[1]) / 2.0];
    out
}
/// `core`: the GrabCut seed (label 1 = surely cube) and its side, to put back a corner the mask let run away
pub fn fit_from_hull(gh: &[P2], img: &Img, r: &Rect, core: Option<(&[u8], usize)>) -> Option<[f64; 12]> {
    let mut hull = hex_from_hull(gh)?;
    if hull.len() != 6 { return None; }
    let prior: Vec<P2> = [[-1.5, 1.5, 1.5], [-1.5, -1.5, 1.5], [1.5, -1.5, 1.5], [1.5, -1.5, -1.5], [1.5, 1.5, -1.5], [-1.5, 1.5, -1.5]].iter()
        .map(|v: &[f64; 3]| { let q = cam_proj(&PCAM0, v[0], v[1], v[2]); [r.ox + q[0] * r.w, r.oy + q[1] * r.h] }).collect();
    let area = |p: &[P2]| (0..p.len()).map(|i| p[i][0] * p[(i + 1) % p.len()][1] - p[(i + 1) % p.len()][0] * p[i][1]).sum::<f64>();
    if area(&hull) * area(&prior) < 0.0 { hull.reverse(); }
    let cen = |p: &[P2]| [p.iter().map(|q| q[0]).sum::<f64>() / p.len() as f64, p.iter().map(|q| q[1]).sum::<f64>() / p.len() as f64];
    let (cp, ch) = (cen(&prior), cen(&hull));
    let (mut best_sh, mut best_res) = (0, 1e9);
    for sh in 0..6 {
        let (mut sa, mut sb, mut na) = (0.0, 0.0, 0.0);
        for (i, w) in prior.iter().enumerate() { let z = hull[(i + sh) % 6]; let (wx, wy, zx, zy) = (w[0] - cp[0], w[1] - cp[1], z[0] - ch[0], z[1] - ch[1]); sa += wx * zx + wy * zy; sb += wx * zy - wy * zx; na += wx * wx + wy * wy; }
        let (ka, kb) = (sa / na, sb / na);
        let res: f64 = prior.iter().enumerate().map(|(i, w)| { let z = hull[(i + sh) % 6]; let (wx, wy) = (w[0] - cp[0], w[1] - cp[1]); (ka * wx - kb * wy - (z[0] - ch[0])).hypot(kb * wx + ka * wy - (z[1] - ch[1])) }).sum();
        if kb.atan2(ka).abs() < 1.3 && res < best_res { best_res = res; best_sh = sh; }
    }
    if best_res > 1e8 { return None; }
    let hv: Vec<P2> = regular_hex((0..6).map(|i| hull[(i + best_sh) % 6]).collect(), core);
    let v = inner_vertex(&hv);
    let to_rel = |p: P2| [(p[0] - r.ox) / r.w, (p[1] - r.oy) / r.h];
    let mut h7: Vec<P2> = hv.iter().map(|p| to_rel(*p)).collect(); h7.push(to_rel(v));
    let p = fit_camera(&refine7(&h7, img, r))?;
    let ok = vis().iter().all(|(pp, n)| { let c = sticker_corners(&p, *pp, *n).0; c[0] > -0.05 && c[0] < 1.05 && c[1] > -0.05 && c[1] < 1.05 });
    if ok { Some(p) } else { None }
}

pub struct Samples { pub rgbs: HashMap<String, [f64; 3]>, pub samp: HashMap<String, Vec<[f64; 3]>> }

/// colours of the 27 visible stickers: a median patch at each centre and nine probes over its inner area
pub fn sample(img: &Img, cam: &[f64; 12], r: &Rect) -> Samples {
    let s = img.w as f64;
    let rr = 3i64.max((s * 0.012).round() as i64);
    let med = |v: &mut Vec<u8>| { v.sort(); v[v.len() >> 1] as f64 };
    let patch = |cx: i64, cy: i64, rad: i64| {
        let (mut a, mut b, mut c) = (vec![], vec![], vec![]);
        let x0 = (cx - rad).max(0); let y0 = (cy - rad).max(0);
        for y in y0..y0 + 2 * rad + 1 { for x in x0..x0 + 2 * rad + 1 { let p = img.at(x, y); a.push(p[0]); b.push(p[1]); c.push(p[2]); } }
        [med(&mut a), med(&mut b), med(&mut c)]
    };
    let (mut rgbs, mut samp) = (HashMap::new(), HashMap::new());
    for (p, n) in vis() {
        let (c0, quad) = sticker_corners(cam, p, n);
        let c = r.map(c0);
        rgbs.insert(skey(p, n), patch((c[0] * s).round() as i64, (c[1] * s).round() as i64, rr));
        let q: Vec<P2> = quad.iter().map(|v| r.map(*v)).collect();
        let mut probes = vec![c];
        for i in 0..4 {
            let v = q[i]; probes.push([c[0] + 0.3 * (v[0] - c[0]), c[1] + 0.3 * (v[1] - c[1])]);
            let w = q[(i + 1) % 4]; probes.push([c[0] + 0.3 * ((v[0] + w[0]) / 2.0 - c[0]), c[1] + 0.3 * ((v[1] + w[1]) / 2.0 - c[1])]);
        }
        samp.insert(skey(p, n), probes.iter().map(|pr| patch((pr[0] * s).round() as i64 - 0, (pr[1] * s).round() as i64, 1)).collect());
    }
    Samples { rgbs, samp }
}

/// where a stage's photo checks look: the sticker centres and outlines on the shown picture
pub fn markers(cam: &[f64; 12], map: &dyn Fn(P2) -> P2) -> (Vec<(String, P2)>, Vec<Vec<P2>>) {
    let mut pos = vec![]; let mut quads = vec![];
    for (p, n) in vis() { let (c, q) = sticker_corners(cam, p, n); pos.push((skey(p, n), map(c))); quads.push(q.iter().map(|v| map(*v)).collect()); }
    (pos, quads)
}

/// crop of a non-square photo to a square around the cube ('foto-recorte-amplo'): (x, y, side) in canvas fractions
pub fn crop_around(cam: &[f64; 12], r: &Rect) -> Option<(f64, f64, f64)> {
    let (mut x0, mut y0, mut x1, mut y1) = (1.0f64, 1.0f64, 0.0f64, 0.0f64);
    for (p, n) in vis() { for v in sticker_corners(cam, p, n).1 { let m = r.map(v); x0 = x0.min(m[0]); y0 = y0.min(m[1]); x1 = x1.max(m[0]); y1 = y1.max(m[1]); } }
    let s = r.w.min(r.h);
    if s >= r.w.max(r.h) - 1e-6 { return None; }
    let mg = 0.04 * s;
    let (mut cx, mut cy) = (r.ox, r.oy);
    if r.w > r.h { cx = r.ox.max((r.ox + r.w - s).min((x0 + x1) / 2.0 - s / 2.0)); } else { cy = r.oy.max((r.oy + r.h - s).min((y0 + y1) / 2.0 - s / 2.0)); }
    if x0 - mg < cx || x1 + mg > cx + s || y0 - mg < cy || y1 + mg > cy + s { return None; }
    Some((cx, cy, s))
}
pub fn _unused(_: &dyn Fn(char, &[char; 6]) -> char) {}
pub fn _d(a: V3, b: V3) -> i32 { dot(a, b) }

