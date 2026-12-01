//! The reading engine: from the colours a photo measured (with their costs) to the rule-checked cube, the colour options of
//! every sticker and the stage's recognised cases. The photo module only gives pixels, camera and costs.
use crate::cube::{vis, opp_of, rot_y, face_idx, skey, solved_state, State, Sticker, V3, NORMS6};
use crate::data::{Case, Diagram, Rules};
use crate::motor::pieces::{col_of, analyse_cube, centre_scheme, deduce_colours, legal_colours, mulv, mulvt, piece_id, tables, Col, CompleterCtx, Opt, Slot, LETTERS};
use crate::photo::*;
use std::collections::{BTreeSet, HashMap, HashSet};

/// Weight of a stage rule against the photo, in the photo's own unit (cost). A colour the stage forbids on a sticker is
/// penalised by this much: the rule settles the sticker whenever the photo does not prefer the forbidden colour by more
/// than this (two close colours: the rule decides), and only a photo that does is a conflict. Same weight in `odds`.
pub const RULE_PEN: f64 = 0.5;
/// The rule-weighted evidence must lead by this much (cost units; ≈ 57% against 43%) for a sticker to be decided; closer than
/// that it stays a doubt, with both colours listed.
pub const DECIDE_GAP: f64 = 0.2;

/// what the photo and the stage's rule together say about a sticker the stage restricts to the colours `s`
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict { Rule(char), Doubt, Conflict(char) }
pub fn rule_verdict(c: &Costs, s: &BTreeSet<char>) -> Verdict {
    let pick = |inside: bool| LETTERS.iter().enumerate().filter(|(i, l)| s.contains(*l) == inside && c[*i] < 8.0).min_by(|a, b| c[a.0].partial_cmp(&c[b.0]).unwrap()).map(|(i, l)| (*l, c[i]));
    match (pick(true), pick(false)) {
        (Some((a, ca)), Some((b, cb))) => { let d = ca - cb - RULE_PEN; if d >= DECIDE_GAP { Verdict::Conflict(b) } else if d <= -DECIDE_GAP { Verdict::Rule(a) } else { Verdict::Doubt } }
        (Some((a, _)), None) => Verdict::Rule(a),
        _ => Verdict::Doubt,
    }
}

// ---------- the reading ----------
#[derive(Clone, Debug)]
pub struct Viol { pub m: Option<char>, pub opts: Vec<char>, pub photo: Option<char> }

#[derive(Clone, Debug, Default)]
pub struct Reading {
    pub grid: HashMap<String, Option<char>>,
    pub viol: HashMap<String, Viol>,
    pub opts: HashMap<String, Vec<char>>,
    pub slots: Option<Vec<Slot>>,
    pub ctx: Option<CompleterCtx>,
    pub allowed: HashMap<String, BTreeSet<char>>,
    /// how far the photographed colour of each sticker is from each colour (the numbers that rank the colours; 0 = right on it)
    pub costs: HashMap<String, Costs>,
}
impl Reading {
    pub fn get(&self, k: &str) -> Option<char> { self.grid.get(k).copied().flatten() }
}

const HIDDEN: &str = "foto-comparar-pecas-deduzidas";
/// what the rules of a stage say about the photo (None = no stage)
pub struct StageRules<'a> { pub rules: &'a Rules, pub stage: Option<&'a str> }
impl StageRules<'_> {
    pub fn has(&self, r: &str) -> bool { self.rules.has(self.stage, r) }
    /// the photo of a non-square picture is cropped around the cube
    pub fn wide_crop(&self) -> bool { self.has("foto-recorte-amplo") }
    /// the stage shows its photo in two phases (intro first)
    pub fn two_phase_intro(&self) -> bool { self.has("foto-apresentacao-em-duas-fases") }
    /// the stage recognises the pair of a slot (F2L)
    pub fn slot_pair(&self) -> bool { self.has("foto-reconhecer-par-do-slot") }
    /// the stage assumes the lower layers solved
    pub fn lower_layers(&self) -> bool { self.has("foto-camadas-de-baixo-resolvidas") }
    /// a photo is answered look by look, each algorithm under the name of its look (only the main cases in use)
    pub fn by_looks(&self) -> bool { self.has("foto-responder-por-olhares") }
    /// a photo answered look by look lists the turns between the algorithms
    pub fn looks_turns(&self) -> bool { self.has("foto-olhares-mostrar-giros") }
    /// the picture of each look has the colours of the cube when its algorithm starts
    pub fn looks_colours(&self) -> bool { self.has("foto-olhares-figura-do-cubo") }
    /// a composite card may answer a look
    pub fn looks_composites(&self) -> bool { self.has("foto-olhares-usar-compostos") }
    /// the small picture beside an algorithm of the reading hatches what does not have to be observed
    pub fn thumb_hatched(&self) -> bool { self.has("foto-miniatura-hachurar-o-que-nao-importa") }
    /// the hidden stickers the rest of the cube tells count too (some case compares them)
    pub fn compares_hidden(&self, cases: &[Case]) -> bool { self.has(HIDDEN) || cases.iter().any(|c| c.rules.iter().any(|r| r == HIDDEN)) }
    /// a list of cases (only one is right) says that the edge is what there is to check
    pub fn check_edge(&self) -> bool { self.has("foto-titulo-verificar-aresta") }
    /// without a stage the photo goes straight to the free simulator
    pub fn free_simulator(&self) -> bool { self.has("foto-sem-etapa-para-simulador") }
    /// the photo can recognise cases here: by the stage's own rules or by the rules of any of its cases (`case_rules`)
    pub fn recognises_cases(&self, case_rules: &[&[String]]) -> bool {
        ["foto-reconhecer-par-do-slot", "foto-reconhecer-permutacao", "foto-reconhecer-orientacao"].iter()
            .any(|r| self.has(r) || case_rules.iter().any(|c| c.iter().any(|x| x == r)))
    }
}

pub fn ban_for(sr: &StageRules, scheme: &[char; 6]) -> Option<char> {
    if sr.has("foto-centro-de-cima-obrigatorio") && sr.has("foto-primeira-camada-montada") { Some(opp_of(scheme[0], scheme)) } else { None }
}

/// colour scheme relations
pub struct Scheme { pub s: [char; 6] }
impl Scheme {
    pub fn colour_of(&self, n: V3) -> char { self.s[face_idx(n)] }
    pub fn normal_of(&self, c: char) -> V3 { NORMS6[self.s.iter().position(|x| *x == c).unwrap()] }
    pub fn opp(&self, c: char) -> char { opp_of(c, &self.s) }
    pub fn right_of(&self, t: char, l: char) -> char { let a = self.normal_of(t); let b = self.normal_of(l); self.colour_of([a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]) }
    /// every orientation of the cube in a photo: (top, left side = front, right side)
    pub fn orients(&self) -> Vec<(char, char, char)> {
        let mut out = vec![];
        for t in self.s {
            let mut l = *self.s.iter().find(|c| **c != t && **c != self.opp(t)).unwrap();
            for _ in 0..4 { let r = self.right_of(t, l); out.push((t, l, r)); l = r; }
        }
        out
    }
}

