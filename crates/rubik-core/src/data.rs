//! data.json: methods (sets), stages, cases, rules, colour scheme, colours, texts and named triggers.
//! Everything the app shows or decides comes from here; the rules in force for a stage are the closure
//! (data "implicacoes") of root rules ∪ set rules ∪ stage rules.

use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::{BTreeSet, HashMap};

/// One line group of an algorithm as stored in data.json: [kind, moves, repeat, before, after].
/// kind "(" = a named sequence (or any bracketed group before naming), "[" = repeated group, "{" = braced group, "-" = one line
/// without brackets, "l" = loose moves.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Group(pub String, pub Vec<String>, pub u32, #[serde(default)] pub Vec<String>, #[serde(default)] pub Vec<String>);

impl Group {
    pub fn is_bracket(&self) -> bool { self.0 == "(" || self.0 == "{" || self.0 == "[" }
}

/// Picture of a case: 3D list of stickers (F2L style) or the flat top view (OLL / PLL style).
#[derive(Clone, Debug)]
pub enum Diagram {
    Persp(Vec<([i8; 3], [i8; 3], char)>),
    Flat(Flat),
}

#[derive(Clone, Debug, Deserialize, serde::Serialize, PartialEq)]
pub struct Flat {
    pub up: Vec<Vec<String>>,
    pub back: Vec<String>,
    pub front: Vec<String>,
    pub left: Vec<String>,
    pub right: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Case {
    pub t: String,
    pub g: Vec<Group>,
    pub d: Diagram,
    pub o: i64,
    pub p: bool,
    pub gi: Option<i64>,
    pub gn: Option<String>,
    /// main group (place, name) that repeats the case: it is listed there and also in its own group
    pub gp: Option<(i64, String)>,
    pub rules: Vec<String>,
    /// the stickers of the flat picture the cube must match ("1"), only for cases that mark them in a main group
    pub obs: Option<Flat>,
    /// every sticker of the case's own pieces (the pair) with its real colour, also those the picture hides
    pub par: Vec<([i8; 3], [i8; 3], char)>,
}

#[derive(Clone, Debug)]
pub struct Stage {
    pub name: String,
    pub rules: Vec<String>,
    pub objective: String,
    pub cases: Vec<Case>,
    /// composite cards of a main group (indexed after the cases): shown and simulated, never counted as cases
    pub composites: Vec<Case>,
    /// the objective of each look (main group, by its place `gp`), the last one being the stage's; empty without looks
    pub looks: Vec<String>,
}

impl Stage {
    /// what card `i` shows: a case, or after them a composite card
    pub fn card(&self, i: usize) -> Option<&Case> { self.cases.get(i).or_else(|| self.composites.get(i - self.cases.len())) }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Intuitive { pub objetivo: String, pub nome: String }

#[derive(Clone, Debug, Deserialize, serde::Serialize)]
pub struct Origin { pub texto: Option<String>, pub url: Option<String>, pub nota: Option<String>, pub curto: Option<String> }

#[derive(Clone, Debug)]
pub struct Method {
    pub id: String,
    pub name: String,
    /// short name for the case buttons (the name when the data gives none)
    pub abbr: String,
    pub order: i64,
    pub default: bool,
    /// does not cover every stage of the cube: listed after the complete methods
    pub partial: bool,
    pub origin: Vec<(String, Origin)>,
    pub rules: Vec<String>,
    pub intuitive: Vec<Intuitive>,
    pub stages: Vec<Stage>,
}

impl Method {
    /// the same method with only the main cases (field p) in each stage that marks some; a stage that marks none keeps all.
    /// Its own id, so caches built per method (Algs) keep both versions apart
    pub fn main_only(&self) -> Method {
        let mut m = self.clone();
        m.id = format!("{}#principais", self.id);
        for st in &mut m.stages { if st.cases.iter().any(|c| c.p) { st.cases.retain(|c| c.p); } }
        m
    }
}

#[derive(Clone, Debug)]
pub struct Trigger { pub name: String, pub seq: Vec<String> }

/// two moves (a wide turn and the face it carries, about one axis) that together turn only a central slice
#[derive(Clone, Debug, PartialEq)]
pub struct Slice { pub name: String, pub a: String, pub b: String }

#[derive(Clone, Debug)]
pub struct Data {
    pub root_rules: Vec<String>,
    pub implications: HashMap<String, Vec<String>>,
    /// face -> colour letter (U, D, F, B, R, L)
    pub scheme: HashMap<char, char>,
    /// colour code -> css colour (Y W R O G B g l corpo)
    pub colours: HashMap<String, String>,
    pub texts: HashMap<String, String>,
    pub triggers: Vec<Trigger>,
    pub slices: Vec<Slice>,
    pub methods: Vec<Method>,
}

fn s(v: &Value) -> String { v.as_str().unwrap_or("").to_string() }
fn strs(v: Option<&Value>) -> Vec<String> {
    v.and_then(|x| x.as_array()).map(|a| a.iter().map(s).collect()).unwrap_or_default()
}
fn v3(v: &Value) -> [i8; 3] {
    let a = v.as_array().expect("vector");
    [a[0].as_i64().unwrap() as i8, a[1].as_i64().unwrap() as i8, a[2].as_i64().unwrap() as i8]
}

fn diagram(v: &Value) -> Diagram {
    if let Some(list) = v.as_array() {
        Diagram::Persp(list.iter().map(|e| {
            let a = e.as_array().unwrap();
            (v3(&a[0]), v3(&a[1]), a[2].as_str().unwrap().chars().next().unwrap())
        }).collect())
    } else {
        Diagram::Flat(serde_json::from_value(v.clone()).expect("flat picture"))
    }
}

fn case(v: &Value) -> Case {
    let o = v.as_object().unwrap();
    Case {
        t: s(&o["t"]),
        g: serde_json::from_value(o["g"].clone()).expect("groups"),
        d: diagram(&o["d"]),
        o: o.get("o").and_then(|x| x.as_i64()).unwrap_or(0),
        p: o.get("p").map(|x| x.as_bool().unwrap_or(x.as_i64().unwrap_or(0) != 0)).unwrap_or(false),
        gi: o.get("gi").and_then(|x| x.as_i64()),
        gn: o.get("gn").and_then(|x| x.as_str()).map(|x| x.to_string()),
        gp: o.get("gp").and_then(|x| x.as_i64()).map(|k| (k, s(&o["gpn"]))),
        rules: strs(o.get("rules")),
        obs: o.get("obs").map(|x| serde_json::from_value(x.clone()).expect("obs")),
        par: o.get("par").and_then(|x| x.as_array()).map(|a| a.iter().map(|e| { let v = |i: usize| -> [i8; 3] { let q = e[i].as_array().unwrap(); [q[0].as_i64().unwrap() as i8, q[1].as_i64().unwrap() as i8, q[2].as_i64().unwrap() as i8] }; (v(0), v(1), s(&e[2]).chars().next().unwrap_or('g')) }).collect()).unwrap_or_default(),
    }
}

impl Data {
    pub fn parse(json: &str) -> Result<Data, String> {
        let root: Map<String, Value> = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let mut methods = vec![];
        for (id, v) in &root {
            let Some(o) = v.as_object() else { continue };
            let Some(algs) = o.get("algs").and_then(|x| x.as_object()) else { continue };
            let stages = algs.iter().map(|(name, a)| Stage {
                name: name.clone(),
                rules: strs(a.get("rules")),
                objective: a.get("objetivo").map(s).unwrap_or_default(),
                cases: a["casos"].as_array().unwrap().iter().map(case).collect(),
                composites: a.get("compostos").and_then(|x| x.as_array()).map(|x| x.iter().map(case).collect()).unwrap_or_default(),
                looks: strs(a.get("olhares")),
            }).collect();
            let origin = o.get("origem").and_then(|x| x.as_object()).map(|m| m.iter()
                .map(|(k, v)| (k.clone(), serde_json::from_value(v.clone()).unwrap_or(Origin { texto: None, url: None, nota: None, curto: None })))
                .collect()).unwrap_or_default();
            methods.push(Method {
                id: id.clone(),
                name: o.get("nome").map(s).unwrap_or_default(),
                abbr: o.get("abrev").map(s).unwrap_or_else(|| o.get("nome").map(s).unwrap_or_default()),
                order: o.get("ordem").and_then(|x| x.as_i64()).unwrap_or(0),
                default: o.get("padrao").and_then(|x| x.as_bool()).unwrap_or(false),
                partial: o.get("parcial").and_then(|x| x.as_bool()).unwrap_or(false),
                origin,
                rules: strs(o.get("rules")),
                intuitive: o.get("intuitivas").map(|x| serde_json::from_value(x.clone()).unwrap_or_default()).unwrap_or_default(),
                stages,
            });
        }
        methods.sort_by_key(|m| (m.partial, m.order));      // the complete methods first, then the partial ones
        let scheme = root.get("esquema").and_then(|x| x.as_object()).map(|m| m.iter()
            .map(|(k, v)| (k.chars().next().unwrap(), s(v).chars().next().unwrap())).collect()).unwrap_or_default();
        let colours = root.get("cores").and_then(|x| x.as_object()).map(|m| m.iter().map(|(k, v)| (k.clone(), s(v))).collect()).unwrap_or_default();
        let texts = root.get("textos").and_then(|x| x.get("app")).and_then(|x| x.as_object())
            .map(|m| m.iter().map(|(k, v)| (k.clone(), match v { Value::String(t) => t.clone(), other => other.to_string() })).collect())
            .unwrap_or_default();
        let implications = root.get("implicacoes").and_then(|x| x.as_object())
            .map(|m| m.iter().map(|(k, v)| (k.clone(), strs(Some(v)))).collect()).unwrap_or_default();
        let mut triggers: Vec<Trigger> = root.get("gatilhos").and_then(|x| x.get("lista")).and_then(|x| x.as_array())
            .map(|a| a.iter().map(|t| Trigger { name: s(&t["nome"]), seq: s(&t["seq"]).split_whitespace().map(|x| x.to_string()).collect() }).collect())
            .unwrap_or_default();
        // the left-hand version of every named sequence: its mirror, named "<name> esquerda" (unless the data already has it)
        let mirrors: Vec<Trigger> = triggers.iter()
            .map(|t| Trigger { name: format!("{} esquerda", t.name), seq: t.seq.iter().map(|m| mirror_move(m)).collect() })
            .filter(|m| !triggers.iter().any(|t| t.seq == m.seq))
            .collect();
        for m in mirrors { if !triggers.iter().any(|t| t.seq == m.seq) { triggers.push(m); } }
        triggers.sort_by(|a, b| b.seq.len().cmp(&a.seq.len()));           // stable: the longest first, then data order
        let slices = root.get("centrais").and_then(|x| x.as_object()).map(|m| m.iter().flat_map(|(name, pairs)| {
            strs(Some(pairs)).into_iter().filter_map(move |p| p.split_once(' ').map(|(a, b)| Slice { name: name.clone(), a: a.to_string(), b: b.to_string() }))
        }).collect()).unwrap_or_default();
        Ok(Data { root_rules: strs(root.get("rules")), implications, scheme, colours, texts, triggers, slices, methods })
    }

