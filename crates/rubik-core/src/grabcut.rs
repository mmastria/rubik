//! GrabCut (Rother, Kolmogorov, Blake 2004) as OpenCV 4 does it, so the photo needs no OpenCV:
//! two Gaussian mixtures (cube / background, 5 components each), a graph with the colour cost of each pixel
//! and the contrast between neighbours (8-neighbourhood), and a minimum cut; repeated a few times.
//! Then the mask is cleaned (open + close with a 5x5 ellipse), the largest piece is kept and its convex hull
//! is returned. Labels: 0 background, 1 cube, 2 probable background, 3 probable cube.

const K: usize = 5;                     // components per mixture
const GAMMA: f64 = 50.0;


type C3 = [f64; 3];

#[derive(Clone)]
struct Gmm { coef: [f64; K], mean: [C3; K], inv: [[f64; 9]; K], det: [f64; K] }

struct Learn { sums: [C3; K], prods: [[f64; 9]; K], n: [usize; K] }

impl Learn {
    fn new() -> Self { Learn { sums: [[0.0; 3]; K], prods: [[0.0; 9]; K], n: [0; K] } }
    fn add(&mut self, ci: usize, c: &C3) {
        for i in 0..3 { self.sums[ci][i] += c[i]; for j in 0..3 { self.prods[ci][i * 3 + j] += c[i] * c[j]; } }
        self.n[ci] += 1;
    }
    fn end(&self) -> Gmm {
        let total: usize = self.n.iter().sum();
        let mut g = Gmm { coef: [0.0; K], mean: [[0.0; 3]; K], inv: [[0.0; 9]; K], det: [0.0; K] };
        for ci in 0..K {
            let n = self.n[ci];
            if n == 0 { continue; }
            let nf = n as f64;
            g.coef[ci] = nf / total as f64;
            let m = self.sums[ci].map(|v| v / nf);
            let mut c = [0.0; 9];
            for i in 0..3 { for j in 0..3 { c[i * 3 + j] = self.prods[ci][i * 3 + j] / nf - m[i] * m[j]; } }
            let mut d = det3(&c);
            if d <= f64::EPSILON { c[0] += 0.01; c[4] += 0.01; c[8] += 0.01; d = det3(&c); }   // a flat colour: a little variance
            g.mean[ci] = m; g.det[ci] = d; g.inv[ci] = inv3(&c, d);
        }
        g
    }
}

fn det3(c: &[f64; 9]) -> f64 {
    c[0] * (c[4] * c[8] - c[5] * c[7]) - c[1] * (c[3] * c[8] - c[5] * c[6]) + c[2] * (c[3] * c[7] - c[4] * c[6])
}
fn inv3(c: &[f64; 9], d: f64) -> [f64; 9] {
    [ (c[4] * c[8] - c[5] * c[7]) / d, -(c[1] * c[8] - c[2] * c[7]) / d, (c[1] * c[5] - c[2] * c[4]) / d,
     -(c[3] * c[8] - c[5] * c[6]) / d, (c[0] * c[8] - c[2] * c[6]) / d, -(c[0] * c[5] - c[2] * c[3]) / d,
      (c[3] * c[7] - c[4] * c[6]) / d, -(c[0] * c[7] - c[1] * c[6]) / d, (c[0] * c[4] - c[1] * c[3]) / d]
}

impl Gmm {
    /// density of one component (without its weight)
    fn comp(&self, ci: usize, c: &C3) -> f64 {
        if self.coef[ci] <= 0.0 { return 0.0; }
        let d = [c[0] - self.mean[ci][0], c[1] - self.mean[ci][1], c[2] - self.mean[ci][2]];
        let v = &self.inv[ci];
        let mult = d[0] * (d[0] * v[0] + d[1] * v[3] + d[2] * v[6]) + d[1] * (d[0] * v[1] + d[1] * v[4] + d[2] * v[7]) + d[2] * (d[0] * v[2] + d[1] * v[5] + d[2] * v[8]);
        1.0 / self.det[ci].sqrt() * (-0.5 * mult).exp()
    }
    fn prob(&self, c: &C3) -> f64 { (0..K).map(|ci| self.coef[ci] * self.comp(ci, c)).sum() }
    fn which(&self, c: &C3) -> usize {
        let mut best = (0, 0.0);
        for ci in 0..K { let p = self.comp(ci, c); if p > best.1 { best = (ci, p); } }
        best.0
    }
}