/// the photo read as the colours of the cube, checked against the real pieces and the stage's rules
pub fn sample_grid(img: &Img, cam: &[f64; 12], r: &Rect, sr: &StageRules, sch: &Scheme) -> Reading {
    let smp = sample(img, cam, r);
    read_samples(&smp, sr, sch)
}

pub fn read_samples(smp: &Samples, sr: &StageRules, sch: &Scheme) -> Reading {
    let top = sch.s[0];
    let ban = ban_for(sr, &sch.s);
    let ku = skey([0, 1, 0], [0, 1, 0]);
    let mut rf = None;
    if let Some(tc) = smp.rgbs.get(&ku) {
        if top == 'Y' && sr.has("foto-centro-de-cima-obrigatorio") {
            let (h, s, v) = rgb2hsv(tc[0], tc[1], tc[2]);
            if v >= 0.15 && s >= 0.18 && (40.0..130.0).contains(&h) { rf = Some(Ref { rg: tc[0] / tc[1].max(1.0), h }); }
        }
    }
    let cx = Ctx { top, ban, rf, opp: opp_of, scheme: sch.s };
    let plain: HashMap<String, Option<char>> = smp.rgbs.iter().map(|(k, rgb)| (k.clone(), if rf.is_some() && *k == ku { Some(top) } else { classify(*rgb, &cx) })).collect();
    let mut res = Reading { grid: plain.clone(), ..Default::default() };
    if sr.has("foto-pecas-legais") {
        if let Some(r2) = refine_grid(smp, &cx, &plain, sr, sch, None) { res = r2; }
        else if sr.stage.is_some() {
            // centres the stage cannot accept (white on top in F2L, side centres swapped...): read them as they are and mark what they break
            let c = |n: [i8; 3]| plain.get(&skey(n, n)).copied().flatten();
            if let (Some(t), Some(l), Some(r)) = (c([0, 1, 0]), c([0, 0, 1]), c([1, 0, 0])) {
                if let Some(r3) = refine_grid(smp, &cx, &plain, sr, sch, Some((t, l, r))) { res = r3; }
            }
        }
    }
    // possible colours for every sticker still open (shown when the user taps its '?')
    let keys: Vec<String> = res.grid.keys().cloned().collect();
    for k in keys {
        if res.grid[&k].is_some() { continue; }
        if let Some(v) = res.viol.get(&k) { let o: Vec<char> = v.opts.iter().copied().filter(|l| Some(*l) != ban).collect(); res.opts.insert(k, o); continue; }
        let c = cost_of(smp.rgbs[&k], smp.samp.get(&k), &cx);
        // the stage's rule weighs in the order (a colour it forbids counts RULE_PEN worse)
        let rule = res.allowed.get(&k).filter(|s| !s.is_empty()).cloned();
        let mut c = c; if let Some(s) = &rule { for (i, l) in LETTERS.iter().enumerate() { if !s.contains(l) { c[i] += RULE_PEN; } } }
        let o = order(&c);
        let mut list: Vec<char> = o.iter().enumerate().filter(|(i, l)| *i < 2 || c[**l] <= c[o[0]] + 1.6).map(|(_, l)| LETTERS[*l]).collect();
        // too dark to tell: every colour is possible, but still ranked by what the photo does say (cost), like the percentages
        if smp.rgbs[&k].iter().cloned().fold(0.0, f64::max) < 0.15 * 255.0 { list = o.iter().map(|l| LETTERS[*l]).collect(); }
        list.retain(|l| Some(*l) != ban);
        res.opts.insert(k, list);
    }
    for (k, rgb) in &smp.rgbs { res.costs.insert(k.clone(), cost_of(*rgb, smp.samp.get(k), &cx)); }
    res
}

