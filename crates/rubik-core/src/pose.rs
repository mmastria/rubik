//! The cube's camera from the photo, driven by the 3D model of the cube. A 3x3x3 cube seen through a pinhole camera has
//! seven unknowns (azimuth, elevation, roll, focal length, size, position of its centre); every proportion of the cube
//! (27 square stickers, the grid of dark gaps between them, the outline) follows from them whatever the angle. The pose
//! is searched where the model's 27 visible stickers each cover one flat cube colour and the model's gap lines fall on
//! dark pixels. No outline segmentation is needed, so a background of a face's colour cannot bend the shape.
use crate::cube::vis; use crate::photo::{Img, Rect, P2};

/// below this the model does not sit on a cube in the photo
pub const MIN_SCORE: f64 = 9.0;
const PI: f64 = std::f64::consts::PI;

#[derive(Clone, Copy, Debug)]
pub struct Pose { pub az: f64, pub el: f64, pub roll: f64, pub f: f64, pub m: f64, pub cx: f64, pub cy: f64 }

struct Pre { solid: Vec<u8>, rad: usize, s: usize, rgb: Vec<[f32; 3]>, lum: Vec<f32>, lmin: Vec<f32>, col: Vec<f32> }
fn blur(src: &[[f32; 3]], s: usize, rad: usize) -> Vec<[f32; 3]> {
    if rad == 0 { return src.to_vec(); }
    let mut tmp = vec![[0f32; 3]; s * s]; let mut out = vec![[0f32; 3]; s * s];
    let w = (2 * rad + 1) as f32;
    for y in 0..s { for x in 0..s { let mut a = [0f32; 3]; for d in 0..=2 * rad { let xx = (x + d).saturating_sub(rad).min(s - 1); for c in 0..3 { a[c] += src[y * s + xx][c]; } } tmp[y * s + x] = a.map(|v| v / w); } }
    for y in 0..s { for x in 0..s { let mut a = [0f32; 3]; for d in 0..=2 * rad { let yy = (y + d).saturating_sub(rad).min(s - 1); for c in 0..3 { a[c] += tmp[yy * s + x][c]; } } out[y * s + x] = a.map(|v| v / w); } }
    out
}
fn pre(img: &Img, rad: usize) -> Pre {
    let s = img.w; let n = s * s;
    let raw: Vec<[f32; 3]> = (0..n).map(|i| [img.px[i * 4] as f32 / 255.0, img.px[i * 4 + 1] as f32 / 255.0, img.px[i * 4 + 2] as f32 / 255.0]).collect();
    let rgb = blur(&raw, s, rad); let mut lum = vec![0f32; n]; let mut col = vec![0f32; n];
    for i in 0..n {
        let [r, g, b] = rgb[i];
        let mx = r.max(g).max(b); let mn = r.min(g).min(b);
        lum[i] = 0.3 * r + 0.59 * g + 0.11 * b;
        let sat = if mx > 0.0 { (mx - mn) / mx } else { 0.0 };
        col[i] = if sat >= 0.45 && mx >= 0.25 { 1.0 } else if sat < 0.28 && mx >= 0.55 { 0.8 } else { 0.0 };
    }
    let mut lmin = lum.clone();
    for y in 1..s - 1 { for x in 1..s - 1 {
        let mut m = 9.0f32; for dy in 0..3 { for dx in 0..3 { m = m.min(lum[(y + dy - 1) * s + x + dx - 1]); } }
        lmin[y * s + x] = m;
    }}
    // 2 = vivid (a sticker colour), 1 = white-ish, 0 = anything else (background, skin, fabric, shadow)
    let solid: Vec<u8> = (0..n).map(|i| { let [r, g, b] = rgb[i]; let mx = r.max(g).max(b); let mn = r.min(g).min(b); let sat = if mx > 0.0 { (mx - mn) / mx } else { 0.0 }; if sat >= 0.6 && mx >= 0.35 { 2 } else if sat < 0.22 && mx >= 0.65 { 1 } else { 0 } }).collect();
    Pre { solid, rad, s, rgb, lum, lmin, col }
}