/// a small deterministic generator (k-means++ seeding)
struct Rng(u64);
impl Rng { fn next(&mut self) -> f64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.0 >> 11) as f64 / (1u64 << 53) as f64 } }

fn d2(a: &C3, b: &C3) -> f64 { (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2) }

/// k-means (k-means++ seeds, 10 rounds) -> label of each sample
fn kmeans(s: &[C3], rng: &mut Rng) -> Vec<usize> {
    let n = s.len();
    let mut lab = vec![0usize; n];
    if n == 0 { return lab; }
    let k = K.min(n);
    let mut cen: Vec<C3> = vec![s[(rng.next() * n as f64) as usize % n]];
    let mut dist: Vec<f64> = s.iter().map(|p| d2(p, &cen[0])).collect();
    while cen.len() < k {
        let tot: f64 = dist.iter().sum();
        let mut r = rng.next() * tot; let mut pick = n - 1;
        for (i, d) in dist.iter().enumerate() { r -= d; if r <= 0.0 { pick = i; break; } }
        cen.push(s[pick]);
        for i in 0..n { dist[i] = dist[i].min(d2(&s[i], &s[pick])); }
    }
    for _ in 0..10 {
        for i in 0..n { lab[i] = (0..k).min_by(|&a, &b| d2(&s[i], &cen[a]).partial_cmp(&d2(&s[i], &cen[b])).unwrap()).unwrap(); }
        let mut sum = vec![[0.0; 3]; k]; let mut cnt = vec![0usize; k];
        for i in 0..n { for j in 0..3 { sum[lab[i]][j] += s[i][j]; } cnt[lab[i]] += 1; }
        for c in 0..k {
            if cnt[c] > 0 { cen[c] = sum[c].map(|v| v / cnt[c] as f64); }
            else {                                                   // an empty cluster takes the sample farthest from its centre
                let far = (0..n).max_by(|&a, &b| d2(&s[a], &cen[lab[a]]).partial_cmp(&d2(&s[b], &cen[lab[b]])).unwrap()).unwrap();
                cen[c] = s[far]; lab[far] = c;
            }
        }
    }
    lab
}