/// `force`: the centres exactly as the photo shows them (top, left, right) even when the stage cannot accept them: what
/// they break is then marked like any other conflict instead of dropping the stage
fn refine_grid(smp: &Samples, cx: &Ctx, plain: &HashMap<String, Option<char>>, sr: &StageRules, sch: &Scheme, force: Option<(char, char, char)>) -> Option<Reading> {
    let tb = tables();
    let cost: HashMap<String, Costs> = smp.rgbs.iter().map(|(k, rgb)| (k.clone(), cost_of(*rgb, smp.samp.get(k), cx))).collect();
    let mut cost = cost;
    let mut certain: HashMap<String, char> = HashMap::new();
    for (k, c) in &cost { let o = order(c); if c[o[0]] <= 0.9 && c[o[1]] >= c[o[0]] + 1.2 { certain.insert(k.clone(), LETTERS[o[0]]); } }
    let cost_best = |c: &Costs| { let o = order(c); if c[o[0]] <= 1.3 && c[o[1]] >= c[o[0]] + 0.6 { Some(LETTERS[o[0]]) } else { None } };
    let photo_cert = certain.clone();
    let mut photo_seen: HashMap<String, char> = HashMap::new();
    for (k, c) in &cost { if let Some(v) = photo_cert.get(k).copied().or_else(|| cost_best(c)) { photo_seen.insert(k.clone(), v); } }
    let (ku, kf, kr) = (skey([0, 1, 0], [0, 1, 0]), skey([0, 0, 1], [0, 0, 1]), skey([1, 0, 0], [1, 0, 0]));
    let fixed_top = sr.has("foto-centro-de-cima-obrigatorio");
    let top = sch.s[0];
    let ori: Vec<(char, char, char)> = sch.orients().into_iter().filter(|(t, _, _)| (!fixed_top || *t == top) && cost[&ku][li(*t)] <= 1.5).collect();
    if ori.is_empty() && force.is_none() { return None; }
    let tc = |t: char| if fixed_top { 0.0 } else { cost[&ku][li(t)] };
    let ok = |certain: &HashMap<String, char>, k: &str, l: char| certain.get(k).map(|c| *c == l).unwrap_or(true);
    let mut best: Option<(char, char, char, f64)> = None;
    let mut voted = false;
    if let Some((t, l, r)) = force { best = Some((t, l, r, 0.0)); }
    if best.is_none() && sr.has("foto-votar-cor-das-laterais") {
        let low = |axis: usize| vis().into_iter().filter(|(p, n)| n[1] != 1 && p[1] <= 0 && n[axis] == 1).map(|(p, n)| skey(p, n)).collect::<Vec<_>>();
        let (lf, lr) = (low(2), low(0));
        let tot = |ks: &[String], l: char| ks.iter().map(|k| cost[k][li(l)].min(4.0)).sum::<f64>();
        let ori_c: Vec<_> = ori.iter().filter(|(t, cl, cr)| photo_cert.get(&kf).map(|x| x == cl).unwrap_or(true) && photo_cert.get(&kr).map(|x| x == cr).unwrap_or(true) && (fixed_top || photo_cert.get(&ku).map(|x| x == t).unwrap_or(true))).copied().collect();
        for (t, cl, cr) in if ori_c.is_empty() { ori.clone() } else { ori_c } {
            let c0 = (tot(&lf, cl) + tot(&lr, cr)) / (lf.len() + lr.len()) as f64; let c = c0 + tc(t);
            if c0 < 3.0 && best.map(|b| c < b.3).unwrap_or(true) { best = Some((t, cl, cr, c)); }
        }
        voted = best.is_some();
    }
    if best.is_none() {
        for (t, cl, cr) in &ori {
            if !ok(&certain, &kf, *cl) || !ok(&certain, &kr, *cr) || (!fixed_top && !ok(&certain, &ku, *t)) { continue; }
            let c0 = cost[&kf][li(*cl)] + cost[&kr][li(*cr)]; let c = c0 + tc(*t);
            if c0 < 2.5 && best.map(|b| c < b.3).unwrap_or(true) { best = Some((*t, *cl, *cr, c)); }
        }
    }
    let (bt, bl, br, _) = best?;
    let col = |n: V3| if n[1] == 1 { bt } else if n[1] == -1 { sch.opp(bt) } else if n[2] == 1 { bl } else if n[2] == -1 { sch.opp(bl) } else if n[0] == 1 { br } else { sch.opp(br) };
    let mut fixed: HashMap<String, char> = [(ku.clone(), bt), (kf.clone(), bl), (kr.clone(), br)].into_iter().collect();
    let (x, l1, l2, topall) = (sr.has("foto-cruz-de-baixo-montada"), sr.has("foto-primeira-camada-montada"), sr.has("foto-camadas-de-baixo-resolvidas"), sr.has("foto-topo-todo-na-cor-de-cima"));
    let mut allowed: HashMap<String, BTreeSet<char>> = HashMap::new();
    let lim = |allowed: &mut HashMap<String, BTreeSet<char>>, k: &str, s: BTreeSet<char>| { let n = match allowed.get(k) { Some(o) => o.intersection(&s).copied().collect(), None => s }; allowed.insert(k.to_string(), n); };
    for (p, n) in vis() {
        let k = skey(p, n);
        if n[1] == 1 { if topall { lim(&mut allowed, &k, [bt].into()); } }
        else if p[1] == -1 && (l1 || (x && p.iter().filter(|v| **v != 0).count() == 2)) { lim(&mut allowed, &k, [col(n)].into()); }
        else if p[1] == 0 && l2 { lim(&mut allowed, &k, [col(n)].into()); }
        if l1 { lim(&mut allowed, &k, LETTERS.iter().copied().filter(|c| *c != sch.opp(bt)).collect()); }
        if topall && n[1] != 1 { lim(&mut allowed, &k, LETTERS.iter().copied().filter(|c| *c != bt).collect()); }
    }
    let known: Vec<(String, char)> = allowed.iter().filter(|(_, s)| s.len() == 1).map(|(k, s)| (k.clone(), *s.iter().next().unwrap())).collect();
    let bad = known.iter().filter(|(k, l)| cost[k][li(*l)] > 2.5).count();
    let _ = (voted, bad);
    let assume = true;                      // conflicts are only marked, never a reason to drop the stage
    let mut stage_k: HashSet<String> = HashSet::new();
    let mut viol: BTreeSet<String> = BTreeSet::new();
    if force.is_some() {
        // the centres the photo shows against the stage: the top one must be the top colour, and the three together a real cube
        let ors = sch.orients();
        let top_t = if fixed_top { top } else { bt };
        let top_bad = fixed_top && bt != top;
        let ok3 = ors.contains(&(bt, bl, br));
        if top_bad { allowed.insert(ku.clone(), [top].into()); viol.insert(ku.clone()); photo_seen.insert(ku.clone(), bt); }
        if !ok3 {
            allowed.insert(kf.clone(), ors.iter().filter(|o| o.0 == top_t).map(|o| o.1).collect());
            allowed.insert(kr.clone(), ors.iter().filter(|o| o.0 == top_t).map(|o| o.2).collect());
            viol.insert(kf.clone()); viol.insert(kr.clone()); photo_seen.insert(kf.clone(), bl); photo_seen.insert(kr.clone(), br);
        }
    }
    // stickers the stage restricts where the photo and the rule are too close to settle: they stay open (the rule only weighs)
    let mut soft: HashSet<String> = HashSet::new();
    if assume {
        for (k, s) in &allowed {
            if *k == ku || *k == kf || *k == kr { continue; }
            if s.is_empty() { continue; }
            match rule_verdict(&cost[k], s) {
                Verdict::Conflict(b) => { photo_seen.insert(k.clone(), b); viol.insert(k.clone()); }
                Verdict::Doubt => { soft.insert(k.clone()); }
                Verdict::Rule(_) => {}
            }
        }
    }
    let staged = assume && viol.is_empty();
    let allowed_v = allowed.clone();
    if assume && !viol.is_empty() && sr.stage.is_some() {
        // the cube is not at this stage: read it as without a stage, then mark the conflicts
        let free_rules = StageRules { rules: sr.rules, stage: None };
        let cx0 = Ctx { ban: ban_for(&free_rules, &sch.s), ..*cx };
        // the photo's costs as the free reading sees them (the stage's ban on a colour is not applied to them)
        let cost0: HashMap<String, Costs> = smp.rgbs.iter().map(|(k, rgb)| (k.clone(), cost_of(*rgb, smp.samp.get(k), &cx0))).collect();
        if let Some(mut g) = refine_grid(smp, &cx0, plain, &free_rules, sch, force) {
            for (k, s) in &allowed_v {
                if *k == ku || *k == kf || *k == kr { continue; }
                if let Some(v) = g.get(k) { if !s.contains(&v) {
                    // read without a stage the photo chose a forbidden colour: the rule weighs RULE_PEN against it
                    match rule_verdict(&cost0[k], s) {
                        Verdict::Conflict(_) => { photo_seen.entry(k.clone()).or_insert(v); viol.insert(k.clone()); }
                        Verdict::Rule(b) => { g.grid.insert(k.clone(), Some(b)); }
                        Verdict::Doubt => { g.grid.insert(k.clone(), None); }
                    }
                } }
            }
            let mut g2 = g.grid.clone(); for k in &viol { g2.insert(k.clone(), None); }
            let lg = g.slots.as_ref().map(|sl| legal_colours(&g2, sl, g.ctx.as_ref()));
            let keys: Vec<String> = g.grid.keys().cloned().collect();
            for k in keys {
                if g.grid[&k].is_some() || viol.contains(&k) { continue; }
                let Some(c) = cost0.get(&k) else { continue };
                let l = lg.as_ref().and_then(|m| m.get(&k)).filter(|l| !l.is_empty()).cloned().unwrap_or(LETTERS.to_vec());
                match allowed_v.get(&k).filter(|s| !s.is_empty()) {
                    // a sticker the stage has a rule for: the rule weighs RULE_PEN against the photo (a photo that wins over
                    // it is a conflict, never a cell filled with the forbidden colour; too close to call stays open)
                    Some(s) => match rule_verdict(c, s) {
                        Verdict::Rule(b) => { g.grid.insert(k, Some(b)); }
                        Verdict::Conflict(b) => { photo_seen.insert(k.clone(), b); viol.insert(k.clone()); }
                        Verdict::Doubt => {}
                    },
                    // no rule here: it stays open unless the pieces leave a single colour (the stage dropped by another
                    // sticker's conflict adds no evidence about this one)
                    None => if l.len() == 1 { g.grid.insert(k, Some(l[0])); },
                }
            }
            g.viol.clear();
            for k in &viol {
                let s = &allowed_v[k];
                let only = if s.len() == 1 { s.iter().next().copied() } else { None };
                let l = lg.as_ref().and_then(|m| m.get(k));
                let mut opts: Vec<char> = l.map(|l| l.iter().copied().filter(|x| s.contains(x)).collect()).unwrap_or_default();
                if opts.is_empty() { opts = s.iter().copied().collect(); }
                let gv = g.get(k);
                // the letter shown is the one the reading without a stage shows (the same cell never changes letter
                // between tabs); only a cell without a colour there takes the photo's own guess
                g.viol.insert(k.clone(), Viol { m: only.or(gv).or(photo_seen.get(k).copied()), opts, photo: gv.or(photo_seen.get(k).copied()) });
                g.grid.insert(k.clone(), None);
            }
            g.allowed = allowed_v;
            return Some(g);
        }
    }
    if !staged { allowed.clear(); } else { for (k, l) in known.iter().filter(|(k, _)| !soft.contains(k)) { fixed.insert(k.clone(), *l); certain.insert(k.clone(), *l); stage_k.insert(k.clone()); } }
    for (k, s) in &allowed {
        if viol.contains(k) && !stage_k.contains(k) { certain.remove(k); }
        let c = cost.get_mut(k).unwrap();
        for l in LETTERS { if !s.contains(&l) { if soft.contains(k) { c[li(l)] += RULE_PEN; } else { c[li(l)] = 9.0; } } }
        if !stage_k.contains(k) { let o = order(c); if c[o[0]] <= 0.9 && c[o[1]] >= c[o[0]] + 1.2 { certain.insert(k.clone(), LETTERS[o[0]]); } }
    }
    let rows: Option<i8> = if staged { if l2 { Some(0) } else if l1 { Some(-1) } else { None } } else { None };
    let top_only = staged && sr.has("foto-topo-so-pecas-do-topo");
    // slots of the visible corner / edge positions
    let mut by_pos: Vec<(V3, Vec<V3>)> = vec![];
    for (p, n) in vis() { match by_pos.iter_mut().find(|(q, _)| *q == p) { Some(e) => e.1.push(n), None => by_pos.push((p, vec![n])) } }
    let mut slots: Vec<Slot> = vec![];
    for (p, ns) in &by_pos {
        let t = p.iter().filter(|v| **v != 0).count() as u8; if t < 2 { continue; }
        let tix = if t == 3 { 0 } else { 1 };
        let mut raw = vec![];
        for (hid, h) in tb.homes[tix].iter().enumerate() { for (mi, m) in tb.rot24.iter().enumerate() {
            if top_only && p[1] == 1 && h[1] != 1 { continue; }
            if let Some(rw) = rows { if p[1] > rw && h[1] <= rw { continue; } }
            if staged && x && !l1 && t == 2 && p[1] > -1 && h[1] == -1 { continue; }
            if mulv(m, *h) != *p { continue; }
            raw.push(Opt { piece: piece_id(t, hid), t, hid, mi, l: ns.iter().map(|n| col(mulvt(m, *n))).collect() });
        }}
        let idx = tb.homes[tix].iter().position(|h| h == p).unwrap();
        slots.push(Slot { p: *p, t, idx, ns: ns.clone(), keys: ns.iter().map(|n| skey(*p, *n)).collect(), opts: raw.clone(), raw });
    }
    let ctx = CompleterCtx { rows, cross: staged && x && !l1, top_only };
    // all the cheapest legal arrangements (within delta of the best)
    let run = |strict: bool, delta: f64| -> Option<(Vec<usize>, Vec<Vec<(Opt, f64)>>, Vec<Vec<usize>>)> {
        let mut opts: Vec<Vec<(Opt, f64)>> = vec![];
        for sl in &slots {
            let mut v = vec![];
            'o: for o in &sl.raw {
                let mut c = 0.0;
                for (i, k) in sl.keys.iter().enumerate() {
                    let l = o.l[i]; let cc = cost[k][li(l)];
                    if strict && (!ok(&certain, k, l) || (cc > 2.5 && !stage_k.contains(k))) { continue 'o; }
                    c += cc + if certain.get(k).map(|x| *x != l).unwrap_or(false) { 3.0 } else { 0.0 };
                }
                v.push((o.clone(), c));
            }
            v.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
            opts.push(v);
        }
        if opts.iter().any(|v| v.is_empty()) { return None; }
        let mut ord: Vec<usize> = (0..slots.len()).collect();
        ord.sort_by_key(|i| opts[*i].len());
        let mut lb = vec![0.0; ord.len() + 1];
        for i in (0..ord.len()).rev() { lb[i] = lb[i + 1] + opts[ord[i]][0].1; }
        struct St<'a> { ord: &'a [usize], opts: &'a [Vec<(Opt, f64)>], lb: &'a [f64], slots: &'a [Slot], ctx: &'a CompleterCtx, used: u32, pick: Vec<usize>, sols: Vec<(f64, Vec<usize>)>, best: f64, nodes: u64, over: bool, delta: f64 }
        fn dfs(s: &mut St, i: usize, c: f64) {
            if s.over { return; }
            if i == s.ord.len() {
                let items: Vec<(V3, &Opt)> = s.ord.iter().enumerate().map(|(a, si)| (s.slots[*si].p, &s.opts[*si][s.pick[a]].0)).collect();
                if !crate::motor::pieces::complete_hidden(s.ctx, &items) { return; }
                s.sols.push((c, s.pick.clone())); if c < s.best { s.best = c; } return;
            }
            let si = s.ord[i];
            for oi in 0..s.opts[si].len() {
                s.nodes += 1; if s.nodes > 3_000_000 { s.over = true; return; }
                let (ref o, oc) = s.opts[si][oi];
                if c + oc + s.lb[i + 1] > s.best + s.delta { break; }
                if s.used & (1 << o.piece) != 0 { continue; }
                s.used |= 1 << o.piece; s.pick[i] = oi; dfs(s, i + 1, c + oc); s.used &= !(1 << o.piece);
            }
        }
        let mut st = St { ord: &ord, opts: &opts, lb: &lb, slots: &slots, ctx: &ctx, used: 0, pick: vec![0; ord.len()], sols: vec![], best: f64::INFINITY, nodes: 0, over: false, delta };
        dfs(&mut st, 0, 0.0);
        if st.over || st.sols.is_empty() { return None; }
        let best = st.best;
        let sols: Vec<Vec<usize>> = st.sols.into_iter().filter(|s| s.0 <= best + delta).map(|s| s.1).collect();
        Some((ord, opts, sols))
    };
    let mark_viol = |g: &mut Reading, fixed: &HashMap<String, char>| {
        g.viol.clear();
        let mut g2 = g.grid.clone(); for k in &viol { if !stage_k.contains(k) { g2.insert(k.clone(), None); } }
        let lg_all = if !slots.is_empty() && viol.iter().any(|k| !stage_k.contains(k)) { Some(legal_colours(&g2, &slots, Some(&ctx))) } else { None };
        for k in &viol {
            let s = &allowed_v[k];
            let mut m = g.get(k).or(photo_cert.get(k).copied());
            let opts = if stage_k.contains(k) { m = fixed.get(k).copied(); m.into_iter().collect() } else {
                let mut o: Vec<char> = lg_all.as_ref().and_then(|x| x.get(k)).map(|l| l.iter().copied().filter(|x| s.contains(x)).collect()).unwrap_or_default();
                if o.is_empty() { o = s.iter().copied().collect(); } o
            };
            g.viol.insert(k.clone(), Viol { m, opts, photo: photo_seen.get(k).copied().or(m) });
            g.grid.insert(k.clone(), None);
        }
    };
    let (res, relaxed) = match run(true, 0.35) { Some(r) => (Some(r), false), None => (run(false, 0.5), true) };
    let Some((ord, opts, sols)) = res else {
        // no legal cube: at least never keep a piece that cannot exist
        let mut g = Reading { grid: plain.clone(), ..Default::default() };
        for k in &stage_k { g.grid.insert(k.clone(), fixed.get(k).copied()); }
        for sl in &slots {
            let got: Vec<Option<char>> = sl.keys.iter().map(|k| g.get(k)).collect();
            if !sl.raw.iter().any(|o| o.l.iter().enumerate().all(|(i, l)| got[i].map(|x| x == *l).unwrap_or(true))) {
                for k in &sl.keys { if !fixed.contains_key(k) { g.grid.insert(k.clone(), None); } }
            }
        }
        g.slots = Some(slots.clone()); g.ctx = Some(ctx); g.allowed = allowed_v.clone();
        mark_viol(&mut g, &fixed);
        return Some(g);
    };
    let mut seen: HashMap<String, BTreeSet<char>> = HashMap::new();
    for sol in &sols { for (i, oi) in sol.iter().enumerate() { let si = ord[i]; for (j, k) in slots[si].keys.iter().enumerate() { seen.entry(k.clone()).or_default().insert(opts[si][*oi].0.l[j]); } } }
    let mut g = Reading::default();
    for (k, v) in &fixed { g.grid.insert(k.clone(), Some(*v)); }
    for (k, s) in &seen { g.grid.insert(k.clone(), if s.len() == 1 { s.iter().next().copied() } else { None }); }
    for (p, n) in vis() { g.grid.entry(skey(p, n)).or_insert(None); }
    if relaxed {                                                     // stickers that had to change are not trusted: '?'
        let keys: Vec<String> = g.grid.keys().cloned().collect();
        for k in keys {
            let Some(v) = g.get(&k) else { continue };
            if fixed.contains_key(&k) { continue; }
            if let Some(c) = cost.get(&k) { let b = LETTERS[order(c)[0]]; if b != v { g.grid.insert(k, None); } }
        }
    }
    g.slots = Some(slots.clone()); g.ctx = Some(ctx); g.allowed = allowed_v.clone();
    mark_viol(&mut g, &fixed);
    Some(g)
}