/// the 12 numbers of `photo::cam_proj` (photo-relative coordinates) for a pose; `asp` = photo height / width
pub fn pose_cam(p: &Pose, asp: f64) -> [f64; 12] {
    let (sa, ca, se, ce) = (p.az.sin(), p.az.cos(), p.el.sin(), p.el.cos());
    let eye = [ce * sa, se, ce * ca];
    let k = [-eye[0], -eye[1], -eye[2]];
    let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let norm = |a: [f64; 3]| { let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt(); [a[0] / l, a[1] / l, a[2] / l] };
    let r0 = norm(cross(k, [0.0, 1.0, 0.0])); let u0 = cross(r0, k);
    let (sr, cr) = (p.roll.sin(), p.roll.cos());
    let right = [0, 1, 2].map(|i| cr * r0[i] + sr * u0[i]);
    let up = [0, 1, 2].map(|i| -sr * r0[i] + cr * u0[i]);
    // a pinhole camera looking at the cube's centre, which lands on (cx, cy) (a shifted lens: the photo may be a crop)
    let d = p.f / p.m;
    let mut c = [0.0; 12];
    for i in 0..3 {
        c[i] = (p.cx * k[i] + p.f * right[i]) / d;
        c[4 + i] = (p.cy * k[i] - p.f / asp * up[i]) / d;
        c[8 + i] = k[i] / d;
    }
    c[3] = p.cx; c[7] = p.cy; c[11] = 1.0;
    c
}

fn proj(c: &[f64; 12], v: [f64; 3]) -> Option<P2> {
    let w = c[8] * v[0] + c[9] * v[1] + c[10] * v[2] + c[11];
    if w <= 1e-6 { return None; }
    Some([(c[0] * v[0] + c[1] * v[1] + c[2] * v[2] + c[3]) / w, (c[4] * v[0] + c[5] * v[1] + c[6] * v[2] + c[7]) / w])
}

struct Model { st: Vec<([f64; 3], [f64; 3], [f64; 3])>, gaps: Vec<([f64; 3], [f64; 3], [f64; 3], [f64; 3])> }
fn model() -> Model {
    let mut st = vec![];
    for (p, n) in vis() {
        let ax: Vec<[f64; 3]> = (0..3).filter(|i| n[*i] == 0).map(|i| { let mut a = [0.0; 3]; a[i] = 1.0; a }).collect();
        let ctr = [0, 1, 2].map(|i| p[i] as f64 + 0.5 * n[i] as f64);
        st.push((ctr, ax[0], ax[1]));
    }
    // gap samples: (point on the face plane, in-plane unit step across the line, outwards flag in the step's sign: 0 = both sides)
    let mut gaps = vec![];
    for n in [[0, 1, 0], [0, 0, 1], [1, 0, 0]] {
        let ax: Vec<[f64; 3]> = (0..3).filter(|i| n[*i] == 0).map(|i| { let mut a = [0.0; 3]; a[i] = 1.0; a }).collect();
        for (ea, eb) in [(ax[0], ax[1]), (ax[1], ax[0])] {
            for t in [-1.5, -0.5, 0.5, 1.5] {
                for si in 0..8 {
                    let s = -1.3 + si as f64 * 2.6 / 7.0;
                    let pt = [0, 1, 2].map(|i| 1.5 * n[i] as f64 + t * eb[i] + s * ea[i]);
                    // the step towards the neighbouring sticker(s): sign of the inward side (0 for inner lines = both)
                    let sg = if t > 1.0 { -1.0 } else if t < -1.0 { 1.0 } else { 0.0 };
                    gaps.push((pt, eb, [sg, 0.0, 0.0], ea));
                }
            }
        }
    }
    Model { st, gaps }
}

