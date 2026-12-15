//! Architecture maps: parse the YAML definition and derive the logical model from it.
//!
//! A map holds what the user decides beforehand: modules and their components, the rules that
//! govern them, where each module sits on the board, where the code meets the outside, which
//! chains of files are pipelines, and where its measurements are. What a project's own tools
//! want to read off the map goes under `meta`, which is passed on untouched.

use std::collections::{BTreeSet, HashSet};
use std::fmt;

use indexmap::IndexMap;
use regex::Regex;
use serde_json::{json, Map, Value};

use crate::patterns::{clean_path, key_regex, shape_names, Glob, Names, KEY_SHAPE, NAME_SHAPES};
use crate::value::{from_yaml, get, given, show, strings, text};

pub const ANALYZED_LANGUAGES: [&str; 3] = ["python", "typescript", "css"];
const DEFAULT_IGNORE: [&str; 5] = ["**/__pycache__/**", "**/.venv/**", "**/venv/**", "**/node_modules/**", "**/.git/**"];
const COMPONENT_KINDS: [&str; 3] = ["file", "class", "function"];
pub const LIMIT_KEYS: [&str; 3] = ["file_lines", "function_lines", "complexity"];
/// For a module that names no zone: drawn with no frame around it.
const DEFAULT_ZONE: &str = "default";
const TOP_KEYS: &[&str] = &["name", "modules", "zones", "rules", "links", "pins", "pipelines", "measurements", "ignore", "roots", "notes", "meta"];
const MODULE_KEYS: &[&str] = &["id", "label", "zone", "lang", "folder", "entry", "components", "at", "size", "meta"];
const RULE_KEYS: &[&str] = &[
    "imports", "external_deny", "shape", "forbid_files", "forbid_imports", "single_use", "subclasses", "one_building", "limits", "pinned", "visible_to",
];
const PIPELINE_KEYS: &[&str] = &["id", "label", "input", "runner", "stages", "files", "meta"];
const STAGE_KEYS: &[&str] = &["id", "file", "meta"];
const PIN_KEYS: &[&str] = &["id", "label", "way", "file", "module", "side", "meta"];
const LINK_KEYS: &[&str] = &["from", "to", "match"];
const SELECTOR_KEYS: &[&str] = &["export", "function", "class", "decorated"];
const SELECTOR_KINDS: [&str; 3] = ["export", "function", "class"];
/// What a `kind:id` can name.
pub const REFERENCE_KINDS: [&str; 5] = ["file", "module", "pin", "pipeline", "stage"];

/// The map is invalid. `problems` lists every problem found, not just the first.
#[derive(Debug, Clone)]
pub struct MapError {
    pub problems: Vec<String>,
}

impl fmt::Display for MapError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.problems.join("; "))
    }
}

impl std::error::Error for MapError {}

pub type Point = [i64; 2];

/// A district. It is exactly one folder, with everything in it, so no folder is ever split.
#[derive(Debug, Clone)]
pub struct Module {
    pub id: String,
    pub label: String,
    pub zone: String,
    pub lang: String,
    pub folder: String,
    pub components: IndexMap<String, Names>,
    pub at: Point,
    pub size: Point,
    /// A public API: an import through it counts as importing it, not what it re-exports.
    pub entry: bool,
    pub meta: Value,
    /// Whether anything reads its language: one of the built-in ones, or one that facts were given for.
    pub scanned: bool,
}

impl Module {
    pub fn analyzed(&self) -> bool {
        self.scanned
    }

    pub fn directories(&self) -> Vec<&str> {
        self.folder.split('/').collect()
    }

    pub fn owns(&self, path: &str) -> bool {
        path.strip_prefix(self.folder.as_str()).is_some_and(|rest| rest.starts_with('/'))
    }

    /// Whether a Python file is in a `_folder`: a module's own workings, which its name rules don't cover.
    pub fn is_internal(&self, path: &str) -> bool {
        if !path.ends_with(".py") {
            return false;
        }
        let inside = path.strip_prefix(&format!("{}/", self.folder)).unwrap_or(path);
        let parts: Vec<&str> = inside.split('/').collect();
        parts[..parts.len() - 1].iter().any(|part| part.starts_with('_'))
    }
}

#[derive(Debug, Clone, Default)]
pub struct ShapeRule {
    pub max_classes: Option<i64>,
    pub max_functions: Option<i64>,
}

/// A file matching `main` and the files matching `parts`, a path from its folder, are drawn as one building.
#[derive(Debug, Clone)]
pub struct OneBuilding {
    pub main: Vec<Names>,
    pub parts: Names,
}

/// Where the code meets the outside: a way in is what an outside system calls, a way out is what calls one. It is one file, or a whole module.
#[derive(Debug, Clone)]
pub struct Pin {
    pub id: String,
    pub label: String,
    pub way: String,
    /// The side of its zone it is drawn beyond: top, bottom, left or right.
    pub side: String,
    pub file: Option<String>,
    pub module: Option<String>,
    pub meta: Value,
}

#[derive(Debug, Clone)]
pub struct Stage {
    pub id: String,
    pub file: String,
    pub meta: Value,
}

/// A chain of stages run in order. A stage is one file. Paths are from the codebase root.
#[derive(Debug, Clone)]
pub struct Pipeline {
    pub id: String,
    pub label: String,
    /// In the order they run.
    pub stages: Vec<Stage>,
    /// The pin what it processes comes in by.
    pub input: Option<String>,
    /// What runs the stages in order.
    pub runner: Option<String>,
    /// What else it is made of, by a role the project names.
    pub files: IndexMap<String, Vec<String>>,
    pub meta: Value,
}