// ---------- the whole cube behind a reading ----------
/// the visible colours as read, the hidden cubelets the stage declares solved, everything else open
pub fn photo_col(rd: &Reading, sr: &StageRules, sch: &Scheme) -> Option<Col> {
    let kc = |n: V3| skey(n, n);
    let mut top = rd.get(&kc([0, 1, 0])); let mut cl = rd.get(&kc([0, 0, 1])); let mut cr = rd.get(&kc([1, 0, 0]));
    if top.is_none() || cl.is_none() || cr.is_none() {
        let col: Col = rd.grid.iter().filter_map(|(k, v)| v.map(|c| (k.clone(), c))).collect();
        if let Some(cs) = centre_scheme(&sch.s, &col) { if cs.cen.iter().all(|c| c.is_some()) { top = cs.cen[face_idx([0, 1, 0])]; cl = cs.cen[face_idx([0, 0, 1])]; cr = cs.cen[face_idx([1, 0, 0])]; } }
    }
    let (top, cl, cr) = (top?, cl?, cr?);
    let face = |n: V3| if n[1] == 1 { top } else if n[1] == -1 { sch.opp(top) } else if n[2] == 1 { cl } else if n[2] == -1 { sch.opp(cl) } else if n[0] == 1 { cr } else { sch.opp(cr) };
    let off = !rd.viol.is_empty();
    let pre = precondition_cells(sr, &face, off, &solved_state(&sch.s));
    let visk: HashSet<String> = vis().iter().map(|(p, n)| skey(*p, *n)).collect();
    let mut col = Col::new();
    for st in solved_state(&sch.s) {
        let k = skey(st.p, st.n);
        let v = if visk.contains(&k) { rd.get(&k) } else { pre.get(&k).copied() };
        if let Some(c) = v { col.insert(k, c); }
    }
    Some(col)
}