    /// texts of the interface (data "textos.app"); {name} placeholders filled from `vars`
    pub fn tx(&self, key: &str, vars: &[(&str, String)]) -> String {
        let raw = self.texts.get(key).cloned().unwrap_or_else(|| key.to_string());
        let mut out = String::new();
        let mut rest = raw.as_str();
        while let Some(i) = rest.find('{') {
            out.push_str(&rest[..i]);
            let after = &rest[i + 1..];
            if let Some(j) = after.find('}') {
                let name = &after[..j];
                if name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                    out.push_str(&vars.iter().find(|(n, _)| *n == name).map(|(_, v)| v.clone()).unwrap_or_default());
                    rest = &after[j + 1..];
                    continue;
                }
            }
            out.push('{');
            rest = after;
        }
        out.push_str(rest);
        out
    }

    pub fn closure(&self, list: &[String]) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let mut todo: Vec<String> = list.to_vec();
        while let Some(r) = todo.pop() {
            if !out.insert(r.clone()) { continue; }
            if let Some(more) = self.implications.get(&r) { todo.extend(more.iter().cloned()); }
        }
        out
    }

    pub fn default_method(&self) -> usize { self.methods.iter().position(|m| m.default).unwrap_or(0) }
    pub fn face_colour(&self, face: char) -> char { *self.scheme.get(&face).unwrap_or(&'g') }
}