impl Pipeline {
    /// Its stages' files and its runner: what runs when it does.
    pub fn runs(&self) -> Vec<&str> {
        self.stages.iter().map(|stage| stage.file.as_str()).chain(self.runner.as_deref()).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectorKind {
    Export,
    Function,
    Class,
}

/// Which names of a file take part in a link, and the key each stands for.
#[derive(Debug, Clone)]
pub struct Selector {
    pub kind: SelectorKind,
    pub pattern: Regex,
    /// With one of these decorators, or with any or none when empty.
    pub decorated: HashSet<String>,
}

/// A use that imports don't show. It is permitted like an import; with selectors, names on both sides are matched by key.
#[derive(Debug, Clone)]
pub struct Link {
    pub source: String,
    pub target: String,
    pub matching: Option<(Selector, Selector)>,
}

/// What a `kind:id` names: `pipeline:matching`, `module:services`, `file:app/**`. `pipeline:*` is every pipeline.
#[derive(Debug, Clone)]
pub struct Reference {
    pub kind: String,
    pub id: String,
    /// For a file, whose id is a glob.
    pub pattern: Option<Glob>,
}

impl fmt::Display for Reference {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}:{}", self.kind, self.id)
    }
}

/// Only the importers named, and its own district, may import a file matching `pattern`.
#[derive(Debug, Clone)]
pub struct VisibleTo {
    pub pattern: Glob,
    pub only: Vec<Reference>,
    pub why: String,
}

#[derive(Debug, Clone)]
pub struct Forbidden {
    pub pattern: Glob,
    pub why: String,
}

#[derive(Debug, Clone)]
pub struct ArchMap {
    pub name: String,
    pub roots: Vec<String>,
    pub ignore: Vec<Glob>,
    pub modules: IndexMap<String, Module>,
    pub allowed_imports: IndexMap<String, BTreeSet<String>>,
    pub denied_external: IndexMap<String, Vec<String>>,
    pub shapes: IndexMap<String, ShapeRule>,
    pub limits: IndexMap<String, i64>,
    pub zones: Vec<String>,
    pub zone_areas: IndexMap<String, (Point, Point)>,
    pub forbid_files: Vec<Forbidden>,
    pub forbid_imports: IndexMap<String, Vec<Forbidden>>,
    pub single_use: IndexMap<String, (String, i64)>,
    pub links: Vec<Link>,
    /// Base class to name patterns, in every module.
    pub subclasses: IndexMap<String, Names>,
    pub one_building: IndexMap<String, OneBuilding>,
    pub notes: Vec<Value>,
    pub pipelines: Vec<Pipeline>,
    pub visible_to: Vec<VisibleTo>,
    pub pins: Vec<Pin>,
    /// Modules whose every file is a pin's.
    pub pinned: HashSet<String>,
    /// Globs of the files the project writes its measured numbers to.
    pub measurements: Vec<String>,
    pub meta: Value,
}

impl ArchMap {
    /// Counts modules in these languages as scanned, because facts were given for them from outside.
    pub fn also_scanned<'a>(&mut self, languages: impl IntoIterator<Item = &'a str>) {
        let languages: HashSet<&str> = languages.into_iter().collect();
        for module in self.modules.values_mut() {
            module.scanned |= languages.contains(module.lang.as_str());
        }
    }

    pub fn is_ignored(&self, path: &str) -> bool {
        self.ignore.iter().any(|glob| glob.matches(path))
    }

    /// The districts holding a path. Folders never overlap, so there is at most one.
    pub fn owner_of(&self, path: &str) -> Option<&Module> {
        self.modules.values().find(|module| module.owns(path))
    }

    /// The logical model, as the board reads it: zones, modules with their component patterns, what may use what, and notes.
    pub fn logical_graph(&self) -> Value {
        let mut nodes = Vec::new();
        let mut edges = Vec::new();
        for zone in &self.zones {
            let (at, size) = match self.zone_areas.get(zone) {
                Some((at, size)) => (json!(at), json!(size)),
                None => (Value::Null, Value::Null),
            };
            nodes.push(json!({"id": format!("zone:{zone}"), "kind": "zone", "label": zone, "parent": null, "at": at, "size": size}));
        }
        for module in self.modules.values() {
            let zone = format!("zone:{}", module.zone);
            nodes.push(json!({
                "id": module.id, "kind": "module", "label": or_id(&module.label, &module.id), "parent": zone, "lang": module.lang,
                "analyzed": module.analyzed(), "folder": module.folder, "at": module.at, "size": module.size, "zone": module.zone,
                "entry": module.entry, "pinned": self.pinned.contains(&module.id), "meta": module.meta,
            }));
            edges.push(json!({"source": zone, "target": module.id, "kind": "contains"}));
            for (kind, names) in &module.components {
                let id = format!("{}#{kind}", module.id);
                let pattern = names.either();
                nodes.push(json!({"id": id, "kind": "component", "label": or_id(&pattern, &id), "parent": module.id, "component": kind, "pattern": pattern}));
                edges.push(json!({"source": module.id, "target": id, "kind": "contains"}));
            }
        }
        for (source, targets) in &self.allowed_imports {
            for target in targets {
                edges.push(json!({"source": source, "target": target, "kind": "permits"}));
            }
        }
        for (i, note) in self.notes.iter().enumerate() {
            let id = format!("note:{i}");
            nodes.push(json!({"id": id, "kind": "note", "label": id, "parent": null, "text": note["text"], "at": note["at"], "to": note["to"]}));
        }
        json!({"nodes": nodes, "edges": edges})
    }
}

fn or_id<'a>(label: &'a str, id: &'a str) -> &'a str {
    if label.is_empty() { id } else { label }
}

type Entry = Map<String, Value>;