fn score(pr: &Pre, md: &Model, r: &Rect, asp: f64, p: &Pose) -> f64 {
    let c = pose_cam(p, asp);
    let s = pr.s as f64;
    let at = |q: P2| -> Option<usize> { let m = r.map(q); let (x, y) = ((m[0] * s) as i64, (m[1] * s) as i64); if x < 1 || y < 1 || x >= pr.s as i64 - 1 || y >= pr.s as i64 - 1 { None } else { Some(y as usize * pr.s + x as usize) } };
    // outline size
    let mut mn = [9.0f64; 2]; let mut mx = [-9.0f64; 2];
    for x in [-1.5, 1.5] { for y in [-1.5, 1.5] { for z in [-1.5, 1.5] {
        let Some(q) = proj(&c, [x, y, z]) else { return -9.0 };
        for a in 0..2 { mn[a] = mn[a].min(q[a]); mx[a] = mx[a].max(q[a]); }
    }}}
    if mx[0] - mn[0] < 0.3 || mx[1] - mn[1] < 0.2 || mx[0] - mn[0] > 1.25 || mx[1] - mn[1] > 1.25 { return -9.0; }
    let mut a_tot = 0.0; let mut classes = [0usize; 7];
    for (ctr, e0, e1) in &md.st {
        let mut cs = 0.0; let mut cols = [[0f32; 3]; 5]; let mut ok = 0;
        for (k, (a, b)) in [(0.0, 0.0), (0.25, 0.0), (-0.25, 0.0), (0.0, 0.25), (0.0, -0.25)].iter().enumerate() {
            let v = [0, 1, 2].map(|i| ctr[i] + a * e0[i] + b * e1[i]);
            let idx = proj(&c, v).and_then(&at);
            if let Some(ix) = idx { cs += pr.col[ix] as f64; cols[k] = pr.rgb[ix]; ok += 1; } else { cols[k] = [0.5; 3]; }
        }
        let _ = ok;
        let mut dev = 0.0;
        for ch in 0..3 { let m: f32 = cols.iter().map(|c| c[ch]).sum::<f32>() / 5.0; dev += cols.iter().map(|c| (c[ch] - m).abs()).sum::<f32>() as f64 / 5.0; }
        a_tot += cs / 5.0 - 2.5 * dev;
        let m: [f32; 3] = [0, 1, 2].map(|ch| cols.iter().map(|c| c[ch]).sum::<f32>() / 5.0);
        classes[hue_class(m)] += 1;
    }
    a_tot /= 27.0;
    let distinct = classes[..6].iter().filter(|n| **n >= 2).count() as f64;
    a_tot += 0.5 * distinct.min(3.0) + 0.05 * distinct;
    let mut g_tot = 0.0; let mut gn = 0.0;
    let mut e_tot = 0.0;
    let gscale = (2 * pr.rad + 1) as f32;
    for (pt, eb, sg, ea) in &md.gaps {
        let Some(ix) = proj(&c, *pt).and_then(&at) else { gn += 1.0; continue };
        // an edge of the model's lattice: the picture changes across the line (gradient along the line's normal)
        if let (Some(q0), Some(q1)) = (proj(&c, [0, 1, 2].map(|i| pt[i] - 0.15 * ea[i])), proj(&c, [0, 1, 2].map(|i| pt[i] + 0.15 * ea[i]))) {
            let (dx, dy) = (q1[0] - q0[0], (q1[1] - q0[1]) * asp);
            let l = dx.hypot(dy).max(1e-9);
            let (nx, ny) = ((-dy / l) as f32, (dx / l) as f32);
            let (a, b, cc, d) = (pr.rgb[ix + 1], pr.rgb[ix - 1], pr.rgb[ix + pr.s], pr.rgb[ix - pr.s]);
            let mut gmax = 0.0f32;
            for ch in 0..3 { let g = ((a[ch] - b[ch]) * 0.5 * nx + (cc[ch] - d[ch]) * 0.5 * ny).abs(); if g > gmax { gmax = g; } }
            e_tot += (gmax * gscale).min(0.5) as f64;
        }
        let lg = pr.lmin[ix] as f64;
        let side = |d: f64| -> Option<f64> { let v = [0, 1, 2].map(|i| pt[i] + d * eb[i]); proj(&c, v).and_then(&at).map(|j| pr.lum[j] as f64) };
        let ls = if sg[0] == 0.0 { match (side(0.5), side(-0.5)) { (Some(a), Some(b)) => (a + b) / 2.0, (Some(a), None) | (None, Some(a)) => a, _ => 0.5 } } else { side(0.5 * sg[0]).unwrap_or(0.5) };
        g_tot += (ls - lg).clamp(0.0, 0.5); gn += 1.0;
    }
    // the outline against the picture: the vivid pixels around the cube are inside it, and the inside is not background
    let mut corners = vec![];
    for x in [-1.5, 1.5] { for y in [-1.5, 1.5] { for z in [-1.5, 1.5] { corners.push(proj(&c, [x, y, z]).unwrap()); } } }
    let h = hull2(corners);
    let cen = [h.iter().map(|q| q[0]).sum::<f64>() / h.len() as f64, h.iter().map(|q| q[1]).sum::<f64>() / h.len() as f64];
    let inside = |q: P2, k: f64| h.iter().enumerate().all(|(i, a)| { let b = h[(i + 1) % h.len()]; let (a, b) = ([cen[0] + (a[0] - cen[0]) * k, cen[1] + (a[1] - cen[1]) * k], [cen[0] + (b[0] - cen[0]) * k, cen[1] + (b[1] - cen[1]) * k]); (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]) >= 0.0 });
    // the silhouette: the picture changes colour across the outline of the cube
    let (mut mnx, mut mxx, mut mny, mut mxy) = (9.0f64, -9.0f64, 9.0f64, -9.0f64);
    for q in &h { mnx = mnx.min(q[0]); mxx = mxx.max(q[0]); mny = mny.min(q[1]); mxy = mxy.max(q[1]); }
    let mut sil = 0.0f64; let mut sn = 0.0f64;
    let diag = (mxx - mnx).hypot(mxy - mny).max(1e-6);
    let d = 0.035 * diag;
    for (i, a) in h.iter().enumerate() {
        let b = h[(i + 1) % h.len()];
        let (ex, ey) = ((b[0] - a[0]) * asp, b[1] - a[1]);
        let l = ex.hypot(ey).max(1e-9);
        let (mut nx, mut ny) = (ey / l, -ex / l);
        if (cen[0] - a[0]) * asp * nx + (cen[1] - a[1]) * ny > 0.0 { nx = -nx; ny = -ny; }
        for k in 0..10 {
            let t = (k as f64 + 0.5) / 10.0;
            let q = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            let qi = [q[0] - nx * d / asp, q[1] - ny * d];
            let qo = [q[0] + nx * d / asp, q[1] + ny * d];
            sn += 1.0;
            if let (Some(i0), Some(i1)) = (at(qi), at(qo)) {
                let (c0, c1) = (pr.rgb[i0], pr.rgb[i1]);
                let dd: f32 = (0..3).map(|ch| (c0[ch] - c1[ch]).abs()).sum();
                sil += (dd as f64 / 0.5).min(1.0);
            }
        }
    }
    let sil = if sn > 0.0 { sil / sn } else { 0.0 };
    let mut ring = 0.0f64;
    if pr.rad <= 3 {
        let (mut x0, mut x1, mut y0, mut y1) = (9.0f64, -9.0f64, 9.0f64, -9.0f64);
        for q in &h { x0 = x0.min(cen[0] + (q[0] - cen[0]) * 1.3); x1 = x1.max(cen[0] + (q[0] - cen[0]) * 1.3); y0 = y0.min(cen[1] + (q[1] - cen[1]) * 1.3); y1 = y1.max(cen[1] + (q[1] - cen[1]) * 1.3); }
        let inside = |q: P2, k: f64| h.iter().enumerate().all(|(i, a)| { let b = h[(i + 1) % h.len()]; let (a, b) = ([cen[0] + (a[0] - cen[0]) * k, cen[1] + (a[1] - cen[1]) * k], [cen[0] + (b[0] - cen[0]) * k, cen[1] + (b[1] - cen[1]) * k]); (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]) >= 0.0 });
        let (mut n1, mut v1, mut pn, mut ps) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        const G: usize = 22;
        for j in 0..G { for i in 0..G {
            let q = [x0 + (x1 - x0) * (i as f64 + 0.5) / G as f64, y0 + (y1 - y0) * (j as f64 + 0.5) / G as f64];
            let Some(ix) = at(q) else { continue };
            let sd = pr.solid[ix];
            if inside(q, 1.0) { pn += 1.0; if sd > 0 { ps += 1.0; } } else { n1 += 1.0; if sd == 2 { v1 += 1.0; } }
        }}
        let r1 = if n1 > 6.0 { v1 / n1 } else { 0.0 };
        let prec = if pn > 0.0 { ps / pn } else { 0.0 };
        ring = 1.5 * (1.0 - (2.5 * r1).min(1.0)) + 1.5 * prec;
    }
    a_tot + 4.0 * g_tot / gn + 2.0 * e_tot / gn + 9.0 * sil + ring
}
fn hull2(mut p: Vec<P2>) -> Vec<P2> {
    p.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let cr = |o: P2, a: P2, b: P2| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut lo: Vec<P2> = vec![];
    for &q in &p { while lo.len() >= 2 && cr(lo[lo.len() - 2], lo[lo.len() - 1], q) <= 0.0 { lo.pop(); } lo.push(q); }
    let mut up: Vec<P2> = vec![];
    for &q in p.iter().rev() { while up.len() >= 2 && cr(up[up.len() - 2], up[up.len() - 1], q) <= 0.0 { up.pop(); } up.push(q); }
    lo.pop(); up.pop(); lo.extend(up); lo
}