/// Rules in force for the method in use: per stage, and with no stage selected (root rules only).
#[derive(Clone, Debug, Default)]
pub struct Rules {
    pub free: BTreeSet<String>,
    pub stage: HashMap<String, BTreeSet<String>>,
}

impl Rules {
    pub fn for_method(d: &Data, m: &Method) -> Rules {
        let free = d.closure(&d.root_rules);
        let stage = m.stages.iter().map(|st| {
            let mut all = d.root_rules.clone();
            all.extend(m.rules.iter().cloned());
            all.extend(st.rules.iter().cloned());
            (st.name.clone(), d.closure(&all))
        }).collect();
        Rules { free, stage }
    }
    /// has(stage, rule): with no stage, only the root rules hold
    pub fn has(&self, stage: Option<&str>, rule: &str) -> bool {
        match stage {
            Some(k) => self.stage.get(k).map(|s| s.contains(rule)).unwrap_or(false),
            None => self.free.contains(rule),
        }
    }
}

/// a move as seen in a mirror (left hand): the faces R and L swap and every turn changes direction (R U R' U' -> L' U' L U)
pub fn mirror_move(m: &str) -> String {
    let (base, sfx) = match m.strip_suffix('\'') { Some(b) => (b, "'"), None => match m.strip_suffix('2') { Some(b) => (b, "2"), None => (m, "") } };
    let base = match base { "R" => "L", "L" => "R", "r" => "l", "l" => "r", "Rw" => "Lw", "Lw" => "Rw", b => b };
    let sfx = match sfx { "" => "'", "'" => "", other => other };
    format!("{base}{sfx}")
}