/// minimum s-t cut (Dinic) on a graph with net terminal capacities; returns the nodes on the source side
struct Graph { head: Vec<usize>, to: Vec<usize>, cap: Vec<f64>, next: Vec<usize> }
const NONE: usize = usize::MAX;
impl Graph {
    fn new(n: usize, m: usize) -> Self { Graph { head: vec![NONE; n], to: Vec::with_capacity(m), cap: Vec::with_capacity(m), next: Vec::with_capacity(m) } }
    fn edge(&mut self, a: usize, b: usize, c_ab: f64, c_ba: f64) {
        self.to.push(b); self.cap.push(c_ab); self.next.push(self.head[a]); self.head[a] = self.to.len() - 1;
        self.to.push(a); self.cap.push(c_ba); self.next.push(self.head[b]); self.head[b] = self.to.len() - 1;
    }
    fn source_side(&mut self, s: usize, t: usize) -> Vec<bool> {
        let n = self.head.len();
        let mut level = vec![-1i32; n]; let mut it = vec![0usize; n]; let mut q = Vec::with_capacity(n);
        loop {
            level.iter_mut().for_each(|l| *l = -1);
            level[s] = 0; q.clear(); q.push(s); let mut qi = 0;
            while qi < q.len() {
                let v = q[qi]; qi += 1;
                let mut e = self.head[v];
                while e != NONE { let u = self.to[e]; if self.cap[e] > 1e-9 && level[u] < 0 { level[u] = level[v] + 1; q.push(u); } e = self.next[e]; }
            }
            if level[t] < 0 { break; }
            it.copy_from_slice(&self.head);
            loop { let f = self.push(s, t, f64::INFINITY, &level, &mut it); if f <= 1e-9 { break; } }
        }
        level.iter().map(|l| *l >= 0).collect()                 // reachable from the source in the residual graph
    }
    fn push(&mut self, s: usize, t: usize, lim: f64, level: &[i32], it: &mut [usize]) -> f64 {
        // iterative DFS along the level graph
        let mut path: Vec<usize> = vec![];                     // edges taken
        let mut v = s;
        loop {
            if v == t {
                let f = path.iter().fold(lim, |m, &e| m.min(self.cap[e]));
                for &e in &path { self.cap[e] -= f; self.cap[e ^ 1] += f; }
                return f;
            }
            let mut advanced = false;
            while it[v] != NONE {
                let e = it[v]; let u = self.to[e];
                if self.cap[e] > 1e-9 && level[u] == level[v] + 1 { path.push(e); v = u; advanced = true; break; }
                it[v] = self.next[e];
            }
            if !advanced {
                if v == s { return 0.0; }
                let e = path.pop().unwrap();
                let back = self.to[e ^ 1];
                it[back] = self.next[e];                       // dead end: never try that edge again in this phase
                v = back;
            }
        }
    }
}