fn hue_class(c: [f32; 3]) -> usize {
    let (r, g, b) = (c[0], c[1], c[2]);
    let mx = r.max(g).max(b); let mn = r.min(g).min(b); let d = mx - mn;
    if mx < 0.2 { return 6; }
    if d / mx < 0.3 { return if mx > 0.55 { 1 } else { 6 }; }
    let mut h = if mx == r { 60.0 * (((g - b) / d) % 6.0) } else if mx == g { 60.0 * ((b - r) / d + 2.0) } else { 60.0 * ((r - g) / d + 4.0) };
    if h < 0.0 { h += 360.0; }
    if h < 12.0 || h >= 335.0 { 2 } else if h < 40.0 { 3 } else if h < 75.0 { 0 } else if h < 170.0 { 4 } else { 5 }
}
struct Rng(u64);
impl Rng { fn f(&mut self) -> f64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.0 >> 11) as f64 / (1u64 << 53) as f64 } }

fn clampp(p: &mut Pose, lo: &Pose, hi: &Pose) {
    p.az = p.az.clamp(lo.az, hi.az); p.el = p.el.clamp(lo.el, hi.el); p.roll = p.roll.clamp(lo.roll, hi.roll); p.f = p.f.clamp(lo.f, hi.f);
    p.m = p.m.clamp(lo.m, hi.m); p.cx = p.cx.clamp(lo.cx, hi.cx); p.cy = p.cy.clamp(lo.cy, hi.cy);
}
fn to_v(p: &Pose) -> [f64; 7] { [p.az, p.el, p.roll, p.f, p.m, p.cx, p.cy] }
fn from_v(v: [f64; 7]) -> Pose { Pose { az: v[0], el: v[1], roll: v[2], f: v[3], m: v[4], cx: v[5], cy: v[6] } }