/// The cells the stage's own preconditions define, whatever the picture or photo shows: the cross of the lower layer
/// (`foto-cruz-de-baixo-montada`) or the whole lower layer(s) (`foto-primeira-camada-montada`, `foto-camadas-de-baixo-resolvidas`),
/// each sticker with the colour of the face it sits on (`face`). `off` drops them (a reading that already breaks a rule).
/// The single place that knows these preconditions: the photo's hidden cells and the case simulator both use it.
pub fn precondition_cells(sr: &StageRules, face: &dyn Fn(V3) -> char, off: bool, cells: &[Sticker]) -> Col {
    let (x, l1, l2) = (sr.has("foto-cruz-de-baixo-montada"), sr.has("foto-primeira-camada-montada"), sr.has("foto-camadas-de-baixo-resolvidas"));
    let rows: Option<i8> = if off { None } else if l2 { Some(0) } else if l1 { Some(-1) } else { None };
    cells.iter().filter(|s| rows.map(|r| s.p[1] <= r).unwrap_or(false) || (!off && x && s.p[1] == -1 && s.p.iter().filter(|q| **q != 0).count() == 2))
        .map(|s| (skey(s.p, s.n), face(s.n))).collect()
}

/// colours a sticker of the reading may take without breaking any rule of the discovery
pub fn photo_options(rd: &Reading, k: &str, sr: &StageRules, sch: &Scheme) -> Vec<char> { photo_options_steps(rd, k, sr, sch).0 }

/// the same colours, and how many are left after each filter: the stage's rules, the legal pieces, the cube analysis
pub fn photo_options_steps(rd: &Reading, k: &str, sr: &StageRules, sch: &Scheme) -> (Vec<char>, [usize; 3]) {
    let ban = ban_for(sr, &sch.s);
    let mut g = rd.clone(); g.grid.insert(k.to_string(), None);
    let mut list: Vec<char> = LETTERS.iter().copied().filter(|l| Some(*l) != ban).collect();
    let mut st = [list.len(); 3];
    let centre = NORMS6.iter().any(|n| skey(*n, *n) == k);
    if let (Some(slots), false) = (&rd.slots, centre) {
        let lg = legal_colours(&g.grid, slots, rd.ctx.as_ref());
        match lg.get(k) { Some(l) => list.retain(|x| l.contains(x)), None => list.clear() }
    }
    st[1] = list.len(); st[2] = list.len();
    if let Some(col) = photo_col(&g, sr, sch) {
        let only: HashSet<String> = [k.to_string()].into();
        let a = analyse_cube(&sch.s, &col, Some(&only));
        if !a.ok { st[2] = 0; return (vec![], st); }
        if let Some(d) = a.dom.get(k) { list.retain(|x| d.contains(x)); }
        st[2] = list.len();
    }
    (list, st)
}