/// What the project's own tools read off the map. Passed on as it is, and never interpreted.
fn meta(entry: &Entry, place: &str, problems: &mut Vec<String>) -> Value {
    match get(entry, "meta") {
        None => json!({}),
        Some(Value::Object(meta)) => Value::Object(meta.clone()),
        Some(_) => {
            problems.push(format!("{place}: `meta` must be a mapping"));
            json!({})
        }
    }
}

fn unknown_keys<'a>(keys: impl Iterator<Item = &'a String>, known: &[&str], place: &str, problems: &mut Vec<String>) -> bool {
    let unknown: BTreeSet<&str> = keys.map(String::as_str).filter(|key| !known.contains(key)).collect();
    if unknown.is_empty() {
        return false;
    }
    problems.push(format!("{place}: unknown keys {}; use {}", unknown.into_iter().collect::<Vec<_>>().join(", "), known.join(", ")));
    true
}

fn pair(value: Option<&Value>, default: Point) -> Result<Point, String> {
    match value {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Array(items)) if items.len() == 2 && items.iter().all(|item| item.is_i64()) => {
            Ok([items[0].as_i64().unwrap_or(0), items[1].as_i64().unwrap_or(0)])
        }
        Some(other) => Err(format!("expected [x, y], got {}", show(other))),
    }
}

fn overlap(at_a: Point, size_a: Point, at_b: Point, size_b: Point) -> bool {
    at_a[0] < at_b[0] + size_b[0] && at_b[0] < at_a[0] + size_a[0] && at_a[1] < at_b[1] + size_b[1] && at_b[1] < at_a[1] + size_a[1]
}

fn point(value: Option<&Value>) -> Result<Value, String> {
    match value {
        Some(Value::Array(items)) if items.len() == 2 && items.iter().all(Value::is_number) => Ok(Value::Array(items.clone())),
        other => Err(format!("expected [x, y], got {}", show(other.unwrap_or(&Value::Null)))),
    }
}

/// Reads `{text, at, to}`: a label at `at`, a dashed line on to `to`, or both.
fn notes(value: &Value, problems: &mut Vec<String>) -> Vec<Value> {
    let Value::Array(entries) = value else {
        problems.push("`notes` must be a list".to_string());
        return Vec::new();
    };
    let mut found = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        let Value::Object(entry) = entry else {
            problems.push(format!("notes[{i}]: must be a mapping"));
            continue;
        };
        let read = || -> Result<Value, String> {
            let at = point(entry.get("at"))?;
            let to = if entry.contains_key("to") { point(entry.get("to"))? } else { Value::Null };
            Ok(json!({"text": get(entry, "text").map(text).unwrap_or_default(), "at": at, "to": to}))
        };
        match read() {
            Err(problem) => problems.push(format!("notes[{i}]: {problem}")),
            Ok(note) => {
                if note["text"] == "" && note["to"].is_null() {
                    problems.push(format!("notes[{i}]: needs a `text` or a `to`"));
                }
                found.push(note);
            }
        }
    }
    found
}

fn as_list(value: &Value) -> Vec<&Value> {
    match value {
        Value::Array(items) => items.iter().collect(),
        other => vec![other],
    }
}

/// Reads a list of `{glob, except, why}`. The reason is required: it's what the developer will read.
fn forbidden(value: &Value, place: &str, problems: &mut Vec<String>) -> Vec<Forbidden> {
    let mut found = Vec::new();
    for entry in as_list(value) {
        match entry.as_object().and_then(|entry| Some((entry, get(entry, "glob")?, get(entry, "why")?))) {
            Some((entry, glob, why)) => {
                let pattern = match get(entry, "except") {
                    Some(except) => Glob::except(&text(glob), &text(except)),
                    None => Glob::new(&text(glob)),
                };
                found.push(Forbidden { pattern, why: text(why) });
            }
            None => problems.push(format!("{place}: each entry needs a `glob` and a `why`")),
        }
    }
    found
}

fn file(value: Option<&Value>) -> Option<String> {
    value.filter(|value| given(Some(value))).map(|value| clean_path(&text(value)))
}

/// Reads a list of `{id, label, way, file or module, side}`.
fn pins(value: &Value, modules: &IndexMap<String, Module>, problems: &mut Vec<String>) -> Vec<Pin> {
    let Value::Array(entries) = value else {
        problems.push("`pins` must be a list".to_string());
        return Vec::new();
    };
    let mut found: Vec<Pin> = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        let Some(entry) = entry.as_object().filter(|entry| entry.contains_key("id")) else {
            problems.push(format!("pins[{i}]: needs an `id`"));
            continue;
        };
        let id = text(&entry["id"]);
        let way = entry.get("way").and_then(Value::as_str).unwrap_or("");
        let side = match entry.get("side") {
            Some(side) => side.as_str().unwrap_or(""),
            None => way,
        };
        let drawn = match side {
            "in" | "top" => Some("top"),
            "out" | "bottom" => Some("bottom"),
            "left" => Some("left"),
            "right" => Some("right"),
            _ => None,
        };
        let place = format!("pin {id}");
        if found.iter().any(|pin| pin.id == id) {
            problems.push(format!("{place}: duplicate id"));
        } else if unknown_keys(entry.keys(), PIN_KEYS, &place, problems) {
        } else if way != "in" && way != "out" {
            problems.push(format!("{place}: `way` is in or out"));
        } else if drawn.is_none() || ((side == "in" || side == "out") && entry.contains_key("side")) {
            problems.push(format!("{place}: `side` is top, bottom, left or right"));
        } else if get(entry, "file").is_some() == get(entry, "module").is_some() {
            problems.push(format!("{place}: needs a `file` or a `module`, and not both"));
        } else if get(entry, "module").is_some_and(|module| !modules.contains_key(&text(module))) {
            problems.push(format!("{place}: unknown module {}", text(&entry["module"])));
        } else {
            found.push(Pin {
                label: entry.get("label").map(text).unwrap_or_else(|| id.clone()),
                way: way.to_string(),
                side: drawn.unwrap_or("top").to_string(),
                file: file(entry.get("file")),
                module: get(entry, "module").map(text),
                meta: meta(entry, &place, problems),
                id,
            });
        }
    }
    found
}

