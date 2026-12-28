//! Application layer: the whole state of the app, the messages that change it (update) and the view model.
//! The shell never decides anything: it sends Msg, draws the view model and runs the effects.

use crate::algtext::{central_slices, layout, name_triggers, AlgLayout, SeqItem};
use crate::cube::{apply_seq, apply_tok, inv_tok, parse_tok, scheme6, solved_state, start_state, State};
use crate::data::{Data, Diagram, Rules};
use crate::view::{diagram_vm, scene_stickers, Colours};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
const NORMS6_ALL: [crate::cube::V3; 6] = [[0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1], [1, 0, 0], [-1, 0, 0]];

#[derive(Deserialize, Debug, Clone)]
#[serde(tag = "t")]
pub enum Msg {
    /// saved preferences at start: method id, last tab, speed
    Restore { method: Option<String>, tab: Option<String>, speed: Option<f64>, main: Option<bool> },
    TabTap { stage: String },
    SettingsOpen,
    SettingsPick { i: usize },
    SettingsOk,
    /// where the shell keeps the settings: "conta" (the claude.ai account), "local" (this browser) or "nenhum"
    StorageKind { kind: String },
    /// the "only the main algorithms" box, before OK
    SettingsMain { on: bool },
    /// a group of the lists opens or closes
    GroupOpen { stage: String, group: i64, open: bool },
    /// the button of a stage's first group: open every group of the stage, or again close every one
    GroupsAll { stage: String },
    /// the button of the main group: only its algorithms count in this stage (or all of them again)
    StageMain { stage: String },
    /// the "do not execute cube turns" box, before OK
    SettingsNoRot { on: bool },
    SettingsOld { on: bool },
    SettingsTwoMoves { on: bool },
    RestoreTwoMoves { on: bool },
    RestoreOld { on: bool },
    /// the saved value of that box, when the app starts
    RestoreNoRot { on: bool },
    SettingsCancel,
    /// the back button of the camera and of the reading result: leaves the screen
    CloseCapture,
    /// a click on the card outside the picture (keyboard: key = true)
    CardClick { stage: String, i: usize, #[serde(default)] key: bool },
    /// a pointer gesture on the picture: zone where it started (up, back, front, left, right or null) and the movement
    CardGesture { stage: String, i: usize, zone: Option<String>, dx: f64, dy: f64 },
    CardColours { stage: String, i: usize },
    /// a button of a card: 0 = the algorithm of the method in use, k = the k-th of its alternatives (see `motor::method::all_alts`)
    CardAlg { stage: String, i: usize, k: usize },
    Play, Line, Rewind, Repeat, Restart,
    Speed { x: f64 },
    Seek { k: usize },
    /// a tap on the strip at the left / right edge of the cube's window
    Edge { right: bool },
    /// a tap on a move of the legend (its cell): go to the position after it
    SimGoto { cell: usize },
    SimColours,
    AnimDone { id: u64 },
    TimerDone { id: u64 },
    // free simulator
    FreeCircles,
    /// a click outside the cube's box: the colour circles go away
    FreeOutside,
    /// a tap on a colour circle (the sticker's key)
    FreeSticker { key: String },
    /// the colour chosen for a sticker (None: no colour)
    FreeColour { key: String, c: Option<String> },
    /// starting state: only the centres <-> the solved cube
    FreeFlip,
    /// a colour (or none) for all the selected stickers
    FreeColourPicked { c: Option<String> },
    FreeFind,
    FreeSolve,
    FreeAlgs,
    /// seed: a random number from the device
    FreeScramble { seed: f64 },
    // photo
    CamOpen,
    /// the shell got the live camera (or not)
    CamLive { ok: bool },
    /// the 640x640 picture was handed over (image ABI); rect: where the photo sits in it
    PhotoImage { rect: crate::photo::Rect },
    /// a tap on the reading's picture (fractions of the shown picture)
    ReadingTap { x: f64, y: f64 },
    ReadingColour { c: String },
    OddsOpen { c: String },
    /// a button of a case's row (same numbering as `CardAlg`)
    ReadingChoose { i: usize, k: usize },
    /// the picture of a row; `step`: its place, when the photo is answered look by look
    ReadingOpen { i: usize, step: Option<usize> },
    ReadingToSimulator,
    /// open the chain of main algorithms in the simulator
    ReadingChain,
    /// the back button of a simulator screen: to the screen that opened it, as it was
    SimBack,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step { Fwd(usize), Back(usize), StepFwd(usize), StepBack(usize), AutoTurn, Scramble(usize),
    /// going to a tapped move: (move being played / undone, moves executed at the end)
    JumpFwd(usize, usize), JumpBack(usize, usize) }
/// the speed of the way to a tapped move, whatever the speed chosen
const JUMP_SPEED: f64 = 4.0;
#[derive(Clone, Copy, Debug, PartialEq)]
enum After { RunFrom, BackFrom, AutoTurn }

#[derive(Clone, Debug)]
pub struct Seg { pub title: String, pub gold: bool, pub layout: AlgLayout }

/// a simulator put aside while the camera / the reading is on the screen: the back button brings it back as it was
pub struct Parked { sim: Sim, free_on: bool, free_state: State, free_circles: bool, free_pick: Vec<String>, tab: Option<String>, ret: Option<Box<(ReadingUi, Option<String>, Option<PhotoCfg>)>> }

#[derive(Clone, Debug)]
pub struct Sim {
    pub title: String,
    pub stage: Option<String>,
    pub tokens: Vec<String>,
    pub seq: Vec<SeqItem>,
    /// with the cube turns not played: for each move (and the end), where the arrow of the front goes (see `mute_rots`)
    pub frames: Vec<crate::cube::Mat>,
    pub segs: Vec<Seg>,
    pub states: Vec<State>,
    pub k: usize,
    pub playing: bool,
    pub rev: bool,
    pub dir_rev: bool,
    pub finished: bool,
    pub last_line: Option<usize>,
    stop_line: Option<usize>,
    pub vk: usize,
    /// what the 3D shows when no move is animated
    shown: State,
    arrow: f64,
    anim: Option<(u64, Step)>,
    timer: Option<(u64, After)>,
    back_d: usize,
    /// the move (step, from 1) last started: it stays lit when it ends, until the sim is moved some other way
    hl: Option<usize>,
}

#[derive(Clone, Copy, Debug, Default)]
struct CardState { si: usize, turns: usize, /** the button the card shows and opens (0 / None: the method in use's own algorithm) */ alt: Option<usize> }

pub struct App {
    pub data: Data,
    pub colours: Colours,
    pub scheme: [char; 6],
    pub method: usize,
    pub rules: Rules,
    pub tab: Option<String>,
    cards: HashMap<(String, usize), CardState>,
    settings: Option<usize>,
    settings_main: bool,
    settings_rot: bool,
    settings_old: bool,
    settings_two: bool,
    /// show the central slices as the two moves of the data (setting, off by default)
    two_moves: bool,
    old_mask: bool,
    no_rot: bool,
    storage: String,
    /// only the main cases (field p) in every stage that marks some: lists, photo, simulator, Algs
    pub main_only: bool,
    /// stages where only the main group counts, set by the button in the group's title (it follows the option in the
    /// settings whenever that changes, and the other way round it never touches the option)
    stage_main: HashMap<String, bool>,
    /// open (true) or closed groups of the lists, by stage and group; the first group is open until said otherwise
    groups_open: HashMap<(String, i64), bool>,
    /// the last use of that button per stage: true = all opened, false = all closed (absent: not used)
    groups_all: HashMap<String, bool>,
    pub sim: Option<Sim>,
    pub free_on: bool,
    pub free_state: State,
    pub speed: f64,
    pub line_mode: bool,
    toast: Option<(String, u64)>,
    next_id: u64,
    lists_rev: u64,
    sent_lists_rev: u64,
    scene_rev: u64,
    palette_rev: u64,
    card_patches: Vec<(String, usize)>,
    effects: Vec<Value>,
    texts_sent: bool,
    pub free_circles: bool,
    /// selected stickers (several can be selected; a colour goes to all of them)
    pub free_pick: Vec<String>,
    /// the colour whose percentage criteria are open under the colour buttons (for those selected stickers)
    odds_open: Option<(Vec<String>, char)>,
    parked: Option<Box<Parked>>,
    pub algs_on: bool,
    scramble: Option<Vec<String>>,
    solve_timer: Option<u64>,
    pub image: Option<crate::photo::Img>,
    pub cam: Option<Cam>,
    pub reading: Option<ReadingUi>,
    /// the colours (or "no colour") the user gave to stickers of the photo in use: every new reading of it keeps them
    chosen: Vec<(String, Option<char>)>,
    photo_cfg: Option<PhotoCfg>,
    /// the photo reading (with its tab and photo view) a simulator was opened from
    ret: Option<Box<(ReadingUi, Option<String>, Option<PhotoCfg>)>>,
    /// the stage that was selected when the free simulator was opened by un-selecting it: back selects it again
    free_prev_tab: Option<String>,
    /// what the simulator about to open has to agree with: the colours read, the variation of the side colours, and whether
    /// the cube is already held as the case's picture (a step of the answer by looks) instead of as the photo shows it
    sim_photo: Option<(crate::motor::reading::Reading, usize, bool)>,
    cand_cache: std::cell::RefCell<Option<(String, HashMap<String, Vec<char>>)>>,
}

#[derive(Clone, Debug)]
pub struct Cam { pub mode: &'static str, pub note: String, pub fail: bool, pub rect: crate::photo::Rect, pub work: Option<u64>, pub camera: Option<[f64; 12]>, pub stage: Option<String> }

#[derive(Clone, Debug)]
pub struct ReadingUi {
    pub stage: Option<String>,
    pub rd: crate::motor::reading::Reading,
    /// `rd` and, where the stage compares them, the hidden stickers the rest of the cube tells: what a case is laid over
    pub told: crate::motor::reading::Reading,
    pub matches: Vec<crate::motor::reading::Match>,
    pub error: Option<String>,
    pub free: bool,
    /// the photographed cube (completed) and the main algorithms that solve the stage from it
    /// with the pair's name when it is an F2L pair in sight
    pub chain: Option<(crate::cube::State, Vec<crate::motor::method::MSeg>, Option<String>)>,
    /// per case of the list: the button whose algorithm the row's picture opens (0 / absent: the method in use's own)
    pub alt: HashMap<usize, usize>,
    pub pick: Vec<String>,
    pub phase: &'static str,
    pub timer: Option<u64>,
    pub crop: Option<(f64, f64, f64)>,
    pub rect: crate::photo::Rect,
    pub camera: [f64; 12],
}

#[derive(Clone, Debug)]
struct PhotoCfg { stage: String, rd: crate::motor::reading::Reading, pv: usize, idx: usize }

/// a step of an answer by looks: its card, the cube when its algorithm starts (the turns before it already made) and the turns
/// listed before it (and, in the last step, after it)
struct SeqStep { i: usize, cube: State, before: String, after: String }

#[derive(Clone, Copy, Debug, PartialEq)]
enum View { Plain(usize), Photo }

/// background of a circle in doubt (lighter than the black of a conflict, so the two are never mistaken)
const DOUBT_FILL: &str = "#6b7280";

impl App {
    pub fn new(data_json: &str) -> Result<App, String> {
        let data = Data::parse(data_json)?;
        let method = data.default_method();
        let rules = Rules::for_method(&data, &data.methods[method]);
        let scheme = scheme6(&data);
        let colours = Colours::new(&data);
        let first = data.methods[method].stages.first().map(|s| s.name.clone());
        Ok(App {
            colours, scheme, method, rules, tab: first, cards: HashMap::new(), settings: None, sim: None, free_on: false,
            free_state: solved_state(&scheme), speed: 1.0, line_mode: true, toast: None, next_id: 1,
            lists_rev: 1, sent_lists_rev: 0, scene_rev: 1, palette_rev: 1, card_patches: vec![], effects: vec![], texts_sent: false, data,
            free_circles: false, free_pick: vec![], odds_open: None, parked: None, algs_on: true, scramble: None, solve_timer: None,
            image: None, cam: None, reading: None, chosen: vec![], photo_cfg: None, ret: None, free_prev_tab: None, sim_photo: None, cand_cache: std::cell::RefCell::new(None), settings_main: false, main_only: false, stage_main: HashMap::new(), groups_open: HashMap::new(), groups_all: HashMap::new(), settings_rot: false, no_rot: false, settings_old: false, old_mask: false, settings_two: false, two_moves: false, storage: String::new(),
        })
    }

    fn id(&mut self) -> u64 { self.next_id += 1; self.next_id }
    fn eff(&mut self, e: Value) { self.effects.push(e); }
    pub fn tx(&self, k: &str) -> String { self.data.tx(k, &[]) }
    fn stage_names(&self) -> Vec<String> { self.data.methods[self.method].stages.iter().map(|s| s.name.clone()).collect() }
    fn stage(&self, name: &str) -> Option<&crate::data::Stage> { self.data.methods[self.method].stages.iter().find(|s| s.name == name) }

    pub fn dispatch_json(&mut self, msg: &str) -> String {
        match serde_json::from_str::<Msg>(msg) {
            Ok(m) => { self.update(m); self.response() }
            Err(e) => json!({ "error": e.to_string() }).to_string(),
        }
    }

    pub fn update(&mut self, m: Msg) {
        match m {
            Msg::Restore { method, tab, speed, main } => {
                if let Some(on) = main { if on != self.main_only { self.main_only = on; self.stage_main.clear(); self.cards.clear(); self.lists_rev += 1; } }
                if let Some(id) = method { if let Some(i) = self.data.methods.iter().position(|x| x.id == id) { self.apply_method(i); } }
                if let Some(x) = speed { if [0.5, 1.0, 2.0].contains(&x) { self.speed = x; } }
                if let Some(t) = tab { if self.stage_names().contains(&t) && Some(&t) != self.tab.as_ref() { self.select_tab(&t); } }
            }
            Msg::TabTap { stage } => self.tab_tap(&stage),
            Msg::SettingsOpen => {
                if self.settings.is_some() { self.settings = None; return; }
                if let Some(s) = &mut self.sim { s.playing = false; }     // the screen below waits as it is
                self.toast = None;
                self.settings = Some(self.method);
                self.settings_main = self.main_only;
                self.settings_rot = self.no_rot;
                self.settings_old = self.old_mask;
                self.settings_two = self.two_moves;
            }
            Msg::SettingsPick { i } => { if self.settings.is_some() && i < self.data.methods.len() { self.settings = Some(i); } }
            Msg::StorageKind { kind } => { self.storage = kind; }   // only "nenhum" is told (the browser keeps nothing)
            Msg::SettingsMain { on } => { if self.settings.is_some() { self.settings_main = on; } }
            Msg::GroupOpen { stage, group, open } => { self.groups_open.insert((stage, group), open); self.lists_rev += 1; }
            Msg::GroupsAll { stage } => {
                let on = !self.groups_all.get(&stage).copied().unwrap_or(false);
                self.groups_open.retain(|k, _| k.0 != stage);                  // what was opened or closed by hand gives way
                self.groups_all.insert(stage, on);
                self.lists_rev += 1;
            }
            Msg::StageMain { stage } => { let on = !self.stage_main(&stage); self.stage_main.insert(stage, on); self.lists_rev += 1; }
            Msg::SettingsNoRot { on } => { if self.settings.is_some() { self.settings_rot = on; } }
            Msg::SettingsOld { on } => { if self.settings.is_some() { self.settings_old = on; } }
            Msg::RestoreOld { on } => { self.old_mask = on; self.settings_old = on; }
            Msg::RestoreNoRot { on } => { self.no_rot = on; self.settings_rot = on; }
            Msg::SettingsTwoMoves { on } => { if self.settings.is_some() { self.settings_two = on; } }
            Msg::RestoreTwoMoves { on } => { self.two_moves = on; self.settings_two = on; self.lists_rev += 1; }
            Msg::SettingsCancel => self.settings = None,
            Msg::SettingsOk => {
                if let Some(i) = self.settings.take() {
                    let main_changed = self.settings_main != self.main_only;
                    if main_changed {
                        self.main_only = self.settings_main;
                        self.stage_main.clear();
                        self.cards.clear(); self.lists_rev += 1;
                        self.eff(json!({ "e": "Save", "store": "local", "key": "cubo-principais", "value": if self.main_only { "1" } else { "0" } }));
                    }
                    if self.settings_old != self.old_mask {
                        self.old_mask = self.settings_old;
                        self.eff(json!({ "e": "Save", "store": "local", "key": "cubo-m208", "value": if self.old_mask { "1" } else { "0" } }));
                    }
                    if self.settings_rot != self.no_rot {
                        self.no_rot = self.settings_rot;
                        self.eff(json!({ "e": "Save", "store": "local", "key": "cubo-semgiros", "value": if self.no_rot { "1" } else { "0" } }));
                    }
                    if self.settings_two != self.two_moves {
                        self.two_moves = self.settings_two;
                        self.lists_rev += 1;
                        self.eff(json!({ "e": "Save", "store": "local", "key": "cubo-2mov", "value": if self.two_moves { "1" } else { "0" } }));
                    }
                    // only a change of the lists changes what is below; otherwise the screen comes back exactly as it was
                    if main_changed || i != self.method {
                        self.toast = None;
                        let method_changed = i != self.method;
                        // a case simulator belongs to the old lists: it closes (back to the reading it came from, if any)
                        if self.parked.as_ref().map(|p| !p.free_on).unwrap_or(false) { self.parked = None; }   // a case of the old lists goes
                        let case_sim = self.sim.is_some() && !self.free_on;
                        let back = if case_sim { self.ret.take() } else { None };
                        if case_sim { self.close_sim(); }
                        if let Some(b) = back { let (mut r, _, _) = *b; r.phase = "done"; self.reading = Some(r); }
                        let keep_screen = self.cam.is_some() || self.reading.is_some() || self.free_on;
                        if keep_screen {
                            // the screen that opened the settings comes back; only its stage buttons follow the new lists
                            self.photo_cfg = None;
                            let rd = self.reading.clone();
                            let was_free = self.free_on;
                            self.apply_method(i);
                            let first = self.stage_names().first().cloned();
                            if was_free { self.free_prev_tab = first.clone(); self.tab = None; }
                            else if method_changed || self.tab.as_ref().map(|t| !self.stage_names().contains(t)).unwrap_or(false) {
                                self.tab = first.clone();
                                if let Some(k) = &first { self.eff(json!({ "e": "Save", "store": "local", "key": "cubo-tab", "value": k })); }
                            }
                            if let Some(r) = rd { let st = self.tab.clone(); self.reread(st, &r); }
                        } else {
                            // new lists: the list screen again
                            self.reading = None; self.photo_cfg = None; self.ret = None;
                            self.apply_method(i);
                        }
                    }
                }
            }
            Msg::CloseCapture => {
                if self.reading.is_some() { self.reading = None; }
                else if self.cam.is_some() { self.cam = None; self.eff(json!({ "e": "CameraStop" })); }
                if self.cam.is_none() && self.reading.is_none() && !self.unpark() {
                    if self.tab.is_none() && self.sim.is_none() { self.open_free(); }   // no stage: the free simulator is what the screen shows
                }
            }
            Msg::SimBack => self.sim_back(),
            Msg::CardClick { stage, i, key } => {
                if !key && self.rules.has(Some(&stage), "abrir-pela-face-de-cima") { return; }   // only a click on the top face opens
                self.open_case(&stage, i);
            }
            Msg::CardGesture { stage, i, zone, dx, dy } => {
                let big = dx.abs().max(dy.abs()) >= 24.0;
                if !big {
                    if !self.rules.has(Some(&stage), "abrir-pela-face-de-cima") || zone.as_deref() == Some("up") { self.open_case(&stage, i); }
                    return;
                }
                if !self.rules.has(Some(&stage), "girar-u-na-figura") { return; }
                // a swipe on a side face drags its stickers: back moves right = U, right moves down = U, front moves left = U, left moves up = U
                let h = dx.abs() >= dy.abs();
                let s = match zone.as_deref() {
                    Some("back") if h => if dx > 0.0 { 1 } else { -1 },
                    Some("front") if h => if dx < 0.0 { 1 } else { -1 },
                    Some("right") if !h => if dy > 0.0 { 1 } else { -1 },
                    Some("left") if !h => if dy < 0.0 { 1 } else { -1 },
                    _ => 0,
                };
                if s == 0 { return; }
                let c = self.cards.entry((stage.clone(), i)).or_default();
                c.turns = (c.turns + if s > 0 { 1 } else { 3 }) % 4;
                self.card_patches.push((stage, i));
            }
            Msg::CardAlg { stage, i, k } => {
                self.cards.entry((stage, i)).or_default().alt = Some(k);
                self.lists_rev += 1;
            }
            Msg::CardColours { stage, i } => {
                let n = self.card_views(&stage).len();
                let c = self.cards.entry((stage.clone(), i)).or_default();
                c.si = (c.si + 1) % n;
                self.card_patches.push((stage, i));
            }
            Msg::Play => {
                let Some(s) = &mut self.sim else { return };
                if s.playing && !s.rev { s.playing = false; return; }
                self.run();
            }
            Msg::Line => { self.line_mode = !self.line_mode; }
            Msg::Rewind => {
                let Some(s) = &mut self.sim else { return };
                if s.playing && s.rev { s.playing = false; return; }
                self.run_back();
            }
            Msg::Repeat => {
                if self.sim.is_none() { return; }
                self.stop_all();
                let line_mode = self.line_mode;
                let s = self.sim.as_mut().unwrap();
                if s.tokens.is_empty() { return; }
                if line_mode {
                    let ln = s.last_line.unwrap_or_else(|| s.seq[s.k - 1].line);
                    let first = s.seq.iter().position(|q| q.line == ln).unwrap_or(0) + 1;
                    s.finished = false; s.k = first; s.hl = None;
                    let st = s.states[first - 1].clone(); self.show(st);
                } else {
                    s.finished = false; s.k = 1; s.hl = None;
                    let st = s.states[0].clone(); self.show(st);
                }
                // back at the starting point the replay waits half a second before the first move
                let s = self.sim.as_mut().unwrap();
                s.dir_rev = false; s.playing = true; s.rev = false;
                let line = s.seq[s.k - 1].line; s.stop_line = Some(line); s.last_line = Some(line);
                self.timer(500.0, After::RunFrom);
            }
            Msg::Restart => {
                if self.sim.is_none() { return; }
                self.stop_all();
                let s = self.sim.as_mut().unwrap();
                s.finished = false; s.rev = false; s.last_line = None; s.k = 1; s.dir_rev = false; s.hl = None;
                let st = s.states[0].clone(); self.show(st);
            }
            Msg::Seek { k } => {
                if self.sim.is_none() { return; }
                self.stop_all();
                let s = self.sim.as_mut().unwrap();
                // k = moves executed (0..n); the slider shows the step reached, not the next one
                let n = s.tokens.len();
                let e = k.min(n);
                s.rev = false; s.last_line = None; s.dir_rev = false; s.hl = None;
                if n > 0 && e == n { s.finished = true; s.k = n; } else { s.finished = false; s.k = e + 1; }
                let st = s.states[e].clone(); self.show(st);
            }
            Msg::Speed { x } => {
                if [0.5, 1.0, 2.0].contains(&x) {
                    self.speed = x;
                    self.eff(json!({ "e": "Save", "store": "local", "key": "cubo-speed", "value": x.to_string() }));
                }
            }
            Msg::Edge { right } => {
                if !self.rules.has(None, "simulador-toque-lateral-passo") { return; }
                self.step_one(right);
            }
            Msg::SimGoto { cell } => {
                if !self.rules.has(None, "simulador-toque-no-passo") { return; }
                self.jump_to(cell);
            }
            Msg::SimColours => { if let Some(s) = &mut self.sim { s.vk = (s.vk + 1) % 4; self.palette_rev += 1; } }
            Msg::AnimDone { id } => self.anim_done(id),
            Msg::TimerDone { id } => self.timer_done(id),
            Msg::FreeCircles => {
                if !self.free_on || self.scramble.is_some() { return; }
                self.free_here();
                self.free_circles = !self.free_circles; self.free_pick.clear();
            }
            Msg::FreeOutside => { if self.free_on && self.free_circles { self.free_circles = false; self.free_pick.clear(); } }
            Msg::FreeSticker { key } => {
                if self.scramble.is_some() || self.solve_timer.is_some() { return; }
                if !self.free_on && self.sim.is_none() { return; }
                if self.sim.as_ref().map(|s| s.playing || s.anim.is_some() || s.timer.is_some()).unwrap_or(true) { return; }   // the cube is busy
                if !self.free_on {                              // a case's simulator becomes the free one, with the cube as it is now
                    let s = self.sim.as_mut().unwrap();
                    let st = s.shown.clone();
                    s.tokens.clear(); s.seq.clear(); s.frames.clear(); s.segs.clear(); s.states = vec![st.clone()]; s.k = 1; s.hl = None; s.finished = false; s.playing = false; s.rev = false; s.dir_rev = false; s.last_line = None; s.stop_line = None; s.stage = None;
                    self.free_state = st; self.free_on = true;
                }
                self.free_here();                               // a tap with a solution listed leaves it (like the old '?')
                self.free_circles = true;                       // a tap on a sticker's place brings the circles up
                // a tap adds the sticker to the selection; a tap on a selected one takes it out
                match self.free_pick.iter().position(|k| *k == key) { Some(i) => { self.free_pick.remove(i); } None => self.free_pick.push(key) }
            }
            Msg::FreeColour { key, c } => {
                if !self.free_on || self.has_solution() { return; }
                let l = c.and_then(|x| x.chars().next()).unwrap_or('g');
                if l != 'g' && !self.pick_options(&key).contains(&l) { return; }       // only colours that break no rule
                self.free_state = self.free_state.iter().map(|s| if crate::cube::skey(s.p, s.n) == key { crate::cube::Sticker { c: l, ..*s } } else { *s }).collect();
                self.free_pick.clear(); self.free_circles = false;
                let st = self.free_state.clone(); self.show(st);
                if let Some(s) = &mut self.sim { s.states = vec![self.free_state.clone()]; }
            }
            Msg::FreeColourPicked { c } => {
                if !self.free_on || self.has_solution() || self.free_pick.is_empty() { return; }
                let l = c.and_then(|x| x.chars().next()).unwrap_or('g');
                let keys = self.free_pick.clone();
                if l != 'g' && !self.pick_options_many(&keys).contains(&l) { return; }   // only colours legal on all of them
                self.free_state = self.free_state.iter().map(|s| if keys.contains(&crate::cube::skey(s.p, s.n)) { crate::cube::Sticker { c: l, ..*s } } else { *s }).collect();
                self.free_pick.clear(); self.free_circles = false;
                let st = self.free_state.clone(); self.show(st);
                if let Some(s) = &mut self.sim { s.states = vec![self.free_state.clone()]; }
            }
            Msg::FreeFlip => {
                if !self.free_on || self.scramble.is_some() || self.solve_timer.is_some() || !self.rules.has(None, "simulador-livre-alternar-inicio") { return; }
                // the solved cube goes to only the centres; anything else (empty, half painted) goes to the solved cube
                let solved = solved_state(&self.scheme);
                let st: Vec<crate::cube::Sticker> = if self.free_state == solved {
                    solved.iter().map(|s| if crate::cube::is_centre(s) { *s } else { crate::cube::Sticker { c: 'g', ..*s } }).collect()
                } else { solved };
                let circles = self.free_circles; let algs = self.algs_on;
                self.stop_all();
                self.open_free();                      // drops any solution shown and the selection
                self.effects.retain(|e| e["e"] != "ResetView");   // the view stays where the user turned it
                self.free_circles = circles; self.algs_on = algs;
                self.free_state = st.clone();
                if let Some(s) = &mut self.sim { s.states = vec![st.clone()]; }
                self.show(st);
            }
            Msg::FreeFind => { if self.free_on && self.scramble.is_none() { self.free_here(); self.free_find(); } }
            Msg::FreeSolve => {
                if !self.free_on || self.scramble.is_some() { return; }
                self.free_here();
                self.set_toast(self.tx("calculando"), false);
                let id = self.id(); self.solve_timer = Some(id);
                self.eff(json!({ "e": "Timer", "id": id, "ms": 40 }));     // the toast shows before the search runs
            }
            Msg::FreeAlgs => { if self.free_on { self.algs_on = !self.algs_on; } }
            Msg::FreeScramble { seed } => self.free_scramble(seed),
            Msg::CamOpen => self.cam_open(),
            Msg::CamLive { ok } => { if let Some(c) = &mut self.cam { if ok && c.mode == "pick" { c.mode = "live"; c.note = self.data.tx("camera_nota", &[]); } } }
            Msg::PhotoImage { rect } => {
                if self.image.is_none() { return; }
                let Some(c) = &mut self.cam else { return };
                c.rect = rect; c.mode = "align"; c.camera = None; c.fail = false;
                self.eff(json!({ "e": "CameraStop" }));
                // "analysing" is drawn first; the work runs when the short timer returns
                let id = self.id(); let t = self.tx("analisando");
                let c = self.cam.as_mut().unwrap(); c.note = t; c.work = Some(id);
                self.eff(json!({ "e": "Timer", "id": id, "ms": 30 }));
            }
            Msg::ReadingTap { x, y } => {
                let Some(r) = &self.reading else { return };
                let (pos, _) = self.reading_geometry(r);
                let mut best: Option<(String, f64)> = None;
                for (k, q) in pos { let d = (q[0] - x).hypot(q[1] - y); if best.as_ref().map(|b| d < b.1).unwrap_or(true) { best = Some((k, d)); } }
                if let Some((k, d)) = best { if d < 0.05 { let r = self.reading.as_mut().unwrap(); match r.pick.iter().position(|x| *x == k) { Some(i) => { r.pick.remove(i); } None => r.pick.push(k) } } }
            }
            Msg::OddsOpen { c } => {
                let Some(l) = c.chars().next() else { return };
                let keys = if self.reading.is_some() { self.reading.as_ref().unwrap().pick.clone() } else { self.free_pick.clone() };
                if keys.is_empty() { return; }
                self.odds_open = if self.odds_open == Some((keys.clone(), l)) { None } else { Some((keys, l)) };
            }
            Msg::ReadingColour { c } => {
                let Some(r) = self.reading.clone() else { return };
                if r.pick.is_empty() { return; }
                let keys = r.pick.clone();
                let l = c.chars().next();                                               // none: the stickers go back to unknown
                if let Some(l) = l {
                    if keys.iter().all(|k| r.rd.get(k) == Some(l)) { self.reading.as_mut().unwrap().pick.clear(); return; }
                    if !self.reading_options_many(&r, &keys).contains(&l) { return; }       // only colours legal on all of them
                }
                self.chosen.retain(|x| !keys.contains(&x.0));
                self.chosen.extend(keys.iter().map(|k| (k.clone(), l)));
                let rd = self.with_chosen(r.stage.as_deref(), r.rd.clone());
                let mut nr = self.reading_for(r.stage.clone(), rd, r.rect, r.camera, r.crop, false);
                nr.timer = None; nr.phase = "done";
                self.reading = Some(nr);
            }
            Msg::ReadingChoose { i, k } => { if let Some(r) = &mut self.reading { r.alt.insert(i, k); } }
            Msg::ReadingOpen { i, step } => {
                let Some(r) = self.reading.take() else { return };
                let Some(stage) = r.stage.clone() else { self.reading = Some(r); return };
                let back = (r.clone(), self.tab.clone(), self.photo_cfg.clone());
                let pv = crate::motor::reading::photo_var(&r.rd, &crate::motor::reading::Scheme { s: self.scheme });
                self.photo_cfg = Some(PhotoCfg { stage: stage.clone(), rd: r.told.clone(), pv, idx: i });
                self.lists_rev += 1;
                self.select_tab(&stage);
                self.eff(json!({ "e": "ScrollCard", "stage": stage, "i": i }));
                // a step of an answer by looks opens as its picture shows it (the cube at that moment), not as the photo
                let sch = crate::motor::reading::Scheme { s: self.scheme };
                let own = crate::motor::reading::StageRules { rules: &self.rules, stage: Some(&stage) }.looks_colours();
                let at = step.filter(|_| own).and_then(|k| self.look_steps(&r).into_iter().nth(k)).filter(|s| s.i == i);
                let now = at.and_then(|s| {
                    let c = self.stage(&stage)?.card(i)?;
                    let (_, map4) = crate::motor::reading::step_view(c, &s.cube, &sch)?;
                    Some(crate::motor::reading::picture_reading(&self.with_sides(&c.d, &map4), &s.cube))
                });
                self.sim_photo = Some(match now { Some(rd) => (rd, pv, true), None => (r.told.clone(), pv, false) });
                self.open_case_with(&stage, i, r.alt.get(&i).copied());
                self.sim_photo = None;
                self.ret = Some(Box::new(back));
            }
            Msg::ReadingChain => {
                let Some(r) = self.reading.take() else { return };
                let Some((st, segs, _)) = r.chain.clone() else { self.reading = Some(r); return };
                let back = (r, self.tab.clone(), self.photo_cfg.clone());
                self.open_free();
                self.ret = Some(Box::new(back));
                self.free_state = st.clone();
                if let Some(s) = &mut self.sim { s.states = vec![st.clone()]; }
                { let adj = self.tx("ajustes"); self.start_solution(crate::motor::method::with_adjusts(segs, &adj)); }
            }
            Msg::ReadingToSimulator => {
                let Some(r) = self.reading.take() else { return };
                let (st, _) = crate::motor::reading::free_from_reading(&r.rd, &crate::motor::reading::Scheme { s: self.scheme });
                let back = (r, self.tab.clone(), self.photo_cfg.clone());
                self.open_free();
                self.ret = Some(Box::new(back));
                self.free_state = st.clone();
                if let Some(s) = &mut self.sim { s.states = vec![st.clone()]; }
                self.show(st);
            }
        }
    }

    // ---------- navigation ----------
    fn apply_method(&mut self, i: usize) {
        self.method = i;
        self.rules = Rules::for_method(&self.data, &self.data.methods[i]);
        self.cards.clear();
        self.lists_rev += 1;
        let names = self.stage_names();
        if !self.free_on {
            let keep = self.tab.as_ref().map(|t| names.contains(t)).unwrap_or(false);
            if !keep { self.tab = names.first().cloned(); }
        }
        let id = self.data.methods[i].id.clone();
        self.eff(json!({ "e": "Save", "store": "local", "key": "cubo-conjunto", "value": id }));   // kept between sessions
    }

    fn tab_tap(&mut self, k: &str) {
        if self.cam.is_some() && self.reading.is_none() && self.settings.is_none() {
            // before a photo is loaded the stage buttons only tell which stage the reading will take into account (or none)
            if !self.stage_names().iter().any(|s| s == k) { return; }
            if Some(k) == self.tab.as_deref() && self.rules.has(None, "aba-desselecionar-ao-tocar-de-novo") { self.tab = None; }
            else { self.tab = Some(k.to_string()); self.eff(json!({ "e": "Save", "store": "local", "key": "cubo-tab", "value": k })); }
            return;
        }
        if self.rules.has(None, "aba-desselecionar-ao-tocar-de-novo") && Some(k) == self.tab.as_deref() && !self.free_on && self.sim.is_none() && self.settings.is_none() {
            // a photo being read (or the camera) goes on with no stage: the same photo is read again without the stage's rules
            let rd = self.reading.take(); let cam_was = self.cam.is_some();
            self.open_free();
            if let Some(r) = rd { self.reread(None, &r); } else if cam_was { self.cam_open(); }
            return;
        }
        let rd = self.reading.clone();
        self.select_tab(k);
        if let Some(r) = rd { if self.photo_on(k) { self.reread(Some(k.to_string()), &r); } }
    }
    fn reread(&mut self, stage: Option<String>, r: &ReadingUi) {
        let sr = crate::motor::reading::StageRules { rules: &self.rules, stage: stage.as_deref() };
        let rd = match &self.image { Some(img) => crate::motor::reading::sample_grid(img, &r.camera, &r.rect, &sr, &crate::motor::reading::Scheme { s: self.scheme }), None => r.rd.clone() };
        let rd = self.with_chosen(stage.as_deref(), rd);
        let mut nr = self.reading_for(stage, rd, r.rect, r.camera, r.crop, false);
        nr.phase = "done";
        self.reading = Some(nr);
    }

    /// a reading with the user's colours over what the photo says, in the order they were given
    fn with_chosen(&self, stage: Option<&str>, mut rd: crate::motor::reading::Reading) -> crate::motor::reading::Reading {
        let sr = crate::motor::reading::StageRules { rules: &self.rules, stage };
        let sch = crate::motor::reading::Scheme { s: self.scheme };
        for (k, l) in &self.chosen {
            match l {
                Some(l) => rd = crate::motor::reading::set_colour(&rd, k, *l, &sr, &sch),
                None => { rd.grid.insert(k.clone(), None); rd.viol.remove(k); rd.opts.remove(k); }
            }
        }
        rd
    }

    fn select_tab(&mut self, k: &str) {
        if !self.stage_names().iter().any(|s| s == k) { return; }
        if self.sim.is_some() { self.close_sim(); }
        self.settings = None; self.cam = None; self.reading = None; self.parked = None;
        self.eff(json!({ "e": "CameraStop" }));
        self.tab = Some(k.to_string());
        self.eff(json!({ "e": "Save", "store": "local", "key": "cubo-tab", "value": k }));
    }

    /// the back button: the photo reading the simulator came from comes back exactly as it was (its tab and photo
    /// view too); otherwise the screen under the simulator is just uncovered
    fn sim_back(&mut self) {
        let back = self.ret.take();
        let was_free = self.free_on;
        self.close_sim();
        if back.is_none() && was_free && self.tab.is_none() {
            let prev = self.free_prev_tab.take().filter(|k| self.stage_names().iter().any(|s| s == k)).or_else(|| self.stage_names().first().cloned());
            if let Some(k) = prev { self.select_tab(&k); self.lists_rev += 1; }
        }
        if let Some(b) = back {
            let (mut r, tab, cfg) = *b;
            r.phase = "done";
            self.reading = Some(r);
            if tab != self.tab { self.tab = tab; }
            self.photo_cfg = cfg;
            self.lists_rev += 1;
        }
    }
    fn close_sim(&mut self) {
        self.ret = None;
        if self.sim.is_some() { self.stop_all(); }
        self.sim = None;
        self.free_on = false;
        self.free_circles = false; self.free_pick.clear(); self.scramble = None; self.solve_timer = None;
    }

    fn open_free(&mut self) {
        self.settings = None; self.toast = None; self.cam = None; self.reading = None;
        self.free_on = true; self.free_circles = false; self.free_pick.clear(); self.scramble = None;
        if self.tab.is_some() { self.free_prev_tab = self.tab.clone(); }
        self.tab = None;
        let st = solved_state(&self.scheme);
        self.free_state = if self.rules.has(None, "simulador-livre-so-centros") {
            st.iter().map(|s| if crate::cube::is_centre(s) { *s } else { crate::cube::Sticker { c: 'g', ..*s } }).collect()
        } else { st };
        let shown = self.free_state.clone();
        self.sim = Some(Sim { title: self.tx("simulador_titulo"), stage: None, tokens: vec![], seq: vec![], frames: vec![], segs: vec![], states: vec![shown.clone()],
            k: 1, playing: false, rev: false, dir_rev: false, finished: false, last_line: None, stop_line: None, vk: 0, shown, arrow: 0.0,
            anim: None, timer: None, back_d: 0, hl: None });
        self.scene_rev += 1; self.palette_rev += 1;
        self.eff(json!({ "e": "ResetView" }));
    }

    // ---------- list cards ----------
    /// the views of a card: the four plain colour variations (the photographed cube's view comes first when there is one — stage 6)
    fn card_views(&self, stage: &str) -> Vec<View> {
        let mut v = vec![];
        if self.photo_cfg.as_ref().map(|p| p.stage == stage).unwrap_or(false) { v.push(View::Photo); }
        v.extend((0..4).map(View::Plain));
        v
    }
    /// the colour variation a view gives to the simulator (the photographed cube's when it is the photo view)
    fn view_vk(&self, v: View) -> usize { match v { View::Plain(k) => k, View::Photo => self.photo_cfg.as_ref().map(|p| p.pv).unwrap_or(0) } }

    /// a flat picture with its side colours (F R B L) changed to the letters of a view (`best_view`)
    fn with_sides(&self, d: &Diagram, map4: &[char; 4]) -> Diagram {
        let Diagram::Flat(f) = d else { return d.clone() };
        let sides = [self.scheme[2], self.scheme[4], self.scheme[3], self.scheme[5]];
        let m = |v: &String| { let ch = v.chars().next().unwrap_or('g'); match sides.iter().position(|x| *x == ch) { Some(q) => map4[q].to_string(), None => v.clone() } };
        Diagram::Flat(crate::data::Flat { up: f.up.iter().map(|r| r.iter().map(m).collect()).collect(), back: f.back.iter().map(m).collect(), front: f.front.iter().map(m).collect(), left: f.left.iter().map(m).collect(), right: f.right.iter().map(m).collect() })
    }

    /// a card's picture with the stickers the cube must match marked (drawn only on the card of the main group)
    fn marked(&self, stage: &str, c: &crate::data::Case, mut fig: Value, turns: usize) -> Value {
        if let Some(m) = c.obs.as_ref().filter(|_| self.rules.has(Some(stage), "lista-marcar-o-que-observar")) { crate::view::mark_cells(&mut fig, m, turns); }
        fig
    }

    /// the small picture beside an algorithm of the reading. Ring (list) and hatching (here) are masks laid over the
    /// case's picture, never part of it, and only in the Two Looks context: here, a stage using only its main cases
    fn thumb(&self, stage: &str, c: &crate::data::Case, mut fig: Value, turns: usize, vk: usize) -> Value {
        let on = crate::motor::reading::StageRules { rules: &self.rules, stage: Some(stage) }.thumb_hatched() && self.stage_main(stage);
        if let Some(m) = c.obs.as_ref().filter(|_| on) { crate::view::hatch_cells(&mut fig, m, turns, &self.colours.var("g", vk)); }
        fig
    }

    fn card_vm(&self, stage: &str, i: usize) -> Value {
        let st = self.stage(stage).unwrap();
        let c = st.card(i).unwrap();
        let cs = self.cards.get(&(stage.to_string(), i)).copied().unwrap_or_default();
        let views = self.card_views(stage);
        let v = views[cs.si.min(views.len() - 1)];
        let persp = self.rules.has(Some(stage), "vista-perspectiva") || matches!(c.d, Diagram::Persp(_));
        let turns = if persp { 0 } else { cs.turns };
        if let (View::Photo, false, Some(pc)) = (v, persp, &self.photo_cfg) {
            let sch = crate::motor::reading::Scheme { s: self.scheme };
            let n = if i == pc.idx { 4 } else { 1 };
            if let Some((t, _, bars, map4)) = crate::motor::reading::best_view(&c.d, &pc.rd, n, n, &sch) {
                return json!({ "i": i, "fig": self.marked(stage, c, diagram_vm(&self.colours, &self.with_sides(&c.d, &map4), 0, Some(&bars), 0, (turns + t) % 4), (turns + t) % 4) });
            }
        }
        let k = self.view_vk(v);
        json!({ "i": i, "fig": self.marked(stage, c, diagram_vm(&self.colours, &c.d, k, None, k, turns), turns) })
    }

    /// is case i of the stage in use? (all of them, unless only the main ones are and the stage marks some)
    fn stage_main(&self, name: &str) -> bool { self.stage_main.get(name).copied().unwrap_or(self.main_only) }
    fn case_on(&self, st: &crate::data::Stage, i: usize) -> bool { !self.stage_main(&st.name) || !st.cases.iter().any(|c| c.p) || st.cases[i].p }
    /// the method as it is used now (only the main cases when that option is on)
    fn method_in_use(&self) -> crate::data::Method {
        let mut m = self.data.methods[self.method].clone();
        let mut used = String::new();
        for st in &mut m.stages {
            if self.stage_main(&st.name) && st.cases.iter().any(|c| c.p) { st.cases.retain(|c| c.p); used.push_str(&st.name); used.push(','); }
        }
        if !used.is_empty() { m.id = format!("{}#principais:{}", m.id, used); }
        m
    }

    fn lists_vm(&self) -> Value {
        let mut panes = vec![];
        for st in &self.data.methods[self.method].stages {
            let key = st.name.as_str();
            let by_src = self.rules.has(Some(key), "lista-na-ordem-da-fonte");
            let main_first = self.rules.has(Some(key), "lista-separar-principais");
            // the cards: the cases, then the composite ones (only where the stage has the rule)
            let composites: &[crate::data::Case] = if main_first && self.rules.has(Some(key), "lista-casos-compostos") { &st.composites } else { &[] };
            let d: Vec<&crate::data::Case> = st.cases.iter().chain(composites).collect();
            // each entry: (group, case, group name, is it a main group). A case of a repeating main group (gp) has one entry
            // there and, unless only the main ones count, another in its own group
            let own = |i: usize| d[i].gn.clone().unwrap_or_else(|| self.tx("outros_algoritmos"));
            let mut order: Vec<(i64, usize, String, bool)> = vec![];
            for i in (0..d.len()).filter(|i| *i >= st.cases.len() || self.case_on(st, *i)) {
                let c = d[i];
                if !main_first { order.push((1000, i, own(i), false)); continue; }
                match &c.gp {
                    Some((k, n)) => {
                        order.push((-100 + k, i, n.clone(), true));
                        if !self.stage_main(key) && i < st.cases.len() { order.push((c.gi.unwrap_or(1000), i, own(i), false)); }
                    }
                    None if c.p => order.push((-1, i, c.gn.clone().unwrap_or_else(|| self.tx("principais")), true)),
                    None => order.push((c.gi.unwrap_or(1000), i, own(i), false)),
                }
            }
            order.sort_by(|a, b| a.0.cmp(&b.0).then(if by_src { d[a.1].o.cmp(&d[b.1].o) } else { std::cmp::Ordering::Equal }).then(a.1.cmp(&b.1)));
            let has_band = main_first && d.iter().any(|c| c.p || c.gi.is_some());
            let mut items = vec![];
            let mut last: Option<i64> = None;
            let first_g = order.first().map(|e| e.0);
            let mut open = true;
            let named_on = self.rules.has(None, "algs-gatilhos-nomeados");
            for (g, idx, gname, is_main) in order {
                if has_band && Some(g) != last {
                    // by default the main (star) groups and the first one are open; after the stage's button, all or none
                    let all = self.groups_all.get(key).copied();
                    open = self.groups_open.get(&(key.to_string(), g)).copied().unwrap_or(match all { Some(true) => true, Some(false) => false, None => is_main || Some(g) == first_g });
                    let mut band = json!({ "band": gname, "stage": key, "group": g, "open": open, "openLabel": self.tx("grupo_abrir_fechar") });
                    if Some(g) == first_g {
                        let on = all.unwrap_or(false);
                        band["all"] = json!(on);
                        band["allLabel"] = json!(self.tx(if on { "grupos_recolher" } else { "grupos_abrir_todos" }));
                    }
                    if is_main { band["main"] = json!(self.stage_main(key)); band["mainLabel"] = json!(self.tx("etapa_so_principais")); }
                    items.push(band); last = Some(g);
                }
                if has_band && !open { continue; }
                let c = d[idx];
                let cur = self.cards.get(&(key.to_string(), idx)).and_then(|x| x.alt);
                let g = self.alg_of(cur, key, idx).unwrap_or_else(|| c.g.clone());
                let (lay, _) = layout(&self.written(&g, named_on), 0);
                let mut card = self.card_vm(key, idx);
                if is_main && card["fig"]["cells"].as_array().map(|a| a.iter().any(|x| x.get("mark").is_some())).unwrap_or(false) { card["look"] = json!(true); }
                card["title"] = json!(c.t);
                card["btns"] = json!(self.case_buttons(cur, key, idx, &c.t));
                card["aria"] = json!(self.data.tx("abrir_caso", &[("caso", c.t.clone())]));
                card["alg"] = serde_json::to_value(&lay).unwrap();
                items.push(card);
            }
            panes.push(json!({
                "stage": key, "items": items,
                "turnable": self.rules.has(Some(key), "girar-u-na-figura"),
                "topOnly": self.rules.has(Some(key), "abrir-pela-face-de-cima"),
            }));
        }
        json!({ "rev": self.lists_rev, "panes": panes })
    }

    /// an algorithm as the screen writes it: the popular names, then the central slices (unless the two moves were asked for)
    fn written(&self, g: &[crate::data::Group], named_on: bool) -> Vec<crate::algtext::Named> {
        let mut lines = name_triggers(g, &self.data.triggers, named_on);
        if !self.two_moves { central_slices(&mut lines, &self.data.slices); }
        lines
    }
    fn open_case(&mut self, stage: &str, i: usize) {
        let m = self.cards.get(&(stage.to_string(), i)).and_then(|c| c.alt);
        self.open_case_with(stage, i, m)
    }
    /// the algorithm of button k of case i (None: the method in use's own)
    fn alg_of(&self, k: Option<usize>, stage: &str, i: usize) -> Option<Vec<crate::data::Group>> {
        let k = k.filter(|k| *k > 0)?;
        crate::motor::method::all_alts(&self.data.methods, self.method, stage, i).get(k - 1).map(|a| a.groups.clone())
    }
    /// the buttons of a case: the method in use (named by the case), one for each other method with another algorithm and, in gray,
    /// the algorithms of other stages that solve it
    fn case_buttons(&self, cur: Option<usize>, stage: &str, i: usize, name: &str) -> Vec<Value> {
        let alts = crate::motor::method::all_alts(&self.data.methods, self.method, stage, i);
        let cur = cur.filter(|k| *k <= alts.len()).unwrap_or(0);
        let mut v = vec![json!({ "k": 0, "name": name, "pressed": cur == 0, "cross": false })];
        for (n, a) in alts.iter().enumerate() {
            v.push(json!({ "k": n + 1, "name": self.alt_name(a), "pressed": cur == n + 1, "cross": a.cross }));
        }
        v
    }
    /// what a button of another algorithm says: its method (and, from another stage, the case it comes from)
    fn alt_name(&self, a: &crate::motor::method::Alt) -> String {
        let me = &self.data.methods[a.method].abbr;
        if a.cross { let t = self.data.methods[a.method].stages.iter().find(|s| s.name == a.stage).map(|s| s.cases[a.case].t.clone()).unwrap_or_default(); format!("{me} / {t}") } else { me.clone() }
    }
    /// opens case i in the simulator with the algorithm of button k (None / 0: the method in use's own); the title is the button's
    fn open_case_with(&mut self, stage: &str, i: usize, k: Option<usize>) {
        let Some(st) = self.stage(stage) else { return };
        let Some(c) = st.card(i) else { return };
        let mut c = c.clone();
        if let Some(g) = self.alg_of(k, stage, i) {
            c.g = g;
            let alts = crate::motor::method::all_alts(&self.data.methods, self.method, stage, i);
            if let Some(a) = k.and_then(|k| alts.get(k.wrapping_sub(1))) { c.t = self.alt_name(a); }
        }
        let cs = self.cards.get(&(stage.to_string(), i)).copied().unwrap_or_default();
        let views = self.card_views(stage);
        let view = views[cs.si.min(views.len() - 1)];
        let mut vk = self.view_vk(view);
        let photo = self.sim_photo.clone().or_else(|| if view == View::Photo { self.photo_cfg.as_ref().map(|p| (p.rd.clone(), p.pv, false)) } else { None });
        let named_on = self.rules.has(None, "algs-gatilhos-nomeados");
        let (lay, seq) = layout(&self.written(&c.g, named_on), 0);
        let full: Vec<String> = seq.iter().map(|q| q.tok.clone()).collect();   // the whole algorithm, to find where it starts
        let mut seq = seq;
        let mut segs = vec![Seg { title: String::new(), gold: false, layout: lay }];
        let frames = if self.no_rot { mute_rots(&mut segs, &mut seq) } else { vec![] };
        let tokens: Vec<String> = seq.iter().map(|q| q.tok.clone()).collect();
        let (mut x0, mut y0) = (0usize, cs.turns % 4);
        if let Some((rd, pv, held)) = &photo {          // the top-layer turns before / after the case that agree with the photographed stickers
            vk = *pv;
            let mut best: Option<(usize, usize, usize)> = None;
            for x in 0..4 { for y in 0..if *held { 1 } else { 4 } {
                let st = apply_seq(&crate::motor::gray_out(&self.rules, stage, &c.d, &c.par, &start_state(&self.scheme, &full, &vec!["U".to_string(); x])), &vec!["U".to_string(); y]);
                let mm = st.iter().filter(|q| "YWROGB".contains(q.c) && rd.get(&crate::cube::skey(q.p, q.n)).map(|ph| self.colours.var(&q.c.to_string(), vk) != self.colours.var(&ph.to_string(), 0)).unwrap_or(false)).count();
                if best.map(|b| mm < b.0).unwrap_or(true) { best = Some((mm, x, y)); }
            }}
            let b = best.unwrap(); x0 = b.1; y0 = if *held { 0 } else { (b.2 + cs.turns) % 4 };
        }
        let start = crate::motor::gray_out(&self.rules, stage, &c.d, &c.par, &start_state(&self.scheme, &full, &vec!["U".to_string(); x0]));
        let ys: Vec<String> = vec!["U".to_string(); y0];
        let pre0 = apply_seq(&start, &ys);
        let s0 = apply_seq(&pre0, &vec!["y'".to_string(); y0]);
        let mut states = vec![s0.clone()];
        for t in &tokens { let n = apply_tok(states.last().unwrap(), t); states.push(n); }
        self.toast = None;
        self.sim = Some(Sim {
            title: c.t.clone(), stage: Some(stage.to_string()), tokens, seq, frames, segs,
            states, k: 1, playing: false, rev: false, dir_rev: false, finished: false, last_line: None, stop_line: None, vk,
            shown: if y0 > 0 { pre0 } else { s0 }, arrow: -(y0 as f64), anim: None, timer: None, back_d: 0, hl: None,
        });
        self.free_on = false;
        self.scene_rev += 1; self.palette_rev += 1;
        self.eff(json!({ "e": "ResetView" }));
        if y0 > 0 {                                  // the cube turns by itself until the face the algorithm starts from is the front
            let id = self.id();
            self.sim.as_mut().unwrap().timer = Some((id, After::AutoTurn));
            self.eff(json!({ "e": "Timer", "id": id, "ms": 600 }));
        }
    }

    // ---------- the simulator ----------
    fn show(&mut self, st: State) {
        if let Some(s) = &mut self.sim { s.shown = st; s.arrow = 0.0; }
        self.scene_rev += 1;
    }
    fn dur(&self, tok: &str, q: i32, jump: bool) -> f64 {
        let turns = parse_tok(tok).map(|x| x.1).unwrap_or(1).abs() * q;
        let speed = if self.scramble.is_some() { 3.0 } else if jump { JUMP_SPEED } else { self.speed };   // a scramble is shown at 3x
        (if turns == 1 { 460.0 } else if turns == 2 { 700.0 } else { 900.0 }) / speed
    }
    fn animate(&mut self, tok: &str, step: Step, arrow: bool, q: i32) {
        let id = self.id();
        let ms = self.dur(tok, q, matches!(step, Step::JumpFwd(..) | Step::JumpBack(..)));
        if let Some(s) = &mut self.sim {
            s.anim = Some((id, step));
            if let Step::Fwd(k) | Step::StepFwd(k) | Step::Back(k) | Step::StepBack(k) | Step::JumpFwd(k, _) | Step::JumpBack(k, _) = step { s.hl = Some(k); }
        }
        self.eff(json!({ "e": "Animate", "id": id, "tok": tok, "q": q, "arrow": arrow, "ms": ms }));
    }
    fn timer(&mut self, ms: f64, after: After) {
        let id = self.id();
        if let Some(s) = &mut self.sim { s.timer = Some((id, after)); }
        self.eff(json!({ "e": "Timer", "id": id, "ms": ms }));
    }
    /// stop whatever runs: playing off, animation aborted (the cube shows the state reached), timers forgotten
    fn stop_all(&mut self) {
        let Some(s) = &mut self.sim else { return };
        s.playing = false; s.rev = false; s.timer = None;
        if s.anim.take().is_some() {
            let idx = if s.finished { s.tokens.len() } else { s.k - 1 };
            let st = s.states[idx].clone();
            self.eff(json!({ "e": "AbortAnim" }));
            self.show(st);
        }
    }
    fn settle(&mut self) {
        let Some(s) = &mut self.sim else { return };
        if matches!(s.timer.take(), Some((_, After::AutoTurn))) { let st = s.states[0].clone(); self.show(st); return; }   // the opening turn is skipped
        if s.anim.take().is_some() {
            let idx = if s.finished { s.tokens.len() } else { s.k - 1 };
            let st = s.states[idx].clone();
            self.eff(json!({ "e": "AbortAnim" }));
            self.show(st);
        }
    }
    fn run(&mut self) {
        if self.sim.as_ref().map(|s| s.tokens.is_empty()).unwrap_or(true) { return; }
        self.settle();
        let s = self.sim.as_mut().unwrap();
        s.playing = true; s.rev = false; s.dir_rev = false;
        if s.finished {
            s.k = 1; s.finished = false; s.hl = None;
            let st = s.states[0].clone(); self.show(st);
            let s = self.sim.as_mut().unwrap();
            let line = s.seq[s.k - 1].line; s.stop_line = Some(line); s.last_line = Some(line);
            self.timer(250.0, After::RunFrom);
            return;
        }
        let line = s.seq[s.k - 1].line; s.stop_line = Some(line); s.last_line = Some(line);
        self.run_from();
    }
    fn run_from(&mut self) {
        let s = self.sim.as_mut().unwrap();
        let k = s.k; let tok = s.tokens[k - 1].clone();
        self.animate(&tok, Step::Fwd(k), false, 1);
    }
    fn run_back(&mut self) {
        if self.sim.as_ref().map(|s| s.tokens.is_empty()).unwrap_or(true) { return; }
        self.settle();
        let s = self.sim.as_mut().unwrap();
        s.playing = true; s.rev = true; s.dir_rev = true;
        let n = s.tokens.len();
        let mut d = if s.finished { n } else { s.k - 1 };
        if d == 0 {
            d = n; s.finished = true; s.k = n; s.back_d = d;
            let line = s.seq[d - 1].line; s.stop_line = Some(line); s.last_line = Some(line);
            let st = s.states[n].clone(); self.show(st);
            self.timer(250.0, After::BackFrom);
            return;
        }
        s.back_d = d;
        let line = s.seq[d - 1].line; s.stop_line = Some(line); s.last_line = Some(line);
        self.back_from();
    }
    fn back_from(&mut self) {
        let s = self.sim.as_mut().unwrap();
        let d = s.back_d;
        let tok = inv_tok(&s.tokens[d - 1]);
        self.animate(&tok, Step::Back(d), false, 1);
    }
    fn step_one(&mut self, fwd: bool) {
        let Some(s) = &self.sim else { return };
        if s.playing || s.anim.is_some() || s.tokens.is_empty() { return; }
        let n = s.tokens.len();
        if fwd {
            if s.finished { return; }
            let k = s.k; let tok = s.tokens[k - 1].clone();
            let s = self.sim.as_mut().unwrap(); s.dir_rev = false; s.arrow = 0.0;
            self.animate(&tok, Step::StepFwd(k), false, 1);
        } else {
            let d = if s.finished { n } else { s.k - 1 };
            if d == 0 { return; }
            let tok = inv_tok(&s.tokens[d - 1]);
            self.sim.as_mut().unwrap().arrow = 0.0;
            self.animate(&tok, Step::StepBack(d), false, 1);
        }
    }
    /// go to the position after the move of a cell of the legend. A cell repeated (a bracket played 2x) stands for its
    /// occurrence nearest to where the cube is, the one ahead on a tie
    fn jump_to(&mut self, cell: usize) {
        if self.scramble.is_some() || !self.sim.as_ref().map(|s| s.seq.iter().any(|q| q.cell == cell)).unwrap_or(false) { return; }
        self.settle();                                                          // whatever runs stops at the state reached
        let s = self.sim.as_mut().unwrap();
        s.playing = false; s.rev = false; s.timer = None; s.dir_rev = false; s.last_line = None; s.arrow = 0.0;
        let done = if s.finished { s.tokens.len() } else { s.k - 1 };
        let target = s.seq.iter().enumerate().filter(|(_, q)| q.cell == cell).map(|(i, _)| i + 1)
            .min_by_key(|t| (t.abs_diff(done), *t < done)).unwrap();
        s.hl = Some(target);
        if target > done { self.jump_fwd(done + 1, target); } else if target < done { self.jump_back(done, target); }
    }
    fn jump_fwd(&mut self, k: usize, target: usize) {
        let tok = self.sim.as_ref().unwrap().tokens[k - 1].clone();
        self.animate(&tok, Step::JumpFwd(k, target), false, 1);
    }
    /// undoes move d, shown inverted, as the rewind does
    fn jump_back(&mut self, d: usize, target: usize) {
        let tok = inv_tok(&self.sim.as_ref().unwrap().tokens[d - 1]);
        self.animate(&tok, Step::JumpBack(d, target), false, 1);
    }
    fn timer_done(&mut self, id: u64) {
        if self.toast.as_ref().map(|t| t.1 == id).unwrap_or(false) { self.toast = None; return; }
        if self.solve_timer == Some(id) { self.solve_timer = None; self.free_solve(); return; }
        if self.cam.as_ref().map(|c| c.work == Some(id)).unwrap_or(false) { self.cam.as_mut().unwrap().work = None; self.photo_go(); return; }
        if let Some(r) = &mut self.reading { if r.timer == Some(id) {
            r.timer = None;
            if r.phase == "frames" { r.phase = "fade"; let id2 = self.id(); self.reading.as_mut().unwrap().timer = Some(id2); self.eff(json!({ "e": "Timer", "id": id2, "ms": 700 })); } else { r.phase = "done"; }
            return;
        } }
        if let Some((tid, after)) = self.sim.as_ref().and_then(|s| s.timer) {
            if tid != id { return; }
            self.sim.as_mut().unwrap().timer = None;
            match after {
                After::RunFrom => { if self.sim.as_ref().unwrap().playing { self.run_from(); } }
                After::BackFrom => { if self.sim.as_ref().unwrap().playing { self.back_from(); } }
                After::AutoTurn => {
                    let s = self.sim.as_ref().unwrap();
                    let y0 = (-s.arrow).round() as i32;
                    if y0 == 3 { self.animate("y", Step::AutoTurn, true, 1); } else { self.animate("y'", Step::AutoTurn, true, y0); }
                }
            }
        }
    }
    fn anim_done(&mut self, id: u64) {
        let Some((aid, step)) = self.sim.as_ref().and_then(|s| s.anim) else { return };
        if aid != id { return; }
        self.sim.as_mut().unwrap().anim = None;
        let reveal = self.sim.as_ref().unwrap().stage.as_ref().map(|k| self.rules.has(Some(k), "simulador-revelar-cores-no-fim")).unwrap_or(false);
        let line_mode = self.line_mode;
        let speed = self.speed;
        match step {
            Step::Scramble(i) => {
                let Some(list) = self.scramble.clone() else { return };
                self.free_state = apply_tok(&self.free_state, &list[i]);
                let st = self.free_state.clone(); self.show(st);
                if let Some(s) = &mut self.sim { s.states = vec![self.free_state.clone()]; }
                if i + 1 < list.len() { let t = list[i + 1].clone(); self.animate(&t, Step::Scramble(i + 1), false, 1); } else { self.scramble = None; }
            }
            Step::AutoTurn => { let st = self.sim.as_ref().unwrap().states[0].clone(); self.show(st); }
            Step::Fwd(k) | Step::StepFwd(k) => {
                let st = self.sim.as_ref().unwrap().states[k].clone(); self.show(st);
                let s = self.sim.as_mut().unwrap();
                let n = s.tokens.len();
                if k >= n {
                    s.finished = true; s.playing = false;
                    if reveal { self.eff(json!({ "e": "Reveal", "ms": 1100 })); }
                    return;
                }
                s.k = k + 1;
                if matches!(step, Step::StepFwd(_)) { s.last_line = None; return; }
                if !s.playing { return; }
                if line_mode && s.seq[k].line != s.stop_line.unwrap_or(usize::MAX) { s.playing = false; return; }
                self.timer(140.0 / speed, After::RunFrom);
            }
            Step::JumpFwd(k, target) => {
                let st = self.sim.as_ref().unwrap().states[k].clone(); self.show(st);
                let s = self.sim.as_mut().unwrap();
                let n = s.tokens.len();
                s.finished = k >= n; s.k = (k + 1).min(n);
                if k < target { self.jump_fwd(k + 1, target); return; }
                if s.finished && reveal { self.eff(json!({ "e": "Reveal", "ms": 1100 })); }
            }
            Step::JumpBack(d, target) => {
                let st = self.sim.as_ref().unwrap().states[d - 1].clone(); self.show(st);
                let s = self.sim.as_mut().unwrap();
                s.finished = false; s.k = d;
                if d - 1 > target { self.jump_back(d - 1, target); return; }
                s.hl = Some(target);                                            // the tapped move stays lit
            }
            Step::Back(d) | Step::StepBack(d) => {
                let st = self.sim.as_ref().unwrap().states[d - 1].clone(); self.show(st);
                let s = self.sim.as_mut().unwrap();
                let nd = d - 1;
                s.finished = false; s.k = nd + 1;
                if matches!(step, Step::StepBack(_)) { s.k = d; s.dir_rev = true; s.last_line = None; return; }
                if nd == 0 || !s.playing { s.playing = false; s.rev = false; return; }
                if line_mode && s.seq[nd - 1].line != s.stop_line.unwrap_or(usize::MAX) { s.playing = false; s.rev = false; return; }
                s.back_d = nd;
                self.timer(140.0 / speed, After::BackFrom);
            }
        }
    }

    // ---------- view model ----------
    fn highlight(&self) -> Option<usize> {
        let s = self.sim.as_ref()?;
        if s.seq.is_empty() { return None; }
        s.hl.and_then(|h| s.seq.get(h - 1)).map(|q| q.cell)
    }

    /// the arrow of the front, turned as the cube would be (cube turns not played): the matrix of the move being played or of the state shown
    fn frame_vm(&self, s: &Sim) -> Value {
        if s.frames.is_empty() { return Value::Null; }
        let n = s.tokens.len();
        let idx = match s.anim { Some((_, Step::Fwd(k))) | Some((_, Step::StepFwd(k))) | Some((_, Step::JumpFwd(k, _))) => k - 1, Some((_, Step::Back(d))) | Some((_, Step::StepBack(d))) | Some((_, Step::JumpBack(d, _))) => d - 1, _ => if s.finished { n } else { s.k - 1 } };
        let m = s.frames[idx.min(s.frames.len() - 1)];
        json!(m.iter().flatten().collect::<Vec<_>>())
    }

    fn sim_vm(&self) -> Value {
        let Some(s) = &self.sim else { return Value::Null };
        let n = s.tokens.len();
        // moves executed, counted from the moment a move starts (as its symbol lights): the step reached
        let done = match s.anim { Some((_, Step::Fwd(k))) | Some((_, Step::StepFwd(k))) | Some((_, Step::JumpFwd(k, _))) => k, Some((_, Step::Back(d))) | Some((_, Step::StepBack(d))) | Some((_, Step::JumpBack(d, _))) => d - 1, _ => if s.finished { n } else { s.k - 1 } };
        json!({
            "title": s.title,
            "free": self.free_on,
            "scene": { "rev": self.scene_rev, "stickers": scene_stickers(&s.shown), "arrow": s.arrow, "arrowVisible": true },
            "frame": self.frame_vm(s),
            "palette": { "rev": self.palette_rev, "colours": self.colours.palette(s.vk) },
            "freebar": self.freebar_vm(),
            "circles": if (self.free_on || s.stage.is_some()) && self.rules.has(None, "simulador-livre-circulos-de-cor") && self.scramble.is_none() { self.circles_vm() } else { Value::Null },
            "pick": if self.free_on && self.free_circles && n == 0 { self.pick_vm() } else { Value::Null },
            "controls": {
                "enabled": n > 0 && self.scramble.is_none(),
                "play": s.playing && !s.rev, "playLabel": self.tx(if s.playing && !s.rev { "pausar" } else { "reproduzir" }),
                "rew": s.playing && s.rev, "rewLabel": self.tx(if s.playing && s.rev { "pausar" } else { "voltar_reverso" }),
                "line": self.line_mode, "speed": self.speed,
                "k": done, "max": n.max(1),
                "label": format!("{} / {}{}", done, n, if s.finished { " ✓" } else { "" }),
                "colours": !self.free_on,
            },
            "segs": s.segs.iter().map(|g| json!({ "title": g.title, "gold": g.gold, "alg": g.layout })).collect::<Vec<_>>(),
            "hl": self.highlight(),
            "showAlg": n > 0,
        })
    }

    // ---------- free simulator ----------
    fn has_solution(&self) -> bool { self.free_on && self.sim.as_ref().map(|s| !s.tokens.is_empty()).unwrap_or(false) }
    fn set_toast(&mut self, text: String, timed: bool) {
        let id = self.id();
        self.toast = Some((text, id));
        if timed { self.eff(json!({ "e": "Timer", "id": id, "ms": 2000, "toast": true })); }
    }
    /// leave the solution: with 'lupa-no-estado-atual' the cube stays as shown, otherwise it returns to the colours it had
    fn free_here(&mut self) {
        if !self.has_solution() { return; }
        self.stop_all();
        if self.rules.has(None, "lupa-no-estado-atual") {
            let s = self.sim.as_ref().unwrap();
            let i = if s.finished { s.tokens.len() } else { s.k - 1 };
            self.free_state = s.states[i.min(s.states.len() - 1)].clone();
        }
        let st = self.free_state.clone();
        let s = self.sim.as_mut().unwrap();
        s.tokens.clear(); s.seq.clear(); s.segs.clear(); s.states = vec![st.clone()]; s.k = 1; s.hl = None; s.finished = false; s.playing = false; s.rev = false; s.dir_rev = false; s.last_line = None;
        self.show(st);
    }
    fn free_col(&self) -> crate::motor::pieces::Col { crate::motor::solver::col_of(&self.free_state) }
    fn missing(&self) -> usize { self.free_state.iter().filter(|s| s.c == 'g').count() }
    fn pick_options(&self, key: &str) -> Vec<char> { crate::motor::pieces::colour_options(&self.scheme, &self.free_col(), key) }
    fn pick_options_many(&self, keys: &[String]) -> Vec<char> { crate::motor::pieces::colour_options_many(&self.scheme, &self.free_col(), keys) }
    /// fills in every colour the rules tell for sure (centres, real pieces, solvable-cube invariants); silent
    fn free_find(&mut self) {
        let keys: Vec<String> = self.free_state.iter().map(|s| crate::cube::skey(s.p, s.n)).collect();
        if let Ok(found) = crate::motor::pieces::deduce_colours(&self.scheme, &self.free_col(), &keys) {
            if found.is_empty() { return; }
            self.free_state = self.free_state.iter().map(|s| match found.get(&crate::cube::skey(s.p, s.n)) { Some(l) => crate::cube::Sticker { c: *l, ..*s }, None => *s }).collect();
            self.free_pick.clear();
            let st = self.free_state.clone(); self.show(st);
            if let Some(s) = &mut self.sim { s.states = vec![self.free_state.clone()]; }
        }
    }
    fn free_solve(&mut self) {
        let partial = self.rules.has(None, "simulador-livre-resolver-parcial");
        self.free_find();                                                  // the discovery of colours first, then the solution
        let missing = self.missing();
        let st0 = self.free_state.clone();
        let err = |me: &mut Self, e: &str| { let t = me.tx(&format!("erro_solve_{e}")); me.set_toast(t, true); };
        if self.algs_on {
            let method = self.method_in_use();
            let mut st = st0.clone();
            if missing > 0 && partial {
                match crate::motor::pieces::complete_colours(&self.scheme, &self.free_col()) {
                    Some(full) => st = crate::motor::solver::full_state(&st0, &full),
                    None => { err(self, "peca"); return; }
                }
            }
            let tx = |k: &str| self.data.tx(k, &[]);
            let enough_fn = |toks: &[String]| crate::motor::solver::defined_solved(&st0, toks);
            let enough: Option<&dyn Fn(&[String]) -> bool> = if missing > 0 && partial { Some(&enough_fn) } else { None };
            match crate::motor::method::solve_by_method(&self.scheme, &st, &method, &self.rules, &tx, enough) {
                Err("algs") => { let t = self.data.tx("erro_algs", &[("m", method.name.clone())]); self.set_toast(t, true); }
                Err(e) => err(self, e),
                Ok(segs) if segs.is_empty() => { let t = self.tx("aviso_ja_resolvido"); self.set_toast(t, true); }
                Ok(segs) => {
                    { let adj = self.tx("ajustes"); self.start_solution(crate::motor::method::with_adjusts(segs, &adj)); }
                    self.toast = None;
                }
            }
            return;
        }
        if missing > 0 && !partial { let t = self.data.tx("aviso_faltam_cores", &[("n", missing.to_string())]); self.set_toast(t, true); return; }
        let r = if missing > 0 { crate::motor::solver::solve_partial(&self.scheme, &st0) } else { crate::motor::solver::solve_state(&self.scheme, &st0) };
        match r {
            Err(e) => err(self, e),
            Ok(t) if t.is_empty() => { let x = self.tx("aviso_ja_resolvido"); self.set_toast(x, true); }
            Ok(t) => {
                self.start_solution(vec![(String::new(), false, vec![crate::data::Group("l".into(), t, 1, vec![], vec![])])]);
                self.toast = None;
            }
        }
    }
    /// a solution on screen: one titled list per algorithm (Algs) or the plain moves
    /// the moves of a section of turns, two turns of one face in a row joined as the simulator does (cancel_joins)
    fn joined_turns(&self, groups: &[crate::data::Group]) -> String {
        let (lay, mut seq) = layout(&self.written(groups, false), 0);
        let n = lay.rows.iter().map(|r| r.pre.len() + r.moves.len() + r.post.len()).sum::<usize>();
        let mut out = vec![Seg { title: String::new(), gold: false, layout: lay }];
        cancel_joins(&mut out, &mut seq, &[(0, n)]);
        let cells = out[0].layout.rows.iter().flat_map(|r| r.pre.iter().chain(&r.moves).chain(&r.post));
        cells.filter(|c| !c.off).map(|c| c.tok.clone()).collect::<Vec<_>>().join(" ")
    }
    fn start_solution(&mut self, segs: Vec<(String, bool, Vec<crate::data::Group>)>) {
        let named_on = self.rules.has(None, "algs-gatilhos-nomeados");
        let (mut out, mut seq, mut cell, mut lines) = (vec![], vec![], 0usize, 0usize);
        let mut ranges: Vec<(usize, usize)> = vec![];
        for (title, gold, groups) in segs {
            let (lay, sq) = layout(&self.written(&groups, named_on), cell);
            let mut mx = 0;
            for mut q in sq { q.line += lines; mx = mx.max(q.line + 1); seq.push(q); }
            lines = mx.max(lines);
            let c0 = cell;
            cell += lay.rows.iter().map(|r| r.pre.len() + r.moves.len() + r.post.len()).sum::<usize>();
            ranges.push((c0, cell));
            out.push(Seg { title, gold, layout: lay });
        }
        cancel_joins(&mut out, &mut seq, &ranges);
        let frames = if self.no_rot { mute_rots(&mut out, &mut seq) } else { vec![] };
        let tokens: Vec<String> = seq.iter().map(|q: &SeqItem| q.tok.clone()).collect();
        let mut states = vec![self.free_state.clone()];
        for t in &tokens { let n = apply_tok(states.last().unwrap(), t); states.push(n); }
        self.free_circles = false; self.free_pick.clear();
        let s = self.sim.as_mut().unwrap();
        s.tokens = tokens; s.seq = seq; s.frames = frames; s.segs = out; s.states = states; s.k = 1; s.hl = None; s.finished = false; s.playing = false; s.rev = false; s.dir_rev = false; s.last_line = None;
        let st = self.free_state.clone(); self.show(st);
    }
    fn free_scramble(&mut self, seed: f64) {
        if !self.free_on || self.scramble.is_some() { return; }
        self.free_here();
        self.free_circles = false; self.free_pick.clear();
        // no same face twice in a row, no U D U
        let mut x: u64 = (seed.abs() * 9_007_199_254_740_991.0) as u64 | 1;
        let mut rnd = |n: u64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x % n };
        let (mut out, mut last, mut prev): (Vec<String>, i64, i64) = (vec![], -1, -1);
        while out.len() < 22 {
            let f = rnd(6) as i64;
            if f == last || (prev >= 0 && f % 3 == last % 3 && f == prev) { continue; }
            out.push(format!("{}{}", ["U", "R", "F", "D", "L", "B"][f as usize], ["", "'", "2"][rnd(3) as usize]));
            prev = last; last = f;
        }
        let first = out[0].clone();
        self.scramble = Some(out);
        self.animate(&first, Step::Scramble(0), false, 1);
    }
    fn freebar_vm(&self) -> Value {
        if !self.free_on { return Value::Null; }
        let h = |r: &str| self.rules.has(None, r);
        json!({
            "circles": h("simulador-livre-circulos-de-cor"), "find": h("simulador-livre-descobrir-cores"), "solve": h("simulador-livre-resolver"),
            "algs": h("simulador-livre-algs"), "scramble": h("simulador-livre-embaralhar"),
            "flip": h("simulador-livre-alternar-inicio"), "flipLabel": self.tx("alternar_inicio"),
            "circlesOn": self.free_circles, "algsOn": self.algs_on, "busy": self.scramble.is_some() || self.solve_timer.is_some(),
        })
    }
    /// colours each undefined sticker can still take (exact, from the real pieces); cached per cube
    fn free_candidates(&self) -> HashMap<String, Vec<char>> {
        let sig: String = self.free_state.iter().map(|s| s.c).collect();
        if let Some((k, v)) = self.cand_cache.borrow().as_ref() { if *k == sig { return v.clone(); } }
        let a = crate::motor::pieces::analyse_cube(&self.scheme, &self.free_col(), None);
        let v = if a.ok { a.dom } else { HashMap::new() };
        *self.cand_cache.borrow_mut() = Some((sig, v.clone()));
        v
    }
    fn circles_vm(&self) -> Value {
        let cand = if self.free_state.iter().any(|s| s.c == 'g') { self.free_candidates() } else { HashMap::new() };
        Value::Array(self.free_state.iter().map(|s| {
            let k = crate::cube::skey(s.p, s.n);
            // a colour: its own fill and letter; undefined: dark grey, with the candidates when one or two remain
            // (with more there is no pair more likely than another: '?')
            let (fill, txt) = if s.c != 'g' { (self.colours.var(&s.c.to_string(), 0), s.c.to_string()) } else {
                let c = cand.get(&k).cloned().unwrap_or_default();
                (DOUBT_FILL.to_string(), if (1..=2).contains(&c.len()) { c.iter().collect() } else { "?".to_string() })
            };
            json!({ "key": k, "p": s.p, "n": s.n, "c": if s.c == 'g' { Value::Null } else { json!(s.c.to_string()) },
                    "fill": fill, "txt": txt, "picked": self.free_pick.contains(&k) })
        }).collect())
    }
    /// the percentages (in the order of `od`) and the criteria of the colour that is open
    fn odds_json(&self, keys: &[String], od: &[crate::motor::odds::Odds]) -> (Vec<i32>, Value) {
        let pcts = od.iter().map(|o| o.pct).collect();
        let detail = match &self.odds_open {
            Some((k, c)) if k == keys => od.iter().find(|o| o.c == *c).map(|o| json!({ "c": c.to_string(), "rows": o.rows.iter().map(|r| json!({ "name": r.name, "formula": r.formula, "applied": r.applied, "note": r.note, "w": r.w })).collect::<Vec<_>>() })).unwrap_or(Value::Null),
            _ => Value::Null,
        };
        (pcts, detail)
    }
    fn pick_vm(&self) -> Value {
        if self.free_pick.is_empty() { return Value::Null }
        let k = &self.free_pick[self.free_pick.len() - 1];
        // the colour they all have now, if they share one
        let curs: Vec<char> = self.free_pick.iter().map(|k| self.free_state.iter().find(|s| &crate::cube::skey(s.p, s.n) == k).map(|s| s.c).unwrap_or('g')).collect();
        let cur = if curs.iter().all(|c| *c == curs[0]) { Some(curs[0]).filter(|c| *c != 'g') } else { None };
        let opts = self.pick_options_many(&self.free_pick);
        let mut list: Vec<char> = cur.into_iter().collect();
        list.extend(opts.into_iter().filter(|l| Some(*l) != cur));
        let mut col0 = self.free_col(); for k in &self.free_pick { col0.remove(k); }
        let nl = list.len();
        let filters = vec![crate::motor::odds::Filter { name: self.tx("prob_f_cubo"), formula: self.tx("prob_f_cubo_f"), applied: format!("{nl}÷6") }];
        let od = crate::motor::odds::odds(&list, cur, None, None, Some(&list), &|c| col0.values().filter(|v| **v == c).count(), &filters, &|k| self.tx(k));
        let (pcts, detail) = self.odds_json(&self.free_pick, &od);
        let names = self.data.texts.get("nomes_cores").and_then(|v| serde_json::from_str::<HashMap<String, String>>(v).ok()).unwrap_or_default();
        json!({ "key": k, "keys": self.free_pick, "odds": detail, "oddsLabel": self.tx("prob_aria"), "options": od.iter().enumerate().map(|(i, o)| json!({ "c": o.c.to_string(), "fill": self.colours.var(&o.c.to_string(), 0), "ok": list.contains(&o.c), "pressed": Some(o.c) == cur, "pct": pcts[i], "open": self.odds_open.as_ref().map(|x| x.0 == self.free_pick && x.1 == o.c).unwrap_or(false),
            "label": names.get(&o.c.to_string()).cloned().unwrap_or(o.c.to_string()) })).collect::<Vec<_>>(),
            "clear": { "fill": self.colours.var("g", 0), "label": self.tx("limpar_cor") } })
    }

    // ---------- photo ----------
    /// test hook: show a reading made elsewhere (as if the photo had been read this way) for the current tab
    #[doc(hidden)]
    pub fn show_reading(&mut self, rd: crate::motor::reading::Reading) {
        self.chosen.clear();
        let (rect, cam) = self.reading.as_ref().map(|r| (r.rect, r.camera)).unwrap_or((crate::photo::Rect { ox: 0.0, oy: 0.0, w: 1.0, h: 1.0 }, crate::photo::PCAM0));
        let r = self.reading_for(self.tab.clone(), rd, rect, cam, None, false);
        self.reading = Some(r);
    }
    /// a simulator is moving the cube (playing, animating, scrambling or solving): the camera waits
    fn sim_moving(&self) -> bool {
        self.sim.as_ref().map(|s| s.playing || s.anim.is_some()).unwrap_or(false) || self.scramble.is_some() || self.solve_timer.is_some()
    }
    fn park(&mut self) {
        let Some(sim) = self.sim.take() else { return };
        if self.parked.is_none() {
            self.parked = Some(Box::new(Parked { sim, free_on: self.free_on, free_state: self.free_state.clone(), free_circles: self.free_circles, free_pick: std::mem::take(&mut self.free_pick), tab: self.tab.clone(), ret: self.ret.take() }));
        }
        self.free_on = false; self.free_circles = false; self.free_pick.clear(); self.ret = None;
    }
    fn unpark(&mut self) -> bool {
        let Some(p) = self.parked.take() else { return false };
        let p = *p;
        self.sim = Some(p.sim); self.free_on = p.free_on; self.free_state = p.free_state; self.free_circles = p.free_circles; self.free_pick = p.free_pick;
        self.tab = p.tab; self.ret = p.ret; self.reading = None; self.cam = None; self.toast = None;
        self.eff(json!({ "e": "CameraStop" }));
        self.scene_rev += 1; self.palette_rev += 1; self.lists_rev += 1;
        true
    }
    fn cam_open(&mut self) {
        if self.cam.is_some() { self.cam = None; self.eff(json!({ "e": "CameraStop" })); self.unpark(); return; }
        if self.sim_moving() { return; }
        if self.sim.is_some() { self.park(); }
        self.reading = None; self.toast = None;
        self.cam = Some(Cam { mode: "pick", note: self.tx("camera_nota_sem_video"), fail: false, rect: crate::photo::Rect { ox: 0.125, oy: 0.0, w: 0.75, h: 1.0 }, work: None, camera: None, stage: self.tab.clone() });
        self.eff(json!({ "e": "CameraStart" }));
    }
    fn photo_fail(&mut self, note: &str) {
        let t = self.tx(note);
        if let Some(c) = &mut self.cam { c.fail = true; c.note = t; c.work = None; }
    }
    fn photo_go(&mut self) {
        let (Some(img), Some(c)) = (&self.image, &self.cam) else { return };
        // the cube's 3D model is fitted to the photo (pose.rs); only when no pose fits does the old outline route run
        let cam = if self.old_mask { None } else { crate::pose::fit_pose(img, &c.rect).filter(|(_, s)| *s >= crate::pose::MIN_SCORE).map(|x| x.0) };
        let (hull, seed) = if cam.is_some() { (None, None) } else {
            // GrabCut on a 240 x 240 copy, seeded by the colour mask of the cube
            let seed = crate::photo::grabcut_seed(img, &c.rect);
            let hull = seed.as_ref().and_then(|seed| crate::grabcut::cube_hull(&crate::grabcut::shrink(&img.px, img.w, img.h, 240), 240, seed));
            (hull, seed)
        };
        self.photo_fit(cam, hull, seed);
    }
    fn photo_fit(&mut self, pose: Option<[f64; 12]>, hull: Option<Vec<[f64; 2]>>, seed: Option<Vec<u8>>) {
        let (Some(img), Some(c)) = (&self.image, &self.cam) else { return };
        let rect = c.rect;
        let fitted = pose.or_else(|| hull.as_ref().and_then(|h| crate::photo::fit_from_hull(h, img, &rect, seed.as_deref().map(|s| (s, 240)))));
        let Some(cam) = fitted else { self.photo_fail("foto_ruim"); return };
        self.cam.as_mut().unwrap().camera = Some(cam);
        let stage = self.tab.clone();
        let sr = crate::motor::reading::StageRules { rules: &self.rules, stage: stage.as_deref() };
        let rd = crate::motor::reading::sample_grid(self.image.as_ref().unwrap(), &cam, &rect, &sr, &crate::motor::reading::Scheme { s: self.scheme });
        let crop = if (crate::motor::reading::StageRules { rules: &self.rules, stage: stage.as_deref() }.wide_crop()) { crate::photo::crop_around(&cam, &rect) } else { None };
        let intro = crate::motor::reading::StageRules { rules: &self.rules, stage: stage.as_deref() }.two_phase_intro();
        self.cam = None;
        self.eff(json!({ "e": "CameraStop" }));
        self.chosen.clear();                                                    // another photo defines the cube now
        let r = self.reading_for(stage, rd, rect, cam, crop, intro);
        self.reading = Some(r);
    }
    fn reading_for(&mut self, stage: Option<String>, rd: crate::motor::reading::Reading, rect: crate::photo::Rect, camera: [f64; 12], crop: Option<(f64, f64, f64)>, intro: bool) -> ReadingUi {
        let sr = crate::motor::reading::StageRules { rules: &self.rules, stage: stage.as_deref() };
        let sch = crate::motor::reading::Scheme { s: self.scheme };
        let names = self.data.texts.get("nomes_cores").and_then(|v| serde_json::from_str::<HashMap<String, String>>(v).ok()).unwrap_or_default();
        // only the cases in use are recognised (their index in the whole stage is kept); the others are unknown here
        let all: Vec<crate::data::Case> = stage.as_ref().and_then(|k| self.stage(k)).map(|s| s.cases.clone()).unwrap_or_default();
        let keep: Vec<usize> = match stage.as_ref().and_then(|k| self.stage(k)) { Some(st) => (0..all.len()).filter(|i| self.case_on(st, *i)).collect(), None => vec![] };
        let cases: Vec<crate::data::Case> = keep.iter().map(|i| all[*i].clone()).collect();
        let tx = |k: &str, v: &[(&str, String)]| self.data.tx(k, v);
        let nm = |c: char| names.get(&c.to_string()).cloned().unwrap_or(c.to_string());
        // the case is looked for after every colour discovery: a sticker the photo left open takes the colour the rules tell
        let (mut rd_told, mut told) = (rd.clone(), rd.clone());
        let hidden = sr.compares_hidden(&cases);
        if let Some(st) = stage.as_deref().and_then(|k| self.reading_known(Some(k), &rd)) {
            if hidden { for s in &st { let k = crate::cube::skey(s.p, s.n); if s.c != 'g' && !rd.grid.contains_key(&k) { for r in [&mut rd_told, &mut told] { r.grid.insert(k.clone(), Some(s.c)); } } } }
            for s in &st { let k = crate::cube::skey(s.p, s.n); if s.c != 'g' && rd.grid.get(&k).map(|v| v.is_none()).unwrap_or(false) && !rd.viol.contains_key(&k) { rd_told.grid.insert(k, Some(s.c)); } }
        }
        let (matches, error, free) = match crate::motor::reading::recognize(&rd_told, &sr, &cases, &sch, &tx, &nm) {
            crate::motor::reading::Recog::Free => (vec![], None, true),
            crate::motor::reading::Recog::Error(e) => (vec![], Some(e), false),
            crate::motor::reading::Recog::Matches { mut list } => { for m in &mut list { m.idx = keep[m.idx]; } (list, None, false) }
        };
        // no single main case: one algorithm a look, where the stage has looks
        let chain = if error.is_some() && stage.as_deref().map(|k| self.looks_on(k)).unwrap_or(false) { stage.as_ref().and_then(|k| self.reading_chain(k, &rd)) } else { None };
        let mut timer = None;
        if intro { let id = self.id(); timer = Some(id); self.eff(json!({ "e": "Timer", "id": id, "ms": 1000 })); }
        ReadingUi { stage, rd, told, matches, error, free, chain, alt: HashMap::new(), pick: vec![], phase: if intro { "frames" } else { "done" }, timer, crop, rect, camera }
    }
    /// is a photo of the stage answered look by look? (a stage with looks, using only its main cases)
    fn looks_on(&self, stage: &str) -> bool {
        crate::motor::reading::StageRules { rules: &self.rules, stage: Some(stage) }.by_looks() && self.stage_main(stage)
            && self.stage(stage).map(|s| !s.looks.is_empty()).unwrap_or(false)
    }
    /// the photographed cube with every colour the rules tell for sure: the X stickers with the colour the stage dictates,
    /// what the stage takes as built (F2L: the cross; OLL/PLL: all but the top layer) and every sticker, hidden ones too,
    /// whose colour follows from the rest. None without the six centres.
    fn reading_known(&self, stage: Option<&str>, rd: &crate::motor::reading::Reading) -> Option<crate::cube::State> {
        let sch = crate::motor::reading::Scheme { s: self.scheme };
        let mut rd2 = rd.clone();
        for (k, v) in &rd.viol { if let Some(m) = v.m { rd2.grid.insert(k.clone(), Some(m)); } }
        let (st0, _) = crate::motor::reading::free_from_reading(&rd2, &sch);
        let cen = |n: crate::cube::V3| st0.iter().find(|s| s.p == n && s.n == n).map(|s| s.c).unwrap_or('g');
        if NORMS6_ALL.iter().any(|n| cen(*n) == 'g') { return None; }
        let low = crate::motor::reading::StageRules { rules: &self.rules, stage: stage }.lower_layers();
        let f2l = crate::motor::reading::StageRules { rules: &self.rules, stage: stage }.slot_pair();
        let built = |p: crate::cube::V3| if low { p[1] < 1 } else if f2l { p[1] == -1 && p.iter().filter(|v| **v != 0).count() == 2 } else { false };
        let st1: crate::cube::State = st0.iter().map(|s| if built(s.p) { crate::cube::Sticker { c: cen(s.n), ..*s } } else { *s }).collect();
        let col: crate::motor::pieces::Col = st1.iter().filter(|s| s.c != 'g').map(|s| (crate::cube::skey(s.p, s.n), s.c)).collect();
        let keys: Vec<String> = st1.iter().map(|s| crate::cube::skey(s.p, s.n)).collect();
        let found = crate::motor::pieces::deduce_colours(&self.scheme, &col, &keys).unwrap_or_default();
        Some(st1.iter().map(|s| match found.get(&crate::cube::skey(s.p, s.n)) { Some(c) if s.c == 'g' => crate::cube::Sticker { c: *c, ..*s }, _ => *s }).collect())
    }
    /// OLL/PLL: the cube the photo shows, made whole for the stage (all but the top layer solved, the rest from the
    /// photo, what it cannot show completed with the only, or for OLL any equivalent, legal pieces), and the method's
    /// algorithms that solve the stage look by look. None when the photo does not tell enough.
    fn reading_chain(&self, stage: &str, rd: &crate::motor::reading::Reading) -> Option<(crate::cube::State, Vec<crate::motor::method::MSeg>, Option<String>)> {
        let sr = crate::motor::reading::StageRules { rules: &self.rules, stage: Some(stage) };
        if !sr.lower_layers() { return None; }
        let st1 = self.reading_known(Some(stage), rd)?;
        let mut method = self.method_in_use();
        // the composite cards count as cases of their look (its own id: the caches built per method keep both apart)
        if sr.looks_composites() {
            for s in method.stages.iter_mut().filter(|s| s.name == stage) { let more = s.composites.clone(); s.cases.extend(more); }
            method.id.push_str("#compostos");
        }
        let col: crate::motor::pieces::Col = st1.iter().filter(|s| s.c != 'g').map(|s| (crate::cube::skey(s.p, s.n), s.c)).collect();
        let full = crate::motor::pieces::complete_colours(&self.scheme, &col)?;
        let st = crate::motor::solver::full_state(&st1, &full);
        let tx = |k: &str| self.data.tx(k, &[]);
        let segs = crate::motor::method::solve_by_method(&self.scheme, &st, &method, &self.rules, &tx, None).ok()?;
        let mine: Vec<crate::motor::method::MSeg> = segs.into_iter().filter(|g| g.title.starts_with(&format!("{stage} /"))).collect();
        if mine.is_empty() { return None; }
        Some((st, mine, None))
    }

    /// the steps of the answer by looks of a reading (none without one). Each algorithm is a step; the turns between
    /// two of them go with the step they precede, the ones after the last algorithm with the last step
    fn look_steps(&self, r: &ReadingUi) -> Vec<SeqStep> {
        let (Some((cube, segs, _)), Some(st)) = (&r.chain, r.stage.as_deref().and_then(|k| self.stage(k))) else { return vec![] };
        let mut out: Vec<SeqStep> = vec![];
        let (mut cube, mut before) = (cube.clone(), String::new());
        let mut names = segs.iter().filter_map(|s| s.case.as_ref());
        for (_, gold, groups) in crate::motor::method::with_adjusts(segs.clone(), &self.tx("ajustes")) {
            if !gold { before = self.joined_turns(&groups); }
            else if let Some(i) = names.next().and_then(|n| st.cases.iter().chain(&st.composites).position(|c| c.t == *n)) {
                out.push(SeqStep { i, cube: cube.clone(), before: std::mem::take(&mut before), after: String::new() });
            }
            cube = apply_seq(&cube, &crate::algtext::flat_moves(&groups));
        }
        if let Some(last) = out.last_mut() { last.after = before; }
        out
    }

    /// sticker centres and outlines on the shown picture (the photo, or its square crop)
    fn reading_geometry(&self, r: &ReadingUi) -> (Vec<(String, [f64; 2])>, Vec<Vec<[f64; 2]>>) {
        let rect = r.rect; let crop = r.crop;
        let map = move |q: [f64; 2]| { let m = rect.map(q); match crop { Some((cx, cy, s)) => [(m[0] - cx) / s, (m[1] - cy) / s], None => m } };
        crate::photo::markers(&r.camera, &map)
    }
    /// colours legal on all the selected stickers at once: one after another, each with the next ones still open
    fn reading_options_many(&self, r: &ReadingUi, keys: &[String]) -> Vec<char> {
        if keys.len() == 1 { return self.reading_options(r, &keys[0]); }
        let sr = crate::motor::reading::StageRules { rules: &self.rules, stage: r.stage.as_deref() };
        let sch = crate::motor::reading::Scheme { s: self.scheme };
        let mut open = r.rd.clone();
        for k in keys { open.grid.insert(k.clone(), None); open.viol.remove(k); }
        crate::motor::pieces::LETTERS.iter().copied().filter(|l| {
            let mut g = open.clone();
            keys.iter().all(|k| {
                if !crate::motor::reading::photo_options(&g, k, &sr, &sch).contains(l) { return false; }
                g.grid.insert(k.clone(), Some(*l)); true
            })
        }).collect()
    }
    fn reading_options(&self, r: &ReadingUi, k: &str) -> Vec<char> {
        let sr = crate::motor::reading::StageRules { rules: &self.rules, stage: r.stage.as_deref() };
        crate::motor::reading::photo_options(&r.rd, k, &sr, &crate::motor::reading::Scheme { s: self.scheme })
    }
    fn camera_vm(&self) -> Value {
        let Some(c) = &self.cam else { return Value::Null };
        let cam = c.camera.unwrap_or(crate::photo::PCAM0);
        let frames: Vec<Value> = if c.fail { vec![] } else { crate::cube::vis().iter().map(|(p, n)| { let (ctr, q) = crate::photo::sticker_corners(&cam, *p, *n); json!({ "q": q.iter().map(|v| c.rect.map(*v)).collect::<Vec<_>>(), "c": c.rect.map(ctr) }) }).collect() };
        json!({
            "title": match &c.stage { Some(k) => self.data.tx("foto_titulo_etapa", &[("etapa", k.clone())]), None => self.tx("foto_titulo_livre") },
            "mode": c.mode, "note": c.note, "frames": frames,
            "pickLabel": self.tx(if c.mode == "align" { "refazer" } else { "tirar_foto" }),
        })
    }
    fn reading_vm(&self) -> Value {
        let Some(r) = &self.reading else { return Value::Null };
        let (pos, quads) = self.reading_geometry(r);
        // one size for every circle and every photo (3.1% of the picture's side; the guide keeps the cube about the
        // same size in the picture): a face seen at a steep angle no longer shrinks the circles
        const BW: f64 = 0.0025;
        let rad = 0.031;
        let mut markers = vec![];
        for (k, p) in &pos {
            let l = r.rd.get(k);
            // a colour: its own fill; a colour the stage forbids here (X): black, with the letter the photo shows;
            // no clear colour: dark grey with the two likeliest candidates
            let (fill, txt) = match l {
                // a colour: its own fill, or black when the stage forbids it on this sticker (the letter stays the colour chosen)
                Some(c) => if r.rd.allowed.get(k).filter(|s| !s.is_empty()).map(|s| !s.contains(&c)).unwrap_or(false) { ("#000000".to_string(), c.to_string()) } else { (self.colours.var(&c.to_string(), 0), c.to_string()) },
                None => match r.rd.viol.get(k) {
                    Some(v) => ("#000000".to_string(), v.photo.map(|c| c.to_string()).unwrap_or("X".into())),
                    None => {
                        let cand: String = r.rd.opts.get(k).map(|o| o.iter().take(2).collect()).unwrap_or_default();
                        // two candidates and a rule of the stage for this sticker: if neither is accepted, it is a conflict
                        // like the others (black); if at least one is, it stays an ordinary doubt (grey)
                        let broken = !cand.is_empty() && r.rd.allowed.get(k).filter(|s| !s.is_empty()).map(|s| !cand.chars().any(|c| s.contains(&c))).unwrap_or(false);
                        if broken { ("#000000".to_string(), cand) } else { (DOUBT_FILL.to_string(), if cand.is_empty() { "?".to_string() } else { cand }) }
                    }
                },
            };
            markers.push(json!({ "key": k, "p": p, "fill": fill, "txt": txt, "known": l.is_some(), "picked": r.pick.contains(k) }));
        }
        let mut v = json!({
            "title": match &r.stage { Some(k) => self.data.tx("leitura_titulo_etapa", &[("etapa", k.clone())]), None => self.tx("leitura_titulo_livre") },
            "crop": r.crop.map(|(x, y, s)| json!([x, y, s])), "rect": r.rect, "phase": r.phase, "frames": if r.phase != "done" { json!(quads) } else { Value::Null },
            "markers": markers, "rad": rad, "bw": BW,
        });
        if let Some(k) = r.pick.last() {
            let curs: Vec<Option<char>> = r.pick.iter().map(|k| r.rd.get(k)).collect();
            let cur = if curs.iter().all(|c| *c == curs[0]) { curs[0] } else { None };
            let legal = self.reading_options_many(r, &r.pick);
            let pref = if r.pick.len() == 1 { r.rd.opts.get(k).cloned().unwrap_or_default() } else { vec![] };
            let mut opts: Vec<char> = pref.iter().copied().filter(|l| legal.contains(l)).collect();
            opts.extend(legal.iter().copied().filter(|l| !pref.contains(l)));
            if let Some(c) = cur { opts.retain(|x| *x != c); opts.insert(0, c); }
            if opts.is_empty() { v["msg"] = json!(self.tx("sem_cor_possivel")); }
            let mut col0: crate::motor::pieces::Col = r.rd.grid.iter().filter_map(|(k, x)| x.map(|c| (k.clone(), c))).collect();
            for k in &r.pick { col0.remove(k); }
            let sr = crate::motor::reading::StageRules { rules: &self.rules, stage: r.stage.as_deref() };
            let fl = |n: &str, c: usize| crate::motor::odds::Filter { name: self.tx(&format!("prob_f_{n}")), formula: self.tx(&format!("prob_f_{n}_f")), applied: format!("{c}÷6") };
            let filters = if r.pick.len() == 1 {
                let st = crate::motor::reading::photo_options_steps(&r.rd, &r.pick[0], &sr, &crate::motor::reading::Scheme { s: self.scheme }).1;
                vec![fl("pecas", st[1]), fl("cubo", st[2])]
            } else { vec![fl("juntas", legal.len())] };
            let cost = if r.pick.len() == 1 { r.rd.costs.get(&r.pick[0]) } else { None };
            let all6: Vec<char> = crate::motor::pieces::LETTERS.to_vec();
            let od = crate::motor::odds::odds(if cost.is_some() { &all6 } else { &opts }, cur, cost, if r.pick.len() == 1 { r.rd.allowed.get(&r.pick[0]) } else { None }, Some(&opts), &|c| col0.values().filter(|v| **v == c).count(), &filters, &|k| self.tx(k));
            let (pcts, detail) = self.odds_json(&r.pick, &od);
            v["odds"] = detail; v["oddsLabel"] = json!(self.tx("prob_aria")); v["clearLabel"] = json!(self.tx("limpar_cor")); v["clearFill"] = json!(self.colours.var("g", 0));
            v["colours"] = json!(od.iter().enumerate().map(|(i, o)| json!({ "c": o.c.to_string(), "fill": self.colours.var(&o.c.to_string(), 0), "ok": opts.contains(&o.c), "pressed": Some(o.c) == cur, "pct": pcts[i],
                "open": self.odds_open.as_ref().map(|x| x.0 == r.pick && x.1 == o.c).unwrap_or(false) })).collect::<Vec<_>>());
            return v;
        }
        // the name of the look an algorithm belongs to
        let on = r.stage.as_deref().map(|k| self.looks_on(k)).unwrap_or(false);
        let look = |c: &crate::data::Case| c.gp.as_ref().filter(|_| on).map(|g| g.1.clone());
        if r.free {
            if (crate::motor::reading::StageRules { rules: &self.rules, stage: None }.free_simulator()) { v["freeBtn"] = json!(self.tx("botao_simulador")); }
        } else if r.chain.is_some() {
            // an algorithm a look, in order, listed like the cases: name on the left, figure on the right
            let st = r.stage.as_deref().unwrap_or("");
            let sch = crate::motor::reading::Scheme { s: self.scheme };
            let pv = crate::motor::reading::photo_var(&r.rd, &sch);
            let sr = crate::motor::reading::StageRules { rules: &self.rules, stage: Some(st) };
            let (show, own) = (sr.looks_turns(), sr.looks_colours());
            let mut rows: Vec<Value> = vec![];
            for (k, s) in self.look_steps(r).into_iter().enumerate() {
                let Some(c) = self.stage(st).and_then(|x| x.card(s.i)) else { continue };
                let fig = match crate::motor::reading::step_view(c, &s.cube, &sch).filter(|_| own) {
                    Some((bars, map4)) => self.thumb(st, c, diagram_vm(&self.colours, &self.with_sides(&c.d, &map4), 0, Some(&bars), 0, 0), 0, 0),
                    None => self.thumb(st, c, diagram_vm(&self.colours, &c.d, pv, None, pv, 0), 0, pv),
                };
                let mut row = json!({ "i": s.i, "step": k, "btns": self.case_buttons(r.alt.get(&s.i).copied(), st, s.i, &c.t), "fig": fig, "aria": self.data.tx("abrir_caso", &[("caso", c.t.clone())]) });
                if let Some(t) = look(c) { row["title"] = json!(t); }
                if show && !s.before.is_empty() { row["before"] = json!(s.before); }
                if show && !s.after.is_empty() { row["after"] = json!(s.after); }
                rows.push(row);
            }
            v["rows"] = json!(rows);
        } else if let Some(e) = &r.error { v["msg"] = json!(e); }
        else {
            let st = r.stage.as_deref().unwrap();
            // only one of the cases is right
            if r.matches.len() >= 2 && (crate::motor::reading::StageRules { rules: &self.rules, stage: Some(st) }).check_edge() { v["groupTitle"] = json!(self.tx("verificar_aresta")); }
            let sch = crate::motor::reading::Scheme { s: self.scheme };
            let persp = self.rules.has(Some(st), "vista-perspectiva");
            let pv = crate::motor::reading::photo_var(&r.rd, &sch);
            let cases = &self.stage(st).unwrap().cases;
            v["rows"] = json!(r.matches.iter().take(5).map(|m| {
                let c = &cases[m.idx];
                let fig = match (persp, crate::motor::reading::best_view(&c.d, &r.told, 4, 4, &sch)) {
                    (false, Some((t, _, bars, map4))) => self.thumb(st, c, diagram_vm(&self.colours, &self.with_sides(&c.d, &map4), 0, Some(&bars), 0, t), t, 0),
                    _ => self.thumb(st, c, diagram_vm(&self.colours, &c.d, pv, None, pv, 0), 0, pv),
                };
                let mut row = json!({ "i": m.idx, "btns": self.case_buttons(r.alt.get(&m.idx).copied(), st, m.idx, &m.name), "fig": fig, "aria": self.data.tx("abrir_caso", &[("caso", m.name.clone())]) });
                if let Some(t) = look(c) { row["title"] = json!(t); }
                row
            }).collect::<Vec<_>>());
        }
        v
    }

    fn settings_vm(&self) -> Value {
        let Some(pick) = self.settings else { return Value::Null };
        let boxes: Vec<Value> = self.data.methods.iter().enumerate().map(|(i, m)| {
            let lines: Vec<Value> = m.stages.iter().map(|st| {
                let o = m.origin.iter().find(|(k, _)| *k == st.name).map(|x| &x.1);
                let txt = o.map(|o| o.curto.clone().unwrap_or_else(|| o.texto.clone().unwrap_or_default())).unwrap_or_default();
                json!({ "k": st.name, "txt": txt })
            }).collect();
            json!({ "name": m.name, "lines": lines, "pressed": i == pick, "partial": m.partial })
        }).collect();
        json!({ "boxes": boxes, "partialTitle": self.tx("parciais"), "main": { "on": self.settings_main, "title": self.tx("principais_titulo"), "label": self.tx("principais_opcao") },
            "norot": { "on": self.settings_rot, "label": self.tx("sem_giros_opcao") },
            "old": { "on": self.settings_old, "label": self.tx("mascara_208_opcao") },
            "two": { "on": self.settings_two, "label": self.tx("dois_movimentos_opcao") },
            "storage": if self.storage == "nenhum" { self.tx("config_sem_salvar") } else { String::new() } })
    }

    fn photo_on(&self, k: &str) -> bool {
        let cases: Vec<&[String]> = self.stage(k).map(|s| s.cases.iter().map(|c| c.rules.as_slice()).collect()).unwrap_or_default();
        crate::motor::reading::StageRules { rules: &self.rules, stage: Some(k) }.recognises_cases(&cases)
    }

    pub fn response_value(&mut self) -> Value {
        // the list screen is never empty: no stage means the free simulator
        if self.tab.is_none() && self.sim.is_none() && self.cam.is_none() && self.reading.is_none() && self.settings.is_none() { self.open_free(); }
        let tabs: Vec<Value> = self.stage_names().iter().map(|k| json!({ "name": k, "selected": Some(k) == self.tab.as_ref() })).collect();
        let cam = true;   // the camera is there at any moment
        let cam_off = self.sim_moving() && self.cam.is_none() && self.reading.is_none();   // only while a simulation moves the cube
        let mut vm = json!({
            "tabs": tabs, "tab": self.tab, "camBtn": cam, "camOff": cam_off, "setBtn": self.settings.is_some(),
            "sim": self.sim_vm(), "settings": self.settings_vm(), "camera": self.camera_vm(), "reading": self.reading_vm(), "camPressed": self.cam.is_some(),
            "toast": self.toast.as_ref().map(|t| t.0.clone()),
        });
        if !self.texts_sent { vm["texts"] = serde_json::to_value(&self.data.texts).unwrap(); self.texts_sent = true; }
        if self.sent_lists_rev != self.lists_rev {
            vm["lists"] = self.lists_vm();
            self.sent_lists_rev = self.lists_rev;
            self.card_patches.clear();
        } else if !self.card_patches.is_empty() {
            let mut seen = vec![];
            let patches: Vec<Value> = self.card_patches.drain(..).collect::<Vec<_>>().into_iter().filter(|p| { let f = !seen.contains(p); if f { seen.push(p.clone()); } f })
                .map(|(st, i)| { let mut v = self.card_vm(&st, i); v["stage"] = json!(st); v }).collect();
            vm["cards"] = Value::Array(patches);
        }
        json!({ "vm": vm, "effects": std::mem::take(&mut self.effects) })
    }

    pub fn response(&mut self) -> String { self.response_value().to_string() }
}

/// two moves that undo each other (U then U', U2 then U2): same face, amounts adding to a whole turn
fn undo_each_other(a: &str, b: &str) -> bool {
    let p = |t: &str| -> (String, u32) {
        if let Some(x) = t.strip_suffix("2'") { (x.to_string(), 2) } else if let Some(x) = t.strip_suffix('2') { (x.to_string(), 2) }
        else if let Some(x) = t.strip_suffix('\'') { (x.to_string(), 3) } else { (t.to_string(), 1) }
    };
    let (x, m) = p(a); let (y, n) = p(b);
    x == y && (m + n) % 4 == 0
}
/// "do not execute cube turns": every x, y, z (and x2, x') is greyed in the lists and is not played: the cube stays as it is and the
/// turn goes to the frame instead. The moves after it are the ones written, read in the turned frame (an R after a y is the face that
/// the y would have brought to the right): they are changed here into the moves of the cube that did not turn, and the arrow (which
/// points to the front of the case) turns as the cube would have. Returns, for each move and at the end, the matrix that puts the
/// arrow in place (empty when there is no turn).
fn mute_rots(out: &mut [Seg], seq: &mut Vec<SeqItem>) -> Vec<crate::cube::Mat> {
    use crate::cube::{conj_tok, mat_mul, mat_t, parse_tok, rot_mat, IDENT};
    let rot = |t: &str| matches!(t.chars().next(), Some('x' | 'y' | 'z'));
    let off: std::collections::HashSet<usize> = seq.iter().filter(|q| rot(&q.tok)).map(|q| q.cell).collect();
    if off.is_empty() { return vec![]; }
    for sg in out.iter_mut() {
        for r in sg.layout.rows.iter_mut() { for c in r.pre.iter_mut().chain(r.moves.iter_mut()).chain(r.post.iter_mut()) { if off.contains(&c.id) || rot(&c.tok) { c.off = true; } } }
    }
    let mut turned = IDENT;                                  // the turn of the cube so far
    let (mut frames, mut kept) = (vec![], vec![]);
    for mut q in seq.drain(..) {
        if off.contains(&q.cell) {
            if let Some((sp, t)) = parse_tok(&q.tok) { turned = mat_mul(&rot_mat(sp.axis, sp.deg * t), &turned); }
            continue;
        }
        let inv = mat_t(&turned);
        q.tok = conj_tok(&q.tok, &inv);
        frames.push(inv); kept.push(q);
    }
    frames.push(mat_t(&turned));
    *seq = kept;
    frames
}
/// in a solution, a move followed by the one that undoes it (inside an algorithm's setup or where two algorithms
/// meet) is greyed in the lists (`off`) and leaves the played sequence (so not a step of the slider either).
/// Cube turns (x, y, z) in between are not looked at when they cannot change which layer the two moves turn:
/// a y leaves U and D where they are (x does it for R and L, z for F and B)
fn cancel_joins(out: &mut [Seg], seq: &mut Vec<SeqItem>, ranges: &[(usize, usize)]) {
    let mut off: std::collections::HashSet<usize> = std::collections::HashSet::new();
    let count = |seq: &Vec<SeqItem>, c: usize| seq.iter().filter(|q| q.cell == c).count();
    let axis_of = |tok: &str| match tok.chars().next() { Some('U' | 'D') => Some('y'), Some('R' | 'L') => Some('x'), Some('F' | 'B') => Some('z'), _ => None };
    // moves outside the algorithms (the cross, the adjustments) have no fixed form: two turns of one face in a row
    // become the single turn that does the same (U2 then U is U')
    let free_cell = |c: usize| ranges.iter().zip(out.iter()).any(|(r, sg)| !sg.gold && c >= r.0 && c < r.1);
    let turns = |t: &str| -> Option<(char, u32)> {
        let f = t.chars().next().filter(|c| "UDRLFB".contains(*c))?;
        match &t[1..] { "" => Some((f, 1)), "2" | "2'" => Some((f, 2)), "'" => Some((f, 3)), _ => None }
    };
    let mut retok: std::collections::HashMap<usize, String> = std::collections::HashMap::new();
    let mut gone: std::collections::HashSet<usize> = std::collections::HashSet::new();   // merged into the move before: not drawn
    struct E { tok: String, cell: usize, rots: Vec<char> }
    let mut stack: Vec<E> = vec![];
    let mut last_rot: Option<(char, usize, String)> = None;
    let items: Vec<(String, usize)> = seq.iter().map(|q| (q.tok.clone(), q.cell)).collect();
    for (tok, cell) in items {
        if let Some(r) = tok.chars().next().filter(|c| matches!(c, 'x' | 'y' | 'z')) {
            for e in stack.iter_mut() { e.rots.push(r); }
            // the same for cube turns in a row (y' then y' is y2)
            let amt = |t: &str| match &t[1..] { "" => Some(1u32), "2" | "2'" => Some(2), "'" => Some(3), _ => None };
            if let (Some((lr, lcell, ltok)), Some(b)) = (last_rot.clone(), amt(&tok)) {
                if lr == r && free_cell(lcell) && free_cell(cell) && count(seq, lcell) == 1 && count(seq, cell) == 1 {
                    if let Some(a) = amt(&ltok) {
                        off.insert(cell);
                        if (a + b) % 4 == 0 { off.insert(lcell); last_rot = None; }
                        else { gone.insert(cell); let t = format!("{}{}", r, match (a + b) % 4 { 1 => "", 2 => "2", _ => "'" }); retok.insert(lcell, t.clone()); last_rot = Some((r, lcell, t)); }
                        continue;
                    }
                }
            }
            last_rot = Some((r, cell, tok));
            continue;
        }
        last_rot = None;
        if let Some(top) = stack.last() {
            let ax = axis_of(&tok);
            let free = top.rots.iter().all(|r| Some(*r) == ax);
            if free && undo_each_other(&top.tok, &tok) && count(seq, top.cell) == 1 && count(seq, cell) == 1 {
                off.insert(top.cell); off.insert(cell); stack.pop(); continue;
            }
            if free && count(seq, top.cell) == 1 && count(seq, cell) == 1 && free_cell(top.cell) && free_cell(cell) {
                if let (Some((f1, a)), Some((f2, b))) = (turns(&top.tok), turns(&tok)) {
                    if f1 == f2 {
                        let t = format!("{}{}", f1, match (a + b) % 4 { 1 => "", 2 => "2", _ => "'" });
                        retok.insert(top.cell, t.clone());
                        off.insert(cell); gone.insert(cell);
                        stack.last_mut().unwrap().tok = t;
                        continue;
                    }
                }
            }
        }
        stack.push(E { tok, cell, rots: vec![] });
    }
    if off.is_empty() && retok.is_empty() { return; }
    for sg in out.iter_mut() {
        for r in sg.layout.rows.iter_mut() { for c in r.pre.iter_mut().chain(r.moves.iter_mut()).chain(r.post.iter_mut()) {
            if off.contains(&c.id) { c.off = true; }
            if let Some(t) = retok.get(&c.id) { c.tok = t.clone(); }
        } }
    }
    if !gone.is_empty() {
        for sg in out.iter_mut() {
            for r in sg.layout.rows.iter_mut() { for v in [&mut r.pre, &mut r.moves, &mut r.post] { v.retain(|c| !gone.contains(&c.id)); } }
            sg.layout.rows.retain(|r| !(r.pre.is_empty() && r.moves.is_empty() && r.post.is_empty()));
        }
    }
    seq.retain(|q| !off.contains(&q.cell));
    for q in seq.iter_mut() { if let Some(t) = retok.get(&q.cell) { q.tok = t.clone(); } }
}

#[cfg(test)]
mod join_tests {
    use super::*;
    use crate::data::Group;
    fn build(a: &[&str], b: &[&str]) -> (Vec<Seg>, Vec<SeqItem>) {
        let g = |m: &[&str]| vec![Group("l".into(), m.iter().map(|x| x.to_string()).collect(), 1, vec![], vec![])];
        let (la, sa) = layout(&name_triggers(&g(a), &[], false), 0);
        let n: usize = la.rows.iter().map(|r| r.pre.len() + r.moves.len() + r.post.len()).sum();
        let (lb, sb) = layout(&name_triggers(&g(b), &[], false), n);
        let m: usize = lb.rows.iter().map(|r| r.pre.len() + r.moves.len() + r.post.len()).sum();
        let seq: Vec<SeqItem> = sa.into_iter().chain(sb).collect();
        (vec![Seg { title: "a".into(), gold: true, layout: la }, Seg { title: "b".into(), gold: true, layout: lb }], { let _ = m; seq })
    }
    #[test]
    fn turns_in_between_are_ignored_only_when_harmless() {
        let (mut out, mut seq) = build(&["U", "y"], &["U'", "R"]);
        cancel_joins(&mut out, &mut seq, &[(0, 2), (2, 4)]);
        assert_eq!(seq.iter().map(|q| q.tok.as_str()).collect::<Vec<_>>(), ["y", "R"]);
        let (mut out, mut seq) = build(&["U", "x"], &["U'", "R"]);
        cancel_joins(&mut out, &mut seq, &[(0, 2), (2, 4)]);
        assert_eq!(seq.len(), 4);
    }
    #[test]
    fn cancelling_chains_collapse_completely() {
        let (mut out, mut seq) = build(&["U", "U'", "L'", "U", "L"], &["L'", "U'", "L"]);
        cancel_joins(&mut out, &mut seq, &[(0, 5), (5, 8)]);
        assert!(seq.is_empty(), "{:?}", seq.iter().map(|q| q.tok.clone()).collect::<Vec<_>>());
        assert!(out.iter().all(|s| s.layout.rows.iter().all(|r| r.moves.iter().all(|c| c.off))));
    }
    #[test]
    fn free_moves_merge() {
        let (mut out, mut seq) = build(&["U2"], &["U", "R"]);
        out[0].gold = false; out[1].gold = false;
        cancel_joins(&mut out, &mut seq, &[(0, 1), (1, 3)]);
        assert_eq!(seq.iter().map(|q| q.tok.as_str()).collect::<Vec<_>>(), ["U'", "R"]);
        let (mut out, mut seq) = build(&["U2"], &["U", "R"]);   // inside algorithms nothing merges
        cancel_joins(&mut out, &mut seq, &[(0, 1), (1, 3)]);
        assert_eq!(seq.len(), 3);
    }
    #[test]
    fn free_turns_merge() {
        let (mut out, mut seq) = build(&["y'", "y'"], &["y", "y2", "R"]);
        out[0].gold = false; out[1].gold = false;
        cancel_joins(&mut out, &mut seq, &[(0, 2), (2, 5)]);
        assert_eq!(seq.iter().map(|q| q.tok.as_str()).collect::<Vec<_>>(), ["y", "R"]);   // y' y' y y2 = three + three + one + two = y
    }
    #[test]
    fn joins_cancel() {
        let (mut out, mut seq) = build(&["R", "U", "R'", "U"], &["U'", "F", "U2"]);
        cancel_joins(&mut out, &mut seq, &[(0, 4), (4, 7)]);
        let toks: Vec<&str> = seq.iter().map(|q| q.tok.as_str()).collect();
        assert_eq!(toks, ["R", "U", "R'", "F", "U2"]);
        assert!(out[0].layout.rows[0].moves[3].off && out[1].layout.rows[0].moves[0].off);
        // a chain of undoing pairs, and a pair that does not undo (U then U2) is left alone
        let (mut out, mut seq) = build(&["R", "U"], &["U'", "R'", "F"]);
        cancel_joins(&mut out, &mut seq, &[(0, 2), (2, 5)]);
        assert_eq!(seq.iter().map(|q| q.tok.as_str()).collect::<Vec<_>>(), ["F"]);
        let (mut out, mut seq) = build(&["R", "U"], &["U2", "F"]);
        cancel_joins(&mut out, &mut seq, &[(0, 2), (2, 4)]);
        assert_eq!(seq.len(), 4);
    }
}