/// a colour chosen for a sticker of the reading: the other open stickers' choices narrow (or widen) with it
pub fn set_colour(rd: &Reading, k: &str, l: char, sr: &StageRules, sch: &Scheme) -> Reading {
    let mut r = rd.clone();
    r.grid.insert(k.to_string(), Some(l));
    r.viol.remove(k);
    r.opts.remove(k);
    if let Some(slots) = &rd.slots {
        let lg = legal_colours(&r.grid, slots, rd.ctx.as_ref());
        for (k2, list) in r.opts.iter_mut() { if let Some(l2) = lg.get(k2) { if !l2.is_empty() { let mut n: Vec<char> = list.iter().copied().filter(|x| l2.contains(x)).collect(); n.extend(l2.iter().copied().filter(|x| !list.contains(x))); *list = n; } } }
        if let Some(col) = photo_col(&r, sr, sch) {
            let a = analyse_cube(&sch.s, &col, None);
            let ban = ban_for(sr, &sch.s);
            if a.ok { for (k2, list) in r.opts.iter_mut() { if let Some(d) = a.dom.get(k2) { if !d.is_empty() { let mut f: Vec<char> = list.iter().copied().filter(|x| d.contains(x)).collect(); f.extend(d.iter().copied().filter(|x| !list.contains(x) && Some(*x) != ban)); if !f.is_empty() { *list = f; } } } } }
        }
    }
    r
}

/// the colours a photo identified -> the simulator's cube; hidden centres from the scheme; what the rules settle goes along
pub fn free_from_reading(rd: &Reading, sch: &Scheme) -> (State, usize) {
    let mut st: State = solved_state(&sch.s).iter().map(|s| Sticker { c: rd.get(&skey(s.p, s.n)).unwrap_or('g'), ..*s }).collect();
    let col: Col = col_of(&st);
    if let Some(cs) = centre_scheme(&sch.s, &col) { for s in st.iter_mut() { if s.p == s.n && s.c == 'g' { s.c = cs.cen[face_idx(s.n)].unwrap_or('g'); } } }
    let col: Col = col_of(&st);
    let keys: Vec<String> = st.iter().map(|s| skey(s.p, s.n)).collect();
    let mut n = 0;
    if let Ok(found) = deduce_colours(&sch.s, &col, &keys) { for s in st.iter_mut() { if let Some(l) = found.get(&skey(s.p, s.n)) { s.c = *l; n += 1; } } }
    (st, n)
}

// ---------- recognition of the stage's case ----------
#[derive(Clone, Debug, serde::Serialize)]
pub struct Match { pub idx: usize, pub name: String, pub mm: usize, pub k: usize, pub n: usize, pub st: Vec<String> }
pub enum Recog { Free, Error(String), Matches { list: Vec<Match> } }


fn case_list(c: &Case, perm: bool, sch: &Scheme) -> Vec<(V3, V3, char)> {
    let Diagram::Flat(d) = &c.d else { return vec![] };
    flat_cells(d).into_iter().map(|(p, n, v)| (p, n, if perm && v == 'g' { sch.colour_of(n) } else { v })).collect()
}

/// the cells of a flat picture (or of its mask): position, side and code
fn flat_cells(d: &crate::data::Flat) -> Vec<(V3, V3, char)> {
    let mut out = vec![];
    let ch = |v: &String| v.chars().next().unwrap_or('g');
    let mut put = |p: V3, n: V3, v: char| out.push((p, n, v));
    for (r, row) in d.up.iter().enumerate() { for (i, v) in row.iter().enumerate() { put([i as i8 - 1, 1, r as i8 - 1], [0, 1, 0], ch(v)); } }
    for (i, v) in d.back.iter().enumerate() { put([i as i8 - 1, 1, -1], [0, 0, -1], ch(v)); }
    for (i, v) in d.front.iter().enumerate() { put([i as i8 - 1, 1, 1], [0, 0, 1], ch(v)); }
    for (r, v) in d.left.iter().enumerate() { put([-1, 1, r as i8 - 1], [-1, 0, 0], ch(v)); }
    for (r, v) in d.right.iter().enumerate() { put([1, 1, r as i8 - 1], [1, 0, 0], ch(v)); }
    out
}

/// the positions of a permutation case (turns before and after): the side colours on the stickers `seen`, without the
/// corners' ones when the picture leaves the corners out
fn pll_states(c: &Case, corners: bool, seen_keys: &HashSet<String>, sch: &Scheme) -> Vec<(Vec<(String, char)>, Vec<String>)> {
    let e: HashMap<String, char> = case_list(c, true, sch).into_iter().map(|(p, n, v)| (skey(p, n), v)).collect();
    let face_n: [V3; 4] = [[0, 0, 1], [1, 0, 0], [0, 0, -1], [-1, 0, 0]];
    let home4: Vec<char> = face_n.iter().map(|n| sch.colour_of(*n)).collect();
    let corner_p: [V3; 4] = [[1, 1, 1], [1, 1, -1], [-1, 1, -1], [-1, 1, 1]];
    let edge_p: [V3; 4] = [[0, 1, 1], [1, 1, 0], [0, 1, -1], [-1, 1, 0]];
    let (mut cp, mut ep) = ([0usize; 4], [0usize; 4]);
    let mut ok = true;
    for j in 0..4 {
        let a = e.get(&skey(corner_p[j], face_n[j])).copied(); let b = e.get(&skey(corner_p[j], face_n[(j + 1) % 4])).copied();
        let h = (0..4).find(|k| Some(home4[*k]) == a && Some(home4[(k + 1) % 4]) == b);
        let he = e.get(&skey(edge_p[j], face_n[j])).and_then(|x| home4.iter().position(|y| y == x));
        match (if corners { h } else { Some(j) }, he) { (Some(h), Some(he)) => { cp[h] = j; ep[he] = j; }, _ => ok = false }
    }
    let up: Vec<String> = vis().iter().filter(|(_, n)| n[1] == 1).map(|(p, n)| skey(*p, *n)).collect();
    let mut out = vec![]; let mut seen = HashSet::new();
    if ok { for a in 0..4 { for b in 0..4 {
        let mut st: Vec<(String, char)> = vec![];
        let mut set = |k: String, v: char| { if let Some(x) = st.iter_mut().find(|x| x.0 == k) { x.1 = v; } else { st.push((k, v)); } };
        for h in 0..4 {
            let j = (cp[(h + b) % 4] + a) % 4; let je = (ep[(h + b) % 4] + a) % 4;
            if corners { set(skey(corner_p[j], face_n[j]), home4[h]); set(skey(corner_p[j], face_n[(j + 1) % 4]), home4[(h + 1) % 4]); }
            set(skey(edge_p[je], face_n[je]), home4[h]);
        }
        let v: Vec<(String, char)> = st.into_iter().filter(|(k, _)| seen_keys.contains(k)).collect();
        let mut sig: Vec<String> = v.iter().map(|(k, c)| format!("{k}={c}")).collect(); sig.sort();
        if !seen.insert(sig.join(",")) { continue; }
        let mut stk = up.clone(); stk.extend(v.iter().map(|x| x.0.clone()));
        out.push((v, stk));
    }}}
    out
}