pub fn fit_pose(img: &Img, r: &Rect) -> Option<([f64; 12], f64)> {
    let md = model();
    let asp = r.h / r.w;
    let lo = Pose { az: 0.1, el: 0.25, roll: -0.3, f: 0.75, m: 0.08, cx: 0.2, cy: 0.2 };
    let hi = Pose { az: PI / 2.0 - 0.1, el: 1.15, roll: 0.3, f: 1.8, m: 0.3, cx: 0.8, cy: 0.8 };
    let coarse = pre(img, 6);
    let mut cands: Vec<(f64, Pose)> = vec![];
    // exhaustive coarse scan of the pose space (no random numbers): azimuth x elevation x position x size x focal length
    {
        let mut scan: Vec<(f64, Pose)> = vec![];
        let mut az = 0.12; 
        while az < PI / 2.0 - 0.05 {
            let mut el = 0.28;
            while el < 1.15 {
                for f in [0.9, 1.3, 1.7] { for m in [0.1, 0.14, 0.18, 0.23] { for cx in [0.3, 0.4, 0.5, 0.6, 0.7] { for cy in [0.3, 0.4, 0.5, 0.6, 0.7] {
                    let p = Pose { az, el, roll: 0.0, f, m, cx, cy };
                    scan.push((score(&coarse, &md, r, asp, &p), p));
                }}}}
                el += 0.12;
            }
            az += 0.12;
        }
        scan.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
        // distinct bests: skip poses near one already taken
        let mut taken: Vec<Pose> = vec![];
        for (_, p) in scan {
            if taken.iter().any(|q| (q.az - p.az).abs() < 0.2 && (q.el - p.el).abs() < 0.2 && (q.cx - p.cx).abs() < 0.15 && (q.cy - p.cy).abs() < 0.15) { continue; }
            taken.push(p); cands.push((0.0, p));
            if taken.len() >= 40 { break; }
        }
    }
    // blob-free starts: the model is also searched from a grid of positions and sizes with the colour/gap score itself
    {
        let mut starts: Vec<(f64, Pose)> = vec![];
        let mut rng = Rng(4242);
        let grid: Vec<(f64, f64)> = vec![(0.3, 0.35), (0.5, 0.35), (0.7, 0.35), (0.3, 0.55), (0.5, 0.55), (0.7, 0.55), (0.3, 0.75), (0.5, 0.75), (0.7, 0.75)];
        for (sx, sy) in grid {
            for sm in [0.11, 0.15, 0.19, 0.24] {
                let mut bl = lo; let mut bh = hi;
                bl.cx = (sx - 0.16f64).max(0.05); bh.cx = (sx + 0.16f64).min(0.95); bl.cy = (sy - 0.16f64).max(0.05); bh.cy = (sy + 0.16f64).min(0.95);
                bl.m = (sm - 0.035f64).max(0.06); bh.m = (sm + 0.035f64).min(0.3);
                let (bl, bh) = (to_v(&bl), to_v(&bh));
                let mut pop: Vec<(f64, Pose)> = (0..110).map(|_| { let mut v = [0.0; 7]; for k in 0..7 { v[k] = bl[k] + rng.f() * (bh[k] - bl[k]); } let p = from_v(v); (score(&coarse, &md, r, asp, &p), p) }).collect();
                for gn in 0..8 {
                    pop.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
                    let el: Vec<[f64; 7]> = pop.iter().take(14).map(|x| to_v(&x.1)).collect();
                    let mean: Vec<f64> = (0..7).map(|k| el.iter().map(|v| v[k]).sum::<f64>() / el.len() as f64).collect();
                    let sd: Vec<f64> = (0..7).map(|k| (el.iter().map(|v| (v[k] - mean[k]).powi(2)).sum::<f64>() / el.len() as f64).sqrt().max((bh[k] - bl[k]) * 0.01)).collect();
                    pop.truncate(14);
                    while pop.len() < 110 {
                        let mut v = [0.0; 7];
                        for k in 0..7 { let g = ((rng.f() + rng.f() + rng.f() + rng.f()) - 2.0) * 1.7; v[k] = (mean[k] + sd[k] * g * if gn < 2 { 1.4 } else { 1.0 }).clamp(bl[k], bh[k]); }
                        let p = from_v(v); pop.push((score(&coarse, &md, r, asp, &p), p));
                    }
                }
                pop.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
                starts.push(pop[0]);
            }
        }
        starts.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
        for (i, s) in starts.into_iter().take(16).enumerate() {
            cands.push(s);
            if i < 8 { for da in [-0.45, 0.0, 0.45] { for de in [-0.4, 0.0, 0.4] { for ms in [0.9, 1.1] {
                if da == 0.0 && de == 0.0 { continue; }
                let mut q = s.1; q.az = (q.az + da).clamp(0.1, PI / 2.0 - 0.1); q.el = (q.el + de).clamp(0.25, 1.15); q.m = (q.m * ms).clamp(0.06, 0.3);
                cands.push((0.0, q));
            }}}}
        }
    }
    let step0 = Pose { az: 0.08, el: 0.08, roll: 0.05, f: 0.2, m: 0.012, cx: 0.02, cy: 0.02 };
    let wide_lo = Pose { az: 0.08, el: 0.22, roll: -0.5, f: 0.7, cx: 0.05, cy: 0.05, m: 0.05 }; let wide_hi = Pose { az: PI / 2.0 - 0.08, el: 1.3, roll: 0.5, f: 1.8, cx: 0.95, cy: 0.95, m: 0.3 };
    let search = |pr: &Pre, p0: Pose, steps: usize, scale: f64| -> (f64, Pose) {
        let mut b = (score(pr, &md, r, asp, &p0), p0);
        let mut st = scale;
        for _ in 0..steps {
            for _ in 0..8 {
                let mut moved = false;
                for k in 0..7 { for sg in [-1.0, 1.0] {
                    let mut v = to_v(&b.1); v[k] += sg * st * to_v(&step0)[k];
                    let mut q = from_v(v); clampp(&mut q, &wide_lo, &wide_hi);
                    let s = score(pr, &md, r, asp, &q);
                    if s > b.0 + 1e-9 { b = (s, q); moved = true; }
                }}
                if !moved { break; }
            }
            st *= 0.5;
        }
        b
    };
    let pr6 = pre(img, 6);
    let mut stage: Vec<(f64, Pose)> = cands.iter().map(|c| search(&pr6, c.1, 4, 1.5)).collect();
    stage.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    let (pr3, pr1, pr0) = (pre(img, 3), pre(img, 1), pre(img, 0));
    let mut fin: Vec<(f64, Pose)> = vec![];
    for (_, p0) in stage.into_iter().take(40) {
        let a = search(&pr3, p0, 5, 0.8); let b = search(&pr1, a.1, 5, 0.5); let c = search(&pr0, b.1, 5, 0.3);
        fin.push(c);
    }
    if fin.is_empty() { return None; }
    fin.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    // restarts: the best few again from shifted/rescaled/rotated neighbours (escapes an outline that is slightly off)
    {
        let tops: Vec<Pose> = fin.iter().take(4).map(|x| x.1).collect();
        for t in tops {
            for (dx, dy, ms, da) in [(0.05, 0.0, 1.0, 0.0), (-0.05, 0.0, 1.0, 0.0), (0.0, 0.05, 1.0, 0.0), (0.0, -0.05, 1.0, 0.0), (0.0, 0.0, 1.2, 0.0), (0.0, 0.0, 0.83, 0.0), (0.0, 0.0, 1.0, 0.25), (0.0, 0.0, 1.0, -0.25)] {
                let mut q = t; q.cx += dx; q.cy += dy; q.m = (q.m * ms).clamp(0.06, 0.3); q.az = (q.az + da).clamp(0.1, PI / 2.0 - 0.1);
                let b = search(&pr1, q, 4, 0.8); let c = search(&pr0, b.1, 4, 0.3);
                fin.push(c);
            }
        }
        fin.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    }
    // polish the best few with a small evolutionary search (diagonal moves the coordinate search cannot make)
    let mut rng = Rng(99);
    for fi in 0..fin.len().min(4) {
        let mut b = fin[fi];
        for (pr, sc) in [(&pr1, 0.5), (&pr0, 0.3)] {
            let mut sd: Vec<f64> = to_v(&step0).iter().map(|s| s * sc).collect();
            for _ in 0..10 {
                let bv = to_v(&b.1);
                let mut best = b;
                for _ in 0..40 {
                    let mut v = bv; for k in 0..7 { let g = ((rng.f() + rng.f() + rng.f() + rng.f()) - 2.0) * 1.7; v[k] += sd[k] * g; }
                    let mut q = from_v(v); clampp(&mut q, &wide_lo, &wide_hi);
                    let s = score(pr, &md, r, asp, &q);
                    if s > best.0 { best = (s, q); }
                }
                if best.0 > b.0 { b = best; } else { for s in sd.iter_mut() { *s *= 0.7; } }
            }
        }
        let pr00 = &pr0; b.0 = score(pr00, &md, r, asp, &b.1);
        fin[fi] = b;
    }
    fin.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    let (s, p) = fin[0];
    Some((pose_cam(&p, asp), s))
}