/// Reads the pipelines. What the map alone can settle is settled here: a file is a stage or a runner of one pipeline.
fn pipelines(value: &Value, pins: &[Pin], problems: &mut Vec<String>) -> Vec<Pipeline> {
    let Value::Array(entries) = value else {
        problems.push("`pipelines` must be a list".to_string());
        return Vec::new();
    };
    let mut found: Vec<Pipeline> = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        let Some(entry) = entry.as_object().filter(|entry| entry.contains_key("id")) else {
            problems.push(format!("pipelines[{i}]: needs an `id`"));
            continue;
        };
        let id = text(&entry["id"]);
        let place = format!("pipeline {id}");
        if found.iter().any(|pipeline| pipeline.id == id) {
            problems.push(format!("{place}: duplicate id"));
            continue;
        }
        unknown_keys(entry.keys(), PIPELINE_KEYS, &place, problems);
        let stage_entries: Vec<&Entry> = match entry.get("stages") {
            Some(Value::Array(stages)) => stages.iter().filter_map(Value::as_object).filter(|s| get(s, "id").is_some() && get(s, "file").is_some()).collect(),
            _ => Vec::new(),
        };
        if stage_entries.is_empty() || Some(stage_entries.len()) != entry.get("stages").and_then(Value::as_array).map(Vec::len) {
            problems.push(format!("{place}: `stages` must be a non-empty list of `{{id, file}}`"));
            continue;
        }
        for stage in &stage_entries {
            unknown_keys(stage.keys(), STAGE_KEYS, &format!("stage {}", text(&stage["id"])), problems);
        }
        let input = get(entry, "input").map(text);
        if let Some(input) = &input {
            if !pins.iter().any(|pin| &pin.id == input && pin.way == "in") {
                problems.push(format!("{place}: its `input`, {input}, is no pin that is a way in"));
            }
        }
        let roles = match get(entry, "files") {
            None => Map::new(),
            Some(Value::Object(roles)) => roles.clone(),
            Some(_) => {
                problems.push(format!("{place}: `files` must map a role to its files"));
                Map::new()
            }
        };
        let stages = stage_entries
            .iter()
            .map(|stage| {
                let stage_id = text(&stage["id"]);
                Stage { file: clean_path(&text(&stage["file"])), meta: meta(stage, &format!("stage {stage_id}"), problems), id: stage_id }
            })
            .collect();
        let mut files = IndexMap::new();
        let mut unreadable = None;
        for (role, paths) in &roles {
            match strings(Some(paths)) {
                Ok(paths) => {
                    files.insert(role.clone(), paths.iter().map(|path| clean_path(path)).collect());
                }
                Err(problem) => unreadable = Some(problem),
            }
        }
        if let Some(problem) = unreadable {
            problems.push(format!("{place}: {problem}"));
            continue;
        }
        found.push(Pipeline {
            label: entry.get("label").map(text).unwrap_or_else(|| id.clone()),
            input,
            stages,
            runner: file(entry.get("runner")),
            files,
            meta: meta(entry, &place, problems),
            id,
        });
    }

    let stage_ids: Vec<&str> = found.iter().flat_map(|pipeline| pipeline.stages.iter().map(|stage| stage.id.as_str())).collect();
    let repeated: BTreeSet<&str> = stage_ids.iter().copied().filter(|id| stage_ids.iter().filter(|other| other == &id).count() > 1).collect();
    for id in repeated {
        problems.push(format!("stage {id}: duplicate id"));
    }
    let mut claimed: IndexMap<&str, &str> = IndexMap::new();
    for pipeline in &found {
        for path in pipeline.runs() {
            if let Some(other) = claimed.get(path) {
                problems.push(format!("{path} is named twice, in pipeline {other} and in {}: a file is a stage or a runner of one pipeline", pipeline.id));
            }
            claimed.insert(path, &pipeline.id);
        }
    }
    found
}

/// Reads `{export or function or class: pattern, decorated: [names]}`. With only `decorated`, it is every function so decorated.
fn selector(value: &Value, place: &str, problems: &mut Vec<String>) -> Option<Selector> {
    let Some(entry) = value.as_object().filter(|entry| !entry.is_empty()) else {
        problems.push(format!("{place}: needs one of {} with a name pattern, or `decorated`", SELECTOR_KINDS.join(", ")));
        return None;
    };
    if unknown_keys(entry.keys(), SELECTOR_KEYS, place, problems) {
        return None;
    }
    let kinds: Vec<&str> = SELECTOR_KINDS.into_iter().filter(|kind| entry.contains_key(*kind)).collect();
    if kinds.len() > 1 {
        problems.push(format!("{place}: names {}, use one", kinds.join(" and ")));
        return None;
    }
    let kind = kinds.first().copied().unwrap_or("function");
    let pattern = entry.get(kind).map(text).unwrap_or_else(|| "*".to_string());
    let shapes = Regex::new(r"\{\w*\}").expect("a fixed pattern");
    let unknown = shapes.find_iter(&pattern).any(|shape| shape.as_str() != KEY_SHAPE && !NAME_SHAPES.iter().any(|(name, _)| *name == shape.as_str()));
    if unknown || pattern.matches(KEY_SHAPE).count() > 1 {
        problems.push(format!("{place}: {pattern} can hold one {KEY_SHAPE}, and the name shapes {}", shape_names()));
        return None;
    }
    match strings(entry.get("decorated")) {
        Ok(decorated) => Some(Selector {
            kind: match kind {
                "export" => SelectorKind::Export,
                "class" => SelectorKind::Class,
                _ => SelectorKind::Function,
            },
            pattern: key_regex(&pattern),
            decorated: decorated.into_iter().collect(),
        }),
        Err(problem) => {
            problems.push(format!("{place}: {problem}"));
            None
        }
    }
}