fn case_keys(c: &Case, k: usize, slot_pair: bool, sch: &Scheme) -> Vec<String> {
    if slot_pair { if let Diagram::Persp(l) = &c.d { return l.iter().filter(|(_, n, code)| n[1] != -1 && "YWROGB".contains(*code)).map(|(p, n, _)| skey(*p, *n)).collect(); } }
    let mut out = vec![];
    for (p, n, e) in case_list(c, false, sch) {
        let (mut pp, mut nn) = (p, n); for _ in 0..k { pp = rot_y(pp); nn = rot_y(nn); }
        if e == 'g' { continue; }
        if nn[1] == 1 || ((nn[2] == 1 || nn[0] == 1) && pp[1] == 1) { out.push(skey(pp, nn)); }
    }
    out
}

/// the stage's cases that the reading shows (every visible sticker that counts must coincide)
pub fn recognize(rd: &Reading, sr: &StageRules, cases: &[Case], sch: &Scheme, tx: &dyn Fn(&str, &[(&str, String)]) -> String, colour_name: &dyn Fn(char) -> String) -> Recog {
    let Some(key) = sr.stage else { return Recog::Free };
    let mut raw = rd.grid.clone();
    for (k, v) in &rd.viol { if let Some(m) = v.m { raw.insert(k.clone(), Some(m)); } }   // an X: the algorithms are matched with the colour the stage dictates
    let g = |k: &str| raw.get(k).copied().flatten();
    let (top, cl, cr) = (g(&skey([0, 1, 0], [0, 1, 0])), g(&skey([0, 0, 1], [0, 0, 1])), g(&skey([1, 0, 0], [1, 0, 0])));
    let fixed_top = sr.has("foto-centro-de-cima-obrigatorio");
    let nm = |c: char| colour_name(c);
    let Some(top) = top else { return Recog::Error(tx("erro_topo_ilegivel", &[])) };
    if fixed_top && top != sch.s[0] { return Recog::Error(tx("erro_topo_cor", &[("cor", nm(top))])); }
    let (cl, cr) = match (cl, cr) {
        (None, None) => return Recog::Error(tx("erro_laterais_ilegiveis", &[])),
        (None, _) => return Recog::Error(tx("erro_esquerda_ilegivel", &[])),
        (_, None) => return Recog::Error(tx("erro_direita_ilegivel", &[])),
        (Some(a), Some(b)) => (a, b),
    };
    if fixed_top {
        if cl == top || cl == sch.opp(top) { return Recog::Error(tx("erro_esquerda_cor", &[("cor", nm(cl))])); }
        if cr == top || cr == sch.opp(top) { return Recog::Error(tx("erro_direita_cor", &[("cor", nm(cr))])); }
        if sch.right_of(top, cl) != cr { return Recog::Error(tx("erro_laterais_nao_vizinhas", &[("esq", nm(cl)), ("dir", nm(cr))])); }
    } else if !sch.orients().contains(&(top, cl, cr)) { return Recog::Error(tx("erro_centros_impossiveis", &[("cima", nm(top)), ("esq", nm(cl)), ("dir", nm(cr))])); }
    // the photo's colours as the scheme's: top -> U, left -> F, right -> R
    let mut role: HashMap<char, char> = HashMap::new();
    role.insert(top, sch.s[0]); role.insert(sch.opp(top), sch.s[1]); role.insert(cl, sch.s[2]); role.insert(cr, sch.s[4]); role.insert(sch.opp(cl), sch.s[3]); role.insert(sch.opp(cr), sch.s[5]);
    let grid: HashMap<String, Option<char>> = raw.iter().map(|(k, v)| (k.clone(), v.and_then(|c| role.get(&c).copied()))).collect();
    let gg = |k: &str| grid.get(k).copied().flatten();
    let has_c = |c: &Case, r: &str| sr.has(r) || c.rules.iter().any(|x| x == r);
    let base_col: Option<Col> = if sr.has("foto-pecas-do-caso-validas") {
        let mut r2 = rd.clone(); r2.grid = raw.clone();
        photo_col(&r2, sr, sch).map(|c| c.into_iter().filter_map(|(k, v)| role.get(&v).map(|r| (k, *r))).collect())
    } else { None };
    let mut res: Vec<Match> = vec![];
    for (idx, c) in cases.iter().enumerate() {
        let mut best: Option<(usize, usize, usize, Option<Vec<String>>)> = None;
        if has_c(c, "foto-reconhecer-par-do-slot") {
            let (mut mm, mut cnt) = (0, 0);
            if let Diagram::Persp(l) = &c.d { for (p, n, code) in l { if n[1] != -1 && "YWROGB".contains(*code) { cnt += 1; if gg(&skey(*p, *n)) != Some(*code) { mm += 1; } } } }
            // the case's own pieces (the pair) with ALL their colours, the hidden ones too: the cube read so far plus those colours must
            // still be a real cube (each piece once, twist and parity right); a pair piece already read elsewhere rules the case out
            if mm == 0 && has_c(c, "foto-pecas-do-caso-validas") && !c.par.is_empty() {
                if let Some(base) = &base_col {
                    let mut col = base.clone();
                    for (p, n, v) in &c.par { col.insert(skey(*p, *n), *v); }
                    if crate::motor::pieces::complete_colours(&sch.s, &col).is_none() { mm = 99; }
                }
            }
            best = Some((mm, 0, cnt, None));
        } else if has_c(c, "foto-reconhecer-permutacao") {
            let (mut low, mut low_n) = (0, 0);
            for (p, n) in vis() {
                let ph = gg(&skey(p, n));
                if n[1] == 1 { if sr.has("foto-topo-todo-na-cor-de-cima") { low_n += 1; if ph != Some(sch.s[0]) { low += 1; } } }
                else if p[1] < 1 && sr.has("foto-camadas-de-baixo-resolvidas") { low_n += 1; if ph != Some(sch.colour_of(n)) { low += 1; } }
            }
            // a picture that leaves the corners out says itself what the top must show
            let corners = !has_c(c, "foto-cantos-nao-contam");
            if !corners { for (p, n, e) in case_list(c, false, sch) { if n[1] == 1 && e != 'g' { low_n += 1; if gg(&skey(p, n)) != Some(e) { low += 1; } } } }
            // the stickers compared: the visible ones and, where the case says so, the hidden ones the reading brings
            let mut seen: HashSet<String> = vis().iter().map(|(p, n)| skey(*p, *n)).collect();
            if has_c(c, HIDDEN) { seen.extend(grid.iter().filter(|(_, v)| v.is_some()).map(|(k, _)| k.clone())); }
            for (i, (v, st)) in pll_states(c, corners, &seen, sch).into_iter().enumerate() {
                let mut mm = low; let cnt = low_n + v.len();
                for (k, col) in &v { if gg(k) != Some(*col) { mm += 1; } }
                if best.as_ref().map(|b| mm < b.0).unwrap_or(true) { best = Some((mm, i, cnt, Some(st))); }
            }
            if best.is_none() { best = Some((99, 0, 0, None)); }
        } else if has_c(c, "foto-reconhecer-orientacao") {
            let list = case_list(c, false, sch);
            let (mut low, mut low_n) = (0, 0);
            if sr.has("foto-camadas-de-baixo-resolvidas") { for (p, n) in vis() { if n[1] != 1 && p[1] < 1 { low_n += 1; if gg(&skey(p, n)) != Some(sch.colour_of(n)) { low += 1; } } } }
            let only_top = has_c(c, "foto-comparar-so-cor-de-cima");
            for k in 0..4 {
                let (mut mm, mut cnt) = (low, low_n);
                for (p, n, e) in &list {
                    let (mut pp, mut nn) = (*p, *n); for _ in 0..k { pp = rot_y(pp); nn = rot_y(nn); }
                    if !(nn[1] == 1 || ((nn[2] == 1 || nn[0] == 1) && pp[1] == 1)) { continue; }
                    if *e == 'g' && (!only_top || (has_c(c, "foto-cantos-nao-contam") && pp[0] != 0 && pp[2] != 0)) { continue; }
                    let ph = gg(&skey(pp, nn)); cnt += 1;
                    let t = sch.s[0];
                    if if only_top { (*e == t) != (ph == Some(t)) } else { ph != Some(*e) } { mm += 1; }
                }
                if best.as_ref().map(|b| mm < b.0).unwrap_or(true) { best = Some((mm, k, cnt, None)); }
            }
        }
        let (mm, k, n, st) = best.unwrap_or((99, 0, 0, None));
        let slot_pair = has_c(c, "foto-reconhecer-par-do-slot");
        res.push(Match { idx, name: c.t.clone(), mm, k, n, st: st.unwrap_or_else(|| case_keys(c, k, slot_pair, sch)) });
    }
    res.sort_by(|a, b| a.mm.cmp(&b.mm).then(b.n.cmp(&a.n)).then(cases[a.idx].o.cmp(&cases[b.idx].o)).then(a.idx.cmp(&b.idx)));
    let exact: Vec<Match> = res.into_iter().filter(|r| r.mm == 0).collect();
    if exact.is_empty() { return Recog::Error(tx("erro_nenhum_caso", &[("cima", nm(top)), ("esq", nm(cl)), ("dir", nm(cr)), ("etapa", key.to_string())])); }
    let lim = if sr.has("foto-mostrar-ate-40-casos") { 40 } else { exact.len() };
    Recog::Matches { list: exact.into_iter().take(lim).collect() }
}