/// GrabCut on an RGB image (w x h, 3 bytes per pixel) seeded with `mask` (labels 0-3); returns the final labels
pub fn grabcut(rgb: &[u8], w: usize, h: usize, mask: &mut [u8], iters: usize) {
    let n = w * h;
    let px: Vec<C3> = (0..n).map(|i| [rgb[i * 3] as f64, rgb[i * 3 + 1] as f64, rgb[i * 3 + 2] as f64]).collect();
    let is_fg = |m: u8| m == 1 || m == 3;
    // the mixtures start from k-means of each side
    let mut rng = Rng(0x5eed_cafe);
    let (mut bg, mut fg) = (Learn::new(), Learn::new());
    let bs: Vec<C3> = (0..n).filter(|&i| !is_fg(mask[i])).map(|i| px[i]).collect();
    let fs: Vec<C3> = (0..n).filter(|&i| is_fg(mask[i])).map(|i| px[i]).collect();
    if bs.is_empty() || fs.is_empty() { return; }
    for (s, l) in bs.iter().zip(kmeans(&bs, &mut rng)) { bg.add(l, s); }
    for (s, l) in fs.iter().zip(kmeans(&fs, &mut rng)) { fg.add(l, s); }
    let (mut bgm, mut fgm) = (bg.end(), fg.end());
    // contrast between neighbours
    let nb: [(i64, i64, f64); 4] = [(-1, 0, 1.0), (-1, -1, std::f64::consts::FRAC_1_SQRT_2), (0, -1, 1.0), (1, -1, std::f64::consts::FRAC_1_SQRT_2)];
    let mut sum = 0.0;
    for y in 0..h as i64 { for x in 0..w as i64 { for &(dx, dy, _) in &nb {
        let (xx, yy) = (x + dx, y + dy);
        if xx >= 0 && yy >= 0 && xx < w as i64 { sum += d2(&px[(y * w as i64 + x) as usize], &px[(yy * w as i64 + xx) as usize]); }
    }}}
    let (wf, hf) = (w as f64, h as f64);
    let beta = if sum <= f64::EPSILON { 0.0 } else { 1.0 / (2.0 * sum / (4.0 * wf * hf - 3.0 * wf - 3.0 * hf + 2.0)) };
    for _ in 0..iters {
        // each pixel to its most likely component, then the mixtures learn again
        let (mut bl, mut fl) = (Learn::new(), Learn::new());
        for i in 0..n { if is_fg(mask[i]) { fl.add(fgm.which(&px[i]), &px[i]); } else { bl.add(bgm.which(&px[i]), &px[i]); } }
        bgm = bl.end(); fgm = fl.end();
        // graph: source = cube, sink = background. A fixed pixel (label 0 or 1) is tied to its terminal by LAMBDA = 450,
        // more than its 8 links can carry (8 x 50), so it always stays with that terminal: it is merged into it and
        // only the undecided pixels become nodes (same cut, a much smaller graph)
        let idx: Vec<usize> = { let mut k = 0; mask.iter().map(|&m| if m >= 2 { k += 1; k - 1 } else { NONE }).collect() };
        let m = idx.iter().filter(|&&v| v != NONE).count();
        let (s, t) = (m, m + 1);
        let mut term = vec![0.0f64; m];                    // net capacity: > 0 from the source, < 0 to the sink
        for i in 0..n { if idx[i] != NONE { term[idx[i]] = -bgm.prob(&px[i]).ln() + fgm.prob(&px[i]).ln(); } }
        let mut g = Graph::new(m + 2, m * 10);
        for y in 0..h as i64 { for x in 0..w as i64 { for &(dx, dy, k) in &nb {
            let (xx, yy) = (x + dx, y + dy);
            if xx >= 0 && yy >= 0 && xx < w as i64 {
                let (a, b) = ((y * w as i64 + x) as usize, (yy * w as i64 + xx) as usize);
                let (ia, ib) = (idx[a], idx[b]);
                if ia == NONE && ib == NONE { continue; }
                let wt = GAMMA * k * (-beta * d2(&px[a], &px[b])).exp();
                match (ia, ib) {
                    (NONE, j) => term[j] += if mask[a] == 1 { wt } else { -wt },
                    (j, NONE) => term[j] += if mask[b] == 1 { wt } else { -wt },
                    _ => g.edge(ia, ib, wt, wt),
                }
            }
        }}}
        for j in 0..m { if term[j] > 0.0 { g.edge(s, j, term[j], 0.0); } else if term[j] < 0.0 { g.edge(j, t, -term[j], 0.0); } }
        let side = g.source_side(s, t);
        let src: Vec<bool> = (0..n).map(|i| idx[i] != NONE && side[idx[i]]).collect();
        for i in 0..n { if mask[i] >= 2 { mask[i] = if src[i] { 3 } else { 2 }; } }
    }
}

/// 5x5 ellipse (OpenCV getStructuringElement(MORPH_ELLIPSE, 5x5))
const ELL: [(i64, i64); 21] = [(0, -2), (-2, -1), (-1, -1), (0, -1), (1, -1), (2, -1), (-2, 0), (-1, 0), (0, 0), (1, 0), (2, 0), (-2, 1), (-1, 1), (0, 1), (1, 1), (2, 1), (0, 2), (-1, -2), (1, -2), (-1, 2), (1, 2)];
fn morph(src: &[bool], w: usize, h: usize, dilate: bool) -> Vec<bool> {
    // outside the image: no effect (OpenCV's default border for erode and dilate)
    let mut out = vec![false; w * h];
    for y in 0..h as i64 { for x in 0..w as i64 {
        let mut v = !dilate;
        for &(dx, dy) in &ELL {
            let (xx, yy) = (x + dx, y + dy);
            if xx < 0 || yy < 0 || xx >= w as i64 || yy >= h as i64 { continue; }
            let p = src[(yy * w as i64 + xx) as usize];
            if dilate && p { v = true; break; }
            if !dilate && !p { v = false; break; }
        }
        out[(y * w as i64 + x) as usize] = v;
    }}
    out
}

