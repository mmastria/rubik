//! A stage rule weighs against the photo (RULE_PEN): it settles the stickers the photo leaves between close colours, and only
//! a photo that clearly prefers a forbidden colour is a conflict. Photo: an orange face (tests/fixtures/ob3.rgba) whose three
//! lower stickers are repainted the way a shadow shifts orange toward red.
use rubik_core::cube::{scheme6, skey};
use rubik_core::data::{Data, Rules};
use rubik_core::motor::reading::*;
use rubik_core::photo::*;

const QUINA: ([i8; 3], [i8; 3]) = ([-1, -1, 1], [0, 0, 1]);   // bottom corner, orange face
const BAIXO: ([i8; 3], [i8; 3]) = ([0, -1, 1], [0, 0, 1]);    // bottom edge
const EDGE: ([i8; 3], [i8; 3]) = ([1, 0, 1], [0, 0, 1]);      // middle edge next to the blue face

fn paint(img: &mut Img, cam: &[f64; 12], rect: &Rect, (p, n): ([i8; 3], [i8; 3]), rgb: [u8; 3]) {
    let c = rect.map(sticker_corners(cam, p, n).0);
    let (cx, cy) = ((c[0] * img.w as f64) as i64, (c[1] * img.h as f64) as i64);
    for y in cy - 14..=cy + 14 { for x in cx - 14..=cx + 14 { let i = ((y * img.w as i64 + x) * 4) as usize; img.px[i..i + 3].copy_from_slice(&rgb); } }
}

fn read(tints: &[(([i8; 3], [i8; 3]), [u8; 3])], stage: Option<&str>) -> Reading {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    let d = Data::parse(&std::fs::read_to_string(format!("{root}data/data.json")).unwrap()).unwrap();
    let m = d.methods.iter().find(|m| m.id == "adelf").unwrap();
    let rules = Rules::for_method(&d, m);
    let sch = Scheme { s: scheme6(&d) };
    let mut img = Img { w: 640, h: 640, px: std::fs::read(format!("{root}tests/fixtures/ob3.rgba")).unwrap() };
    let rect = Rect { ox: 0.125, oy: 0.0, w: 0.75, h: 1.0 };
    let (cam, _) = rubik_core::pose::fit_pose(&img, &rect).expect("pose");
    for (k, rgb) in tints { paint(&mut img, &cam, &rect, *k, *rgb); }
    sample_grid(&img, &cam, &rect, &StageRules { rules: &rules, stage }, &sch)
}
fn st(rd: &Reading, k: ([i8; 3], [i8; 3])) -> String {
    let k = skey(k.0, k.1);
    match rd.viol.get(&k) { Some(v) => format!("X{}", v.photo.map(|c| c.to_string()).unwrap_or_default()), None => rd.get(&k).map(|c| c.to_string()).unwrap_or(format!("?{}", rd.opts.get(&k).map(|o| o.iter().take(2).collect::<String>()).unwrap_or_default())) }
}

const TIE: [u8; 3] = [205, 65, 32];      // R 1.2 / O 1.1: the photo cannot tell
const LEAN: [u8; 3] = [200, 60, 33];     // R 1.0 / O 1.3: leans to red by less than the rule weighs
const RED: [u8; 3] = [230, 30, 30];      // clearly red (R 1.0 / O 2.2)

fn all(tints: &[(([i8; 3], [i8; 3]), [u8; 3])]) -> Vec<String> {
    [None, Some("F2L"), Some("OLL"), Some("PLL")].iter().map(|s| { let rd = read(tints, *s); format!("{:?}: quina {} baixo {} edge {}", s, st(&rd, QUINA), st(&rd, BAIXO), st(&rd, EDGE)) }).collect()
}
fn three(rgb: [u8; 3]) -> Vec<String> { all(&[(QUINA, rgb), (BAIXO, rgb), (EDGE, rgb)]) }

#[test]
fn rule_decides_close_colours_and_a_clear_photo_is_a_conflict() {
    // the photo cannot tell: free, all three are doubts; F2L's rule covers only the bottom edge (settled to O), the corner
    // and the middle edge stay doubts; OLL and PLL cover all three
    let t = three(TIE);
    assert_eq!(t[0], "None: quina ?OR baixo ?OR edge ?OR");
    assert_eq!(t[1], "Some(\"F2L\"): quina ?OR baixo O edge ?OR");
    assert_eq!(t[2], "Some(\"OLL\"): quina O baixo O edge O");
    assert_eq!(t[3], "Some(\"PLL\"): quina O baixo O edge O");
    // leaning to red by less than the rule weighs (RULE_PEN): the rule still decides
    let l = three(LEAN);
    assert_eq!(l[0], "None: quina ?RO baixo ?RO edge ?RO");
    assert_eq!(l[1], "Some(\"F2L\"): quina ?RO baixo O edge ?RO");
    assert_eq!(l[2], "Some(\"OLL\"): quina O baixo O edge O");
    assert_eq!(l[3], "Some(\"PLL\"): quina O baixo O edge O");
    // the photo prefers red by more than the rule weighs: a conflict (black), never a red cell against the stage
    for rgb in [RED] {
        let r = three(rgb);
        assert_eq!(r[1], "Some(\"F2L\"): quina R baixo XR edge R");
        assert_eq!(r[2], "Some(\"OLL\"): quina XR baixo XR edge XR");
        assert_eq!(r[3], "Some(\"PLL\"): quina XR baixo XR edge XR");
    }
}