/// the flat picture as the photographed cube: top-layer turns and the shift of the side colours that match the photo best;
/// returns (turns, shift, bars [B F L R], the letters of the sides F R B L under this view); `turns` / `shifts`: how many to try (1 or 4)
pub fn best_view(d: &Diagram, rd: &Reading, turns: usize, shifts: usize, sch: &Scheme) -> Option<(usize, usize, [char; 4], [char; 4])> {
    let Diagram::Flat(f) = d else { return None };
    let cl = rd.get(&skey([0, 0, 1], [0, 0, 1]))?; let cr = rd.get(&skey([1, 0, 0], [1, 0, 0]))?;
    let bars = [sch.opp(cl), cl, sch.opp(cr), cr];                   // B F L R
    let sides = [sch.s[2], sch.s[4], sch.s[3], sch.s[5]];             // F R B L
    let role = |c: char| match sides.iter().position(|x| *x == c) { Some(0) => bars[1], Some(1) => bars[3], Some(2) => bars[0], Some(3) => bars[2], _ => c };
    let mut best: Option<(usize, usize, usize)> = None;
    for t in 0..turns {
        let r = crate::cube::rot_flat(f, t);
        let ch = |v: &String| v.chars().next().unwrap_or('g');
        let mut cells: Vec<(String, char)> = vec![];
        for (i, row) in r.up.iter().enumerate() { for (j, v) in row.iter().enumerate() { cells.push((skey([j as i8 - 1, 1, i as i8 - 1], [0, 1, 0]), ch(v))); } }
        for (j, v) in r.front.iter().enumerate() { cells.push((skey([j as i8 - 1, 1, 1], [0, 0, 1]), ch(v))); }
        for (i, v) in r.right.iter().enumerate() { cells.push((skey([1, 1, i as i8 - 1], [1, 0, 0]), ch(v))); }
        // the back and the left only count when the reading brings them (hidden in the photo, told by the rest of the cube)
        for (j, v) in r.back.iter().enumerate() { cells.push((skey([j as i8 - 1, 1, -1], [0, 0, -1]), ch(v))); }
        for (i, v) in r.left.iter().enumerate() { cells.push((skey([-1, 1, i as i8 - 1], [-1, 0, 0]), ch(v))); }
        for sh in 0..shifts {
            let fnc = |v: char| match sides.iter().position(|x| *x == v) { Some(q) => role(sides[(q + sh) % 4]), None => v };
            let mm = cells.iter().filter(|(k, v)| "YWROGB".contains(*v) && rd.get(k).map(|ph| fnc(*v) != ph).unwrap_or(false)).count();
            if best.map(|b| mm < b.0).unwrap_or(true) { best = Some((mm, t, sh)); }
        }
    }
    let (_, t, sh) = best?;
    // code -> letter under this view (for the picture's colours)
    let map4 = [0, 1, 2, 3].map(|q| role(sides[(q + sh) % 4]));
    Some((t, sh, bars, map4))
}

/// the same for a case about to be applied to the cube `st`, held as the picture shows it: only the side colours are
/// looked for, and only by the stickers the case observes (all of them when it marks none)
pub fn step_view(c: &Case, st: &State, sch: &Scheme) -> Option<([char; 4], [char; 4])> {
    best_view(&c.d, &step_reading(c, st), 1, 4, sch).map(|(_, _, bars, map4)| (bars, map4))
}

/// what a step's picture shows (`d`, with the colours of its view) on the cube `st`: its coloured stickers and the centres.
/// The simulator opened from a step goes by this, so that both always agree
pub fn picture_reading(d: &Diagram, st: &State) -> Reading {
    let mut grid: HashMap<String, Option<char>> = st.iter().filter(|s| s.p == s.n).map(|s| (skey(s.p, s.n), Some(s.c))).collect();
    if let Diagram::Flat(f) = d { for (p, n, v) in flat_cells(f) { if LETTERS.contains(&v) { grid.insert(skey(p, n), Some(v)); } } }
    Reading { grid, ..Default::default() }
}

/// the cube `st` as the case about to be applied to it reads it: the stickers it observes (all of them when it marks none)
/// and the centres
fn step_reading(c: &Case, st: &State) -> Reading {
    let seen: Option<HashSet<String>> = c.obs.as_ref().map(|o| flat_cells(o).into_iter().filter(|x| x.2 == '1').map(|(p, n, _)| skey(p, n)).collect());
    let on = |s: &Sticker| s.p == s.n || seen.as_ref().map(|k| k.contains(&skey(s.p, s.n))).unwrap_or(true);
    Reading { grid: st.iter().filter(|s| on(s)).map(|s| (skey(s.p, s.n), Some(s.c))).collect(), ..Default::default() }
}

/// colour variation of the photographed cube: where its front / right centres sit among the side colours
pub fn photo_var(rd: &Reading, sch: &Scheme) -> usize {
    let sides = [sch.s[2], sch.s[4], sch.s[3], sch.s[5]];
    let f = rd.get(&skey([0, 0, 1], [0, 0, 1])).and_then(|c| sides.iter().position(|x| *x == c));
    let r = rd.get(&skey([1, 0, 0], [1, 0, 0])).and_then(|c| sides.iter().position(|x| *x == c));
    f.or(r.map(|r| (r + 3) % 4)).unwrap_or(0)
}