/// convex hull (counter-clockwise in image coordinates, no collinear points)
fn hull(mut p: Vec<(i64, i64)>) -> Vec<(i64, i64)> {
    p.sort(); p.dedup();
    if p.len() < 3 { return p; }
    let cross = |o: (i64, i64), a: (i64, i64), b: (i64, i64)| (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0);
    let mut lo: Vec<(i64, i64)> = vec![];
    for &q in &p { while lo.len() >= 2 && cross(lo[lo.len() - 2], lo[lo.len() - 1], q) <= 0 { lo.pop(); } lo.push(q); }
    let mut up: Vec<(i64, i64)> = vec![];
    for &q in p.iter().rev() { while up.len() >= 2 && cross(up[up.len() - 2], up[up.len() - 1], q) <= 0 { up.pop(); } up.push(q); }
    lo.pop(); up.pop(); lo.extend(up); lo
}

/// the cube's outline: GrabCut on the s x s copy of the photo, cleaned, largest piece, convex hull (fractions of the picture)
pub fn cube_hull(rgb: &[u8], s: usize, seed: &[u8]) -> Option<Vec<[f64; 2]>> {
    let mut mask = seed.to_vec();
    grabcut(rgb, s, s, &mut mask, 4);
    let bin: Vec<bool> = mask.iter().map(|&m| m == 1 || m == 3).collect();
    let open = morph(&morph(&bin, s, s, false), s, s, true);
    let clean = morph(&morph(&open, s, s, true), s, s, false);
    // pieces (8-neighbourhood); the largest one
    let mut lab = vec![0u32; s * s]; let mut best = (0u32, 0usize); let mut nl = 0;
    let mut stack = vec![];
    for i in 0..s * s {
        if !clean[i] || lab[i] != 0 { continue; }
        nl += 1; lab[i] = nl; stack.push(i); let mut cnt = 0;
        while let Some(q) = stack.pop() {
            cnt += 1; let (x, y) = ((q % s) as i64, (q / s) as i64);
            for dy in -1..=1 { for dx in -1..=1 {
                let (xx, yy) = (x + dx, y + dy);
                if xx < 0 || yy < 0 || xx >= s as i64 || yy >= s as i64 { continue; }
                let j = (yy * s as i64 + xx) as usize;
                if clean[j] && lab[j] == 0 { lab[j] = nl; stack.push(j); }
            }}
        }
        if cnt > best.1 { best = (nl, cnt); }
    }
    if best.1 * 100 <= s * s { return None; }
    let pts: Vec<(i64, i64)> = (0..s * s).filter(|&i| lab[i] == best.0).map(|i| ((i % s) as i64, (i / s) as i64)).collect();
    Some(hull(pts).iter().map(|&(x, y)| [(x as f64 + 0.5) / s as f64, (y as f64 + 0.5) / s as f64]).collect())
}

/// the photo (RGBA) resampled to s x s RGB with bilinear filtering (what a canvas drawImage does)
pub fn shrink(px: &[u8], w: usize, h: usize, s: usize) -> Vec<u8> {
    let mut out = vec![0u8; s * s * 3];
    let at = |x: i64, y: i64, c: usize| px[((y.clamp(0, h as i64 - 1) as usize) * w + x.clamp(0, w as i64 - 1) as usize) * 4 + c] as f64;
    for y in 0..s { for x in 0..s {
        let sx = (x as f64 + 0.5) * w as f64 / s as f64 - 0.5; let sy = (y as f64 + 0.5) * h as f64 / s as f64 - 0.5;
        let (x0, y0) = (sx.floor() as i64, sy.floor() as i64); let (fx, fy) = (sx - x0 as f64, sy - y0 as f64);
        for c in 0..3 {
            let v = at(x0, y0, c) * (1.0 - fx) * (1.0 - fy) + at(x0 + 1, y0, c) * fx * (1.0 - fy) + at(x0, y0 + 1, c) * (1.0 - fx) * fy + at(x0 + 1, y0 + 1, c) * fx * fy;
            out[(y * s + x) * 3 + c] = v.round() as u8;
        }
    }}
    out
}