/// Reads a list of `{from, to, match}`: `to` is one module or several, and `match` has a selector for each side.
fn links(value: &Value, modules: &IndexMap<String, Module>, problems: &mut Vec<String>) -> Vec<Link> {
    let Value::Array(entries) = value else {
        problems.push("`links` must be a list".to_string());
        return Vec::new();
    };
    let mut found = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        let place = format!("links[{i}]");
        let Some(entry) = entry.as_object().filter(|entry| get(entry, "from").is_some() && get(entry, "to").is_some()) else {
            problems.push(format!("{place}: needs a `from` and a `to`"));
            continue;
        };
        if unknown_keys(entry.keys(), LINK_KEYS, &place, problems) {
            continue;
        }
        let source = text(&entry["from"]);
        let targets = match strings(entry.get("to")) {
            Ok(targets) => targets,
            Err(problem) => {
                problems.push(format!("{place}: {problem}"));
                continue;
            }
        };
        let unknown: Vec<&String> = std::iter::once(&source).chain(&targets).filter(|module| !modules.contains_key(*module)).collect();
        for module in &unknown {
            problems.push(format!("{place}: unknown module {module}"));
        }
        let mut matching = None;
        if let Some(sides) = entry.get("match") {
            let both = sides.as_object().filter(|sides| sides.len() == 2 && sides.contains_key("from") && sides.contains_key("to"));
            let Some(sides) = both else {
                problems.push(format!("{place}: `match` needs a `from` and a `to`"));
                continue;
            };
            let here = selector(&sides["from"], &format!("{place}.match.from"), problems);
            let there = selector(&sides["to"], &format!("{place}.match.to"), problems);
            match (here, there) {
                (Some(here), Some(there)) => matching = Some((here, there)),
                _ => continue,
            }
        }
        if unknown.is_empty() {
            for target in targets.iter().filter(|target| **target != source) {
                found.push(Link { source: source.clone(), target: target.clone(), matching: matching.clone() });
            }
        }
    }
    found
}

fn kinds_shown(kinds: &[&str]) -> String {
    kinds.iter().map(|kind| format!("{kind}:…")).collect::<Vec<_>>().join(", ")
}

/// Reads `kind:id`, as in `pipeline:matching` or `file:app/**`.
fn reference(value: &str, place: &str, kinds: &[&str], problems: &mut Vec<String>) -> Option<Reference> {
    match value.split_once(':').filter(|(kind, id)| !id.is_empty() && kinds.contains(kind)) {
        Some(("file", id)) => Some(Reference { kind: "file".to_string(), id: clean_path(id), pattern: Some(Glob::new(id)) }),
        Some((kind, id)) => Some(Reference { kind: kind.to_string(), id: id.to_string(), pattern: None }),
        None => {
            problems.push(format!("{place}: {value} must be one of {}", kinds_shown(kinds)));
            None
        }
    }
}

/// Splits `kind:id` where the kind is one a measurement can be of.
pub fn split_reference(value: &str) -> Result<(&str, &str), String> {
    value
        .split_once(':')
        .filter(|(kind, _)| REFERENCE_KINDS.contains(kind))
        .ok_or_else(|| format!("{value} must be one of {}", kinds_shown(&REFERENCE_KINDS)))
}

/// Reads a list of `{glob, only, why}`: `only` names who may import it, as `pipeline:…`, `module:…` or `file:…`.
fn visible_to(value: &Value, modules: &IndexMap<String, Module>, pipelines: &[Pipeline], problems: &mut Vec<String>) -> Vec<VisibleTo> {
    let place = "rules.visible_to";
    let mut found = Vec::new();
    for entry in as_list(value) {
        let Some(entry) = entry.as_object().filter(|entry| ["glob", "why", "only"].iter().all(|key| get(entry, key).is_some())) else {
            problems.push(format!("{place}: each entry needs a `glob`, an `only` and a `why`"));
            continue;
        };
        if unknown_keys(entry.keys(), &["glob", "only", "why"], place, problems) {
            continue;
        }
        let listed = match strings(entry.get("only")) {
            Ok(listed) => listed,
            Err(problem) => {
                problems.push(format!("{place}: {problem}"));
                continue;
            }
        };
        let only: Vec<Reference> = listed.iter().filter_map(|value| reference(value, place, &["pipeline", "module", "file"], problems)).collect();
        for named in &only {
            if named.kind == "module" && !modules.contains_key(&named.id) {
                problems.push(format!("{place}: unknown module {}", named.id));
            } else if named.kind == "pipeline" && named.id != "*" && !pipelines.iter().any(|pipeline| pipeline.id == named.id) {
                problems.push(format!("{place}: unknown pipeline {}", named.id));
            }
        }
        found.push(VisibleTo { pattern: Glob::new(&text(&entry["glob"])), only, why: text(&entry["why"]) });
    }
    found
}