#[test]
fn percentages_are_a_posterior_where_the_rule_weighs_in() {
    use rubik_core::motor::odds::{odds, Filter};
    use std::collections::BTreeSet;
    let tx = |k: &str| k.to_string();
    let used = |_c: char| 0usize;
    let f: Vec<Filter> = vec![];
    let all: Vec<char> = "YWROGB".chars().collect();
    let pct = |v: &[rubik_core::motor::odds::Odds], c: char| v.iter().find(|o| o.c == c).unwrap().pct;
    // order of the cost array: Y W R O G B
    let cost = [3.0, 3.0, 1.1, 1.2, 3.0, 3.0];
    let free = odds(&all, None, Some(&cost), None, Some(&all), &used, &f, &tx);
    assert_eq!(free.len(), 6);                                    // always the six colours, most likely first
    assert!(free.windows(2).all(|w| w[0].pct >= w[1].pct));
    assert_eq!(free[0].c, 'R');                                   // no rule: the photo's slight lean
    let o_only: BTreeSet<char> = ['O'].into();
    let ruled = odds(&all, None, Some(&cost), Some(&o_only), Some(&all), &used, &f, &tx);
    assert_eq!(ruled[0].c, 'O');                                  // the rule turns the near tie
    assert!(ruled[0].pct > 55, "{}", ruled[0].pct);
    assert!(pct(&ruled, 'R') > 25 && pct(&ruled, 'R') < pct(&free, 'R'));   // R falls, never disappears
    // OLL and PLL: in OLL the pieces leave only O to select, in PLL both; same rule, same photo: same percentages
    let oll = odds(&all, None, Some(&cost), Some(&o_only), Some(&['O']), &used, &f, &tx);
    for c in "YWROGB".chars() { assert_eq!(pct(&oll, c), pct(&ruled, c), "{c}"); }
    // a colour that is impossible only for the pieces weighs more than one the stage merely forbids
    let pieces = odds(&all, None, Some(&cost), None, Some(&['O']), &used, &f, &tx);
    assert!(pct(&pieces, 'R') < 10 && pct(&pieces, 'O') > 80);
    // two colours far above the rest: the rule picks between them
    let three = odds(&all, None, Some(&[3.0, 2.8, 0.6, 0.9, 3.0, 3.0]), Some(&o_only), Some(&all), &used, &f, &tx);
    assert_eq!(three[0].c, 'O'); assert!(pct(&three, 'W') <= 2);
    // a clear photo against the rule is not overturned by it
    let clear = odds(&all, None, Some(&[3.0, 3.0, 0.2, 2.8, 3.0, 3.0]), Some(&o_only), Some(&all), &used, &f, &tx);
    assert_eq!(clear[0].c, 'R');
    // the colour the reading chose does not count as evidence of itself
    let chosen = odds(&all, Some('O'), Some(&cost), None, Some(&all), &used, &f, &tx);
    assert_eq!(chosen[0].c, 'R');
    // without a photo: the colours offered are scored, the others are listed with 0
    let nophoto = odds(&['O', 'R'], Some('O'), None, None, Some(&['O', 'R']), &used, &f, &tx);
    assert_eq!(nophoto.len(), 6); assert_eq!(pct(&nophoto, 'W'), 0); assert!(pct(&nophoto, 'O') > 0);
}

/// a conflict keeps both colours on offer, with the rule weighing in: against the free reading the forbidden colour drops
/// and the one the stage wants rises
#[test]
fn conflict_lists_both_colours_with_the_rule_weighing_in() {
    use rubik_core::motor::odds::odds;
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    let d = Data::parse(&std::fs::read_to_string(format!("{root}data/data.json")).unwrap()).unwrap();
    let m = d.methods.iter().find(|m| m.id == "adelf").unwrap();
    let rules = Rules::for_method(&d, m);
    let sch = Scheme { s: scheme6(&d) };
    let k = skey(BAIXO.0, BAIXO.1);
    let pct = |stage: Option<&str>| {
        let rd = read(&[(BAIXO, RED)], stage);
        let sr = StageRules { rules: &rules, stage };
        let (opts, _) = photo_options_steps(&rd, &k, &sr, &sch);
        let all: Vec<char> = "YWROGB".chars().collect();
        let od = odds(&all, None, rd.costs.get(&k), rd.allowed.get(&k), Some(&opts), &|_| 0, &[], &|k| k.to_string());
        let get = |c: char| od.iter().find(|o| o.c == c).map(|o| o.pct).unwrap_or(0);
        (st(&rd, BAIXO), get('R'), get('O'))
    };
    let (free, fr, fo) = pct(None);
    let (f2l, r, o) = pct(Some("F2L"));
    assert_eq!(free, "R"); assert_eq!(f2l, "XR");
    assert!(r < fr && o > fo, "free R{fr}/O{fo} -> F2L R{r}/O{o}");
    assert!(o > 0 && r > 0 && r + o <= 100);
}

/// a sticker too dark to read lists every colour, and the two letters shown are the two the photo likes best (the same
/// order as the percentages), not the first two of the alphabet of colours
#[test]
fn dark_sticker_letters_follow_the_costs() {
    let rd = read(&[(BAIXO, [20, 30, 15])], None);      // very dark green
    let o = rd.opts.get(&skey(BAIXO.0, BAIXO.1)).cloned().unwrap_or_default();
    let c = rd.costs[&skey(BAIXO.0, BAIXO.1)];
    let best = (0..6).min_by(|a, b| c[*a].partial_cmp(&c[*b]).unwrap()).unwrap();
    if rd.get(&skey(BAIXO.0, BAIXO.1)).is_none() && !o.is_empty() {
        assert_eq!(o.len(), 6);
        assert_eq!(o[0], "YWROGB".chars().nth(best).unwrap(), "{o:?} {c:?}");
    }
}