/// Reads `{zone: {at, size}}`. A zone is drawn where the map says, so each must hold its own districts and no other zone.
fn zone_areas(value: &Value, modules: &IndexMap<String, Module>, problems: &mut Vec<String>) -> IndexMap<String, (Point, Point)> {
    let Value::Object(zones) = value else {
        problems.push("`zones` must map a zone to its `at` and `size`".to_string());
        return IndexMap::new();
    };
    let mut areas: IndexMap<String, (Point, Point)> = IndexMap::new();
    for (zone, area) in zones {
        let Value::Object(area) = area else {
            problems.push(format!("zones.{zone}: needs an `at` and a `size`"));
            continue;
        };
        let read = pair(area.get("at"), [0, 0]).and_then(|at| Ok((at, pair(area.get("size"), [0, 0])?)));
        let (at, size) = match read {
            Ok(area) => area,
            Err(problem) => {
                problems.push(format!("zones.{zone}: {problem}"));
                continue;
            }
        };
        if size[0] <= 0 || size[1] <= 0 {
            problems.push(format!("zones.{zone}: needs a positive `size`"));
            continue;
        }
        for (other, (other_at, other_size)) in &areas {
            if overlap(at, size, *other_at, *other_size) {
                problems.push(format!("zones {other} and {zone} overlap on the board"));
            }
        }
        areas.insert(zone.clone(), (at, size));
    }
    for module in modules.values() {
        match areas.get(&module.zone) {
            None => {
                if module.zone != DEFAULT_ZONE && !zones.contains_key(&module.zone) {
                    problems.push(format!("module {}: zone {} is not in `zones`", module.id, module.zone));
                }
            }
            Some((at, size)) => {
                let inside = at[0] <= module.at[0]
                    && module.at[0] + module.size[0] <= at[0] + size[0]
                    && at[1] <= module.at[1]
                    && module.at[1] + module.size[1] <= at[1] + size[1];
                if !inside {
                    problems.push(format!("module {} is outside zone {}", module.id, module.zone));
                }
            }
        }
    }
    let used: HashSet<&str> = modules.values().map(|module| module.zone.as_str()).collect();
    let empty: BTreeSet<&String> = areas.keys().filter(|zone| !used.contains(zone.as_str())).collect();
    for zone in empty {
        problems.push(format!("zones.{zone}: no module is in it"));
    }
    areas
}

fn module(i: usize, entry: &Entry, id: &str, problems: &mut Vec<String>) -> Result<Module, String> {
    let mut components = IndexMap::new();
    for (kind, patterns) in get(entry, "components").and_then(Value::as_object).into_iter().flatten() {
        components.insert(kind.clone(), Names::new(strings(Some(patterns))?));
    }
    let shape = Regex::new(r"\{\w*\}").expect("a fixed pattern");
    let unknown: BTreeSet<&str> = components
        .values()
        .flat_map(|names: &Names| names.patterns.iter())
        .flat_map(|pattern| shape.find_iter(pattern).map(|found| found.as_str()))
        .filter(|found| !NAME_SHAPES.iter().any(|(name, _)| name == found))
        .collect();
    if !unknown.is_empty() {
        problems.push(format!("module {id}: unknown name shapes {}; use {}", unknown.into_iter().collect::<Vec<_>>().join(", "), shape_names()));
    }
    let bad_kinds: BTreeSet<&str> = components.keys().map(String::as_str).filter(|kind| !COMPONENT_KINDS.contains(kind)).collect();
    if !bad_kinds.is_empty() {
        problems.push(format!("module {id}: unknown component kinds {}; use {}", bad_kinds.into_iter().collect::<Vec<_>>().join(", "), COMPONENT_KINDS.join(", ")));
    }
    let split: BTreeSet<&str> = ["paths", "names", "exclude"].into_iter().filter(|key| entry.contains_key(*key)).collect();
    if !split.is_empty() {
        let named: Vec<&str> = split.iter().copied().collect();
        problems.push(format!("module {id}: a district is one whole folder, so use `folder` instead of {}", named.join(", ")));
    }
    unknown_keys(entry.keys().filter(|key| !split.contains(key.as_str())), MODULE_KEYS, &format!("module {id}"), problems);
    let folder = clean_path(&get(entry, "folder").map(text).unwrap_or_default());
    if folder.is_empty() {
        problems.push(format!("module {id}: needs a `folder`"));
    } else if folder.contains(['*', '?', '[']) {
        problems.push(format!("module {id}: `folder` is a folder, not a glob: {folder}"));
    }
    let i = i as i64;
    Ok(Module {
        id: id.to_string(),
        label: entry.get("label").map(text).unwrap_or_else(|| id.to_string()),
        zone: entry.get("zone").map(text).unwrap_or_else(|| DEFAULT_ZONE.to_string()),
        lang: entry.get("lang").map(text).unwrap_or_else(|| "python".to_string()),
        folder,
        components,
        at: pair(entry.get("at"), [i % 4 * 8, i / 4 * 6])?,
        size: pair(entry.get("size"), [6, 4])?,
        entry: given(entry.get("entry")),
        meta: meta(entry, &format!("module {id}"), problems),
        scanned: false,
    })
    .map(|module| Module { scanned: ANALYZED_LANGUAGES.contains(&module.lang.as_str()), ..module })
}

fn mapping<'a>(rules: &'a Entry, key: &str, problems: &mut Vec<String>) -> Option<&'a Entry> {
    match get(rules, key) {
        None => None,
        Some(Value::Object(entries)) => Some(entries),
        Some(_) => {
            problems.push(format!("rules.{key} must be a mapping"));
            None
        }
    }
}

pub fn parse_map(source: &str) -> Result<ArchMap, MapError> {
    let raw = from_yaml(source).map_err(|problem| MapError { problems: vec![format!("YAML syntax: {problem}")] })?;
    let Value::Object(raw) = raw else {
        return Err(MapError { problems: vec!["the map must be a YAML mapping with `modules` and `rules`".to_string()] });
    };

    let mut problems: Vec<String> = Vec::new();
    unknown_keys(raw.keys(), TOP_KEYS, "the map", &mut problems);
    let mut modules: IndexMap<String, Module> = IndexMap::new();
    let no_modules = Vec::new();
    let raw_modules = match get(&raw, "modules") {
        Some(Value::Array(entries)) => entries,
        _ => {
            problems.push("`modules` must be a non-empty list".to_string());
            &no_modules
        }
    };

    for (i, entry) in raw_modules.iter().enumerate() {
        let Some(entry) = entry.as_object().filter(|entry| entry.contains_key("id")) else {
            problems.push(format!("modules[{i}]: needs an `id`"));
            continue;
        };
        let id = text(&entry["id"]);
        if modules.contains_key(&id) {
            problems.push(format!("module {id}: duplicate id"));
            continue;
        }
        if get(entry, "components").is_some_and(|components| !components.is_object()) {
            problems.push(format!("module {id}: `components` must map a kind to its name patterns"));
            continue;
        }
        match module(i, entry, &id, &mut problems) {
            Err(problem) => problems.push(format!("module {id}: {problem}")),
            Ok(module) => {
                if module.size[0] <= 0 || module.size[1] <= 0 {
                    problems.push(format!("module {id}: size must be positive"));
                }
                modules.insert(id, module);
            }
        }
    }

    let districts: Vec<&Module> = modules.values().filter(|module| !module.folder.is_empty()).collect();
    for (i, a) in districts.iter().enumerate() {
        for b in &districts[i + 1..] {
            if a.folder == b.folder || a.folder.starts_with(&format!("{}/", b.folder)) || b.folder.starts_with(&format!("{}/", a.folder)) {
                let shorter = if b.folder.len() < a.folder.len() { &b.folder } else { &a.folder };
                problems.push(format!("modules {} and {} both claim {shorter}: one folder is one district", a.id, b.id));
            }
        }
    }

    // Overlapping districts would make the board unreadable and unroutable.
    let placed: Vec<&Module> = modules.values().collect();
    for (i, a) in placed.iter().enumerate() {
        for b in &placed[i + 1..] {
            if overlap(a.at, a.size, b.at, b.size) {
                problems.push(format!("modules {} and {} overlap on the board", a.id, b.id));
            }
        }
    }

    let empty = Value::Object(Map::new());
    let zone_areas = zone_areas(get(&raw, "zones").unwrap_or(&empty), &modules, &mut problems);

    let no_rules = Map::new();
    let rules = match get(&raw, "rules") {
        None => &no_rules,
        Some(Value::Object(rules)) => rules,
        Some(_) => {
            problems.push("`rules` must be a mapping".to_string());
            &no_rules
        }
    };
    unknown_keys(rules.keys(), RULE_KEYS, "rules", &mut problems);

    let mut allowed: IndexMap<String, BTreeSet<String>> = modules.keys().map(|id| (id.clone(), BTreeSet::new())).collect();
    let imports = match get(rules, "imports") {
        None => None,
        Some(Value::Object(imports)) => Some(imports),
        Some(_) => {
            problems.push("rules.imports must map a module to the modules it may use".to_string());
            None
        }
    };
    for (source, targets) in imports.into_iter().flatten() {
        if !modules.contains_key(source) {
            problems.push(format!("rules.imports: unknown module {source}"));
            continue;
        }
        match strings(Some(targets)) {
            Err(problem) => problems.push(format!("rules.imports.{source}: {problem}")),
            Ok(targets) => {
                for target in targets {
                    if !modules.contains_key(&target) {
                        problems.push(format!("rules.imports.{source}: unknown module {target}"));
                    } else if &target != source {
                        allowed[source].insert(target);
                    }
                }
            }
        }
    }
    // A link is a use like any other, so it is permitted too.
    let empty_list = Value::Array(Vec::new());
    let links = links(get(&raw, "links").unwrap_or(&empty_list), &modules, &mut problems);
    for link in &links {
        allowed[&link.source].insert(link.target.clone());
    }

    let mut denied_external = IndexMap::new();
    for (source, packages) in mapping(rules, "external_deny", &mut problems).into_iter().flatten() {
        if !modules.contains_key(source) {
            problems.push(format!("rules.external_deny: unknown module {source}"));
            continue;
        }
        match strings(Some(packages)) {
            Ok(packages) => {
                denied_external.insert(source.clone(), packages);
            }
            Err(problem) => problems.push(format!("rules.external_deny.{source}: {problem}")),
        }
    }

    let mut shapes = IndexMap::new();
    for (source, shape) in mapping(rules, "shape", &mut problems).into_iter().flatten() {
        if !modules.contains_key(source) {
            problems.push(format!("rules.shape: unknown module {source}"));
        } else if let Value::Object(shape) = shape {
            let limit = |key: &str| shape.get(key).and_then(Value::as_i64);
            shapes.insert(source.clone(), ShapeRule { max_classes: limit("max_classes"), max_functions: limit("max_functions") });
        } else {
            problems.push(format!("rules.shape.{source}: must be a mapping"));
        }
    }

    let forbid_files = forbidden(get(rules, "forbid_files").unwrap_or(&empty_list), "rules.forbid_files", &mut problems);
    let mut forbid_imports = IndexMap::new();
    for (source, entries) in mapping(rules, "forbid_imports", &mut problems).into_iter().flatten() {
        if !modules.contains_key(source) {
            problems.push(format!("rules.forbid_imports: unknown module {source}"));
        } else {
            forbid_imports.insert(source.clone(), forbidden(entries, &format!("rules.forbid_imports.{source}"), &mut problems));
        }
    }

    let mut single_use = IndexMap::new();
    for (id, rule) in mapping(rules, "single_use", &mut problems).into_iter().flatten() {
        let rule = rule.as_object();
        let used_by = rule.and_then(|rule| rule.get("used_by"));
        let minimum = match rule {
            Some(rule) => rule.get("min").cloned().unwrap_or(json!(2)),
            None => Value::Null,
        };
        let known = used_by.and_then(Value::as_str).filter(|used_by| modules.contains_key(*used_by));
        match (modules.contains_key(id), known) {
            (true, Some(used_by)) => match minimum.as_i64().filter(|minimum| *minimum >= 1) {
                Some(minimum) => {
                    single_use.insert(id.clone(), (used_by.to_string(), minimum));
                }
                None => problems.push(format!("rules.single_use.{id}: `min` must be a positive number")),
            },
            _ => problems.push(format!("rules.single_use.{id}: needs known modules on both sides, got {}", show(used_by.unwrap_or(&Value::Null)))),
        }
    }

    let mut subclasses = IndexMap::new();
    let patterns_given = |value: &Value| match value {
        Value::String(_) => true,
        Value::Array(items) => !items.is_empty() && items.iter().all(Value::is_string),
        _ => false,
    };
    match get(rules, "subclasses") {
        None => {}
        Some(Value::Object(bases)) if bases.values().all(patterns_given) => {
            for (base, patterns) in bases {
                subclasses.insert(base.clone(), Names::new(strings(Some(patterns)).unwrap_or_default()));
            }
        }
        Some(_) => problems.push("rules.subclasses must map a base class to a name pattern or list of patterns".to_string()),
    }

    let mut one_building = IndexMap::new();
    for (id, rule) in mapping(rules, "one_building", &mut problems).into_iter().flatten() {
        if !modules.contains_key(id) {
            problems.push(format!("rules.one_building: unknown module {id}"));
            continue;
        }
        let both = rule.as_object().and_then(|rule| Some((get(rule, "main")?, get(rule, "parts")?)));
        let Some((main, parts)) = both else {
            problems.push(format!("rules.one_building.{id}: needs a `main` and `parts`"));
            continue;
        };
        match strings(Some(main)).and_then(|main| Ok((main, strings(Some(parts))?))) {
            Ok((main, parts)) => {
                one_building.insert(id.clone(), OneBuilding { main: main.into_iter().map(|pattern| Names::new(vec![pattern])).collect(), parts: Names::new(parts) });
            }
            Err(problem) => problems.push(format!("rules.one_building.{id}: {problem}")),
        }
    }

    let mut limits = IndexMap::new();
    match get(rules, "limits") {
        None => {}
        Some(Value::Object(given)) if given.keys().all(|key| LIMIT_KEYS.contains(&key.as_str())) => {
            for (key, limit) in given {
                match limit.as_i64() {
                    Some(limit) => {
                        limits.insert(key.clone(), limit);
                    }
                    None => problems.push(format!("rules.limits.{key}: must be a whole number")),
                }
            }
        }
        Some(_) => problems.push(format!("rules.limits: allowed keys are {}", LIMIT_KEYS.join(", "))),
    }

    let notes = notes(get(&raw, "notes").unwrap_or(&empty_list), &mut problems);
    let pins = pins(get(&raw, "pins").unwrap_or(&empty_list), &modules, &mut problems);
    let pinned: HashSet<String> = match get(rules, "pinned") {
        None => HashSet::new(),
        Some(Value::Array(listed)) if listed.iter().all(|module| modules.contains_key(&text(module))) => listed.iter().map(text).collect(),
        Some(_) => {
            problems.push("rules.pinned must be a list of modules".to_string());
            HashSet::new()
        }
    };
    let pipelines = pipelines(get(&raw, "pipelines").unwrap_or(&empty_list), &pins, &mut problems);
    let visible_to = visible_to(get(rules, "visible_to").unwrap_or(&empty_list), &modules, &pipelines, &mut problems);
    let measurements = match get(&raw, "measurements") {
        None => Vec::new(),
        Some(Value::Array(globs)) if globs.iter().all(Value::is_string) => globs.iter().map(|glob| clean_path(&text(glob))).collect(),
        Some(_) => {
            problems.push("`measurements` must be a list of globs".to_string());
            Vec::new()
        }
    };
    let meta = meta(&raw, "the map", &mut problems);
    let listed = |key: &str, problems: &mut Vec<String>| match strings(raw.get(key)) {
        Ok(listed) => listed,
        Err(problem) => {
            problems.push(format!("`{key}`: {problem}"));
            Vec::new()
        }
    };
    let ignored = listed("ignore", &mut problems);
    let roots = listed("roots", &mut problems);

    if !problems.is_empty() {
        return Err(MapError { problems });
    }

    let mut zones: Vec<String> = Vec::new();
    for module in modules.values() {
        if !zones.contains(&module.zone) {
            zones.push(module.zone.clone());
        }
    }
    Ok(ArchMap {
        name: raw.get("name").map(text).unwrap_or_else(|| "untitled".to_string()),
        roots,
        ignore: DEFAULT_IGNORE.iter().map(|glob| Glob::new(glob)).chain(ignored.iter().map(|glob| Glob::new(glob))).collect(),
        modules,
        allowed_imports: allowed,
        denied_external,
        shapes,
        limits,
        zones,
        zone_areas,
        forbid_files,
        forbid_imports,
        single_use,
        links,
        subclasses,
        one_building,
        notes,
        pipelines,
        visible_to,
        pins,
        pinned,
        measurements,
        meta,
    })
}
