//! The reflexion model: compare what the map permits with what the code does.
//!
//! Murphy/Notkin/Sullivan vocabulary, applied per module pair:
//!   convergence  permitted and present
//!   divergence   present but not permitted
//!   absence      permitted but not present
//!
//! Beyond imports, this also checks the component rules: naming, and how many exported classes
//! and functions a file may have. The map's links: names matched across two modules count as
//! imports, and a name with no counterpart is reported. Its pipelines: their files exist, and a
//! stage imports no later stage. What is visible only to some is imported by no one else. And
//! its pins, where the code meets the outside: each is a file on the map, and a module the map
//! calls pinned has no file without one. A `tomography-allow` comment moves a violation from the
//! violations to the exceptions, with its reason. Size limits are the reviewer's, in
//! complexity.rs. Measurements are the project's: they are read and passed on.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

use indexmap::IndexMap;
use serde_json::{json, Value};

use crate::facts::{FileFacts, EXCEPTION_MARK};
use crate::lang::{language_of, SourceResolver};
use crate::map::{ArchMap, Pipeline, Reference, Selector, SelectorKind};
use crate::measurements;
use crate::patterns::{key_of, link_key};

/// The version of the result document.
pub const SCHEMA: u64 = 1;
pub const UNMAPPED: &str = "__unmapped__";

/// What a comment can excuse, in the order a message lists them. Anything else is about the map, or a file that can't be read.
pub const EXCEPTABLE: [&str; 12] = [
    "external-import", "forbidden-file", "forbidden-import", "import-cycle", "naming", "private-import", "shape", "single-use", "stage-order",
    "unmatched-link", "unpinned", "visibility",
];

pub fn is_unplaced(module: &str) -> bool {
    module == UNMAPPED || module.strip_prefix(UNMAPPED).is_some_and(|rest| rest.starts_with(':'))
}

#[derive(Debug, Clone)]
pub struct Violation {
    pub rule: &'static str,
    pub severity: &'static str,
    pub message: String,
    pub module: String,
    pub file: Option<String>,
    pub line: Option<usize>,
    pub target: Option<String>,
}

impl Violation {
    fn new(rule: &'static str, severity: &'static str, message: String, module: &str) -> Violation {
        Violation { rule, severity, message, module: module.to_string(), file: None, line: None, target: None }
    }

    fn file(mut self, file: &str) -> Violation {
        self.file = Some(file.to_string());
        self
    }

    fn at(mut self, file: &str, line: usize) -> Violation {
        self.file = Some(file.to_string());
        self.line = Some(line);
        self
    }

    fn target(mut self, target: &str) -> Violation {
        self.target = Some(target.to_string());
        self
    }

    pub fn to_json(&self) -> Value {
        json!({"rule": self.rule, "severity": self.severity, "message": self.message, "module": self.module, "file": self.file, "line": self.line, "target": self.target})
    }
}

/// A violation a comment excuses, with the comment's reason.
#[derive(Debug, Clone)]
pub struct Excepted {
    pub violation: Violation,
    pub reason: String,
    pub comment_line: usize,
}

impl Excepted {
    pub fn to_json(&self) -> Value {
        let mut row = self.violation.to_json();
        row["reason"] = json!(self.reason);
        row["comment_line"] = json!(self.comment_line);
        row
    }
}

/// One file using another: an import, or a name a link matched.
#[derive(Debug, Clone)]
pub struct ImportEdge {
    pub source: String,
    pub target: String,
    pub line: usize,
    pub type_only: bool,
    pub deferred: bool,
}

impl ImportEdge {
    fn to_json(&self) -> Value {
        json!({"source": self.source, "target": self.target, "line": self.line, "type_only": self.type_only, "deferred": self.deferred})
    }
}

type Facts = IndexMap<String, FileFacts>;
type Owners = IndexMap<String, String>;

/// CSS lives in the same folders as the TypeScript that uses it.
fn family(lang: Option<&str>) -> Option<&str> {
    if lang == Some("css") { Some("typescript") } else { lang }
}

fn basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// Which zone a file no district claims sits beside.
///
/// The zone using its language, or if several do, the one with a district nearest to it in the
/// tree, the first in map order on a tie. A file near none of them has no honest zone to pick.
fn unplaced_id(arch: &ArchMap, path: &str) -> String {
    if arch.zones.len() < 2 {
        return UNMAPPED.to_string();
    }
    let lang = family(language_of(path));
    let candidates: Vec<_> = arch.modules.values().filter(|module| family(Some(module.lang.as_str())) == lang).collect();
    let zones: HashSet<&str> = candidates.iter().map(|module| module.zone.as_str()).collect();
    if zones.len() == 1 {
        return format!("{UNMAPPED}:{}", candidates[0].zone);
    }
    let parts: Vec<&str> = path.split('/').collect();
    let folders = &parts[..parts.len() - 1];
    let (mut best, mut zone) = (0, None);
    for module in candidates {
        let shared = module.directories().iter().zip(folders).take_while(|(a, b)| a == b).count();
        if shared > best {
            (best, zone) = (shared, Some(&module.zone));
        }
    }
    zone.map_or(UNMAPPED.to_string(), |zone| format!("{UNMAPPED}:{zone}"))
}

/// The district a path would be in, whether or not the file is there.
fn owner_or_unmapped(arch: &ArchMap, path: &str) -> String {
    arch.owner_of(path).map_or(UNMAPPED.to_string(), |module| module.id.clone())
}

/// Map each file to the district whose folder holds it. Folders never overlap, so there's at most one.
fn assign_modules<'a>(arch: &ArchMap, paths: impl Iterator<Item = &'a String>) -> (Owners, Vec<Violation>) {
    let mut owner = Owners::new();
    let mut problems = Vec::new();
    for path in paths {
        match arch.owner_of(path) {
            Some(module) => {
                owner.insert(path.clone(), module.id.clone());
            }
            None => {
                let unplaced = unplaced_id(arch, path);
                problems.push(Violation::new("unmapped", "error", format!("{path} belongs to no module"), &unplaced).file(path));
                owner.insert(path.clone(), unplaced);
            }
        }
    }
    (owner, problems)
}

/// A folder whose children are districts should have every child be one, or lead to one.
fn check_levels(arch: &ArchMap, owner: &Owners) -> Vec<Violation> {
    let folders: Vec<&str> = arch.modules.values().map(|module| module.folder.as_str()).collect();
    let parents: BTreeSet<&str> = folders.iter().map(|folder| folder_of(folder)).collect();
    let mut found: IndexMap<String, Violation> = IndexMap::new();
    for (path, module) in owner.iter().filter(|(_, module)| is_unplaced(module)) {
        for parent in &parents {
            let prefix = if parent.is_empty() { String::new() } else { format!("{parent}/") };
            let Some(rest) = path.strip_prefix(&prefix).filter(|rest| rest.contains('/')) else { continue };
            let child = format!("{prefix}{}", rest.split('/').next().unwrap_or(""));
            if !found.contains_key(&child) && !folders.iter().any(|folder| folder.starts_with(&format!("{child}/"))) {
                let message = format!("{child} sits beside districts but isn't one: every folder at this level should be");
                found.insert(child, Violation::new("level-split", "warning", message, module));
            }
        }
    }
    found.into_values().collect()
}

/// (Key, name, line) for each name of a file that a selector takes, in the order they are written.
fn selected(selector: &Selector, facts: &FileFacts) -> Vec<(String, String, usize)> {
    let mut named: Vec<(&str, usize, Option<&Vec<String>>)> = match selector.kind {
        SelectorKind::Export => facts.exports.iter().map(|(name, line)| (name.as_str(), *line, None)).collect(),
        SelectorKind::Class => facts.classes.iter().map(|class| (class.name.as_str(), class.line, Some(&class.decorators))).collect(),
        SelectorKind::Function => facts.all_functions().map(|function| (function.name.as_str(), function.line, Some(&function.decorators))).collect(),
    };
    named.sort_by(|a, b| (a.1, a.0).cmp(&(b.1, b.0)));
    let mut found = Vec::new();
    for (name, line, decorators) in named {
        // An export has no decorators of its own, so a selector asking for some takes none.
        let decorated = selector.decorated.is_empty() || decorators.is_some_and(|given| given.iter().any(|name| selector.decorated.contains(name)));
        if let Some(key) = key_of(&selector.pattern, name).filter(|_| decorated) {
            found.push((link_key(&key), name.to_string(), line));
        }
    }
    found
}

/// Connects the names a link matches across its two modules, as a generated API client's functions and the routes they call.
///
/// A match counts as an import, so everything that follows imports follows it too. A name on the
/// `from` side with no counterpart uses what isn't there, and one on the `to` side is offered to no one.
fn link(arch: &ArchMap, owner: &Owners, facts: &Facts, imports: &mut Vec<ImportEdge>) -> Vec<Violation> {
    let mut found = Vec::new();
    for link in &arch.links {
        let Some((here, there)) = &link.matching else { continue };
        let mut offered: IndexMap<String, (&String, String, usize)> = IndexMap::new();
        for (path, file) in facts.iter().filter(|(path, _)| owner[*path] == link.target) {
            for (key, name, line) in selected(there, file) {
                offered.insert(key, (path, name, line));
            }
        }
        let mut used: HashSet<String> = HashSet::new();
        for (path, file) in facts.iter().filter(|(path, _)| owner[*path] == link.source) {
            for (key, name, line) in selected(here, file) {
                match offered.get(&key) {
                    Some((target, _, _)) => {
                        imports.push(ImportEdge { source: path.clone(), target: (*target).clone(), line, type_only: false, deferred: false });
                        used.insert(key);
                    }
                    None => found.push(Violation::new("unmatched-link", "error", format!("{name} matches nothing in {}", link.target), &link.source).at(path, line)),
                }
            }
        }
        for (key, (path, name, line)) in &offered {
            if !used.contains(key) {
                found.push(Violation::new("unmatched-link", "warning", format!("{name} is matched by nothing in {}", link.source), &link.target).at(path, *line));
            }
        }
    }
    found
}

fn check_forbidden_files(arch: &ArchMap, owner: &Owners) -> Vec<Violation> {
    let mut found = Vec::new();
    for (path, module) in owner {
        if let Some(rule) = arch.forbid_files.iter().find(|rule| rule.pattern.matches(path)) {
            found.push(Violation::new("forbidden-file", "error", format!("{path} must not exist: {}", rule.why), module).file(path));
        }
    }
    found
}

fn check_forbidden_imports(arch: &ArchMap, owner: &Owners, imports: &[ImportEdge]) -> Vec<Violation> {
    let mut found = Vec::new();
    for edge in imports {
        let module = &owner[&edge.source];
        if let Some(rule) = arch.forbid_imports.get(module).and_then(|rules| rules.iter().find(|rule| rule.pattern.matches(&edge.target))) {
            let message = format!("{module} must not import {}: {}", edge.target, rule.why);
            found.push(Violation::new("forbidden-import", "error", message, module).at(&edge.source, edge.line).target(&edge.target));
        }
    }
    found
}

/// A Python `_folder` is private to the folder holding it, as a `_name` is to its module.
fn check_private_imports(owner: &Owners, imports: &[ImportEdge]) -> Vec<Violation> {
    let mut found = Vec::new();
    for edge in imports.iter().filter(|edge| edge.source.ends_with(".py") && edge.target.ends_with(".py")) {
        let parts: Vec<&str> = edge.target.split('/').collect();
        let folders = &parts[..parts.len() - 1];
        for (i, folder) in folders.iter().enumerate() {
            let parent = folders[..i].join("/");
            if folder.starts_with('_') && !parent.is_empty() && !edge.source.starts_with(&format!("{parent}/")) {
                let message = format!("{} is private to {parent}", edge.target);
                found.push(Violation::new("private-import", "error", message, &owner[&edge.source]).at(&edge.source, edge.line).target(&edge.target));
                break;
            }
        }
    }
    found
}

fn check_components(arch: &ArchMap, owner: &Owners, facts: &Facts) -> Vec<Violation> {
    let mut found = Vec::new();
    for (path, file) in facts {
        let id = &owner[path];
        if let Some(error) = &file.parse_error {
            found.push(Violation::new("parse-error", "error", format!("could not parse: {error}"), id).file(path));
            continue;
        }
        let Some(module) = arch.modules.get(id) else { continue };
        if file.is_package_marker() {
            continue; // package markers aren't components
        }
        let internal = module.is_internal(path);
        let patterns = |kind: &str| module.components.get(kind).filter(|names| !internal && !names.is_empty());

        if let Some(names) = patterns("file").filter(|names| !file.is_package_entry() && !names.matches(basename(path))) {
            found.push(Violation::new("naming", "warning", format!("file {} should match {}", basename(path), names.either()), id).file(path));
        }
        let exported_classes: Vec<_> = file.classes.iter().filter(|class| class.exported).collect();
        let exported_functions: Vec<_> = file.functions.iter().filter(|function| function.exported).collect();
        if let Some(names) = patterns("class") {
            for class in exported_classes.iter().filter(|class| !names.matches(&class.name)) {
                found.push(Violation::new("naming", "warning", format!("class {} should match {}", class.name, names.either()), id).at(path, class.line));
            }
        }
        if let Some(names) = patterns("function") {
            for function in exported_functions.iter().filter(|function| !names.matches(&function.name)) {
                found.push(Violation::new("naming", "warning", format!("function {} should match {}", function.name, names.either()), id).at(path, function.line));
            }
        }
        for class in &file.classes {
            for base in &class.bases {
                if let Some(names) = arch.subclasses.get(base).filter(|names| !names.is_empty() && !names.matches(&class.name)) {
                    let message = format!("class {} is a {base}, so should match {}", class.name, names.either());
                    found.push(Violation::new("naming", "warning", message, id).at(path, class.line));
                }
            }
        }
        if let Some(shape) = arch.shapes.get(id) {
            if let Some(most) = shape.max_classes.filter(|most| exported_classes.len() as i64 > *most) {
                let message = format!("{} exported classes, at most {most} permitted", exported_classes.len());
                found.push(Violation::new("shape", "error", message, id).at(path, exported_classes[most.max(0) as usize].line));
            }
            if let Some(most) = shape.max_functions.filter(|most| exported_functions.len() as i64 > *most) {
                let message = format!("{} exported functions, at most {most} permitted", exported_functions.len());
                found.push(Violation::new("shape", "error", message, id).at(path, exported_functions[most.max(0) as usize].line));
            }
        }
    }
    found
}

/// Every file a pipeline names, with what it is to it.
fn pipeline_files(pipeline: &Pipeline) -> Vec<(String, &str)> {
    let mut named: Vec<(String, &str)> = pipeline.stages.iter().map(|stage| (format!("stage {}", stage.id), stage.file.as_str())).collect();
    named.extend(pipeline.runner.as_deref().map(|runner| ("runner".to_string(), runner)));
    for (role, files) in &pipeline.files {
        named.extend(files.iter().map(|file| (format!("{role} file"), file.as_str())));
    }
    named.into_iter().filter(|(_, path)| !path.is_empty()).collect()
}

/// Holds the code to the pins the map declares: each is on the map, and no file of a pinned module is without one.
fn check_pins(arch: &ArchMap, owner: &Owners, facts: &Facts) -> (Vec<Violation>, Vec<Value>) {
    let mut found = Vec::new();
    for pin in &arch.pins {
        if let Some(file) = pin.file.as_ref().filter(|file| !owner.contains_key(*file)) {
            let message = format!("pin {}: its file, {file}, is not on the map", pin.id);
            found.push(Violation::new("pin-file", "error", message, &owner_or_unmapped(arch, file)));
        }
    }
    let named: HashSet<&str> = arch.pins.iter().filter_map(|pin| pin.file.as_deref()).collect();
    for (path, module) in owner {
        if arch.pinned.contains(module) && !named.contains(path.as_str()) && !facts[path].is_package_marker() {
            found.push(Violation::new("unpinned", "error", format!("{path} meets the outside, and the map names no pin for it"), module).file(path));
        }
    }
    let rows = arch
        .pins
        .iter()
        .map(|pin| {
            let module = pin.module.as_ref().or_else(|| pin.file.as_ref().and_then(|file| owner.get(file)));
            json!({"id": pin.id, "label": pin.label, "way": pin.way, "side": pin.side, "file": pin.file, "module": module, "meta": pin.meta})
        })
        .collect();
    (found, rows)
}

/// Holds the code to the pipelines the map declares, and gives each pipeline as the board shows it.
fn check_pipelines(arch: &ArchMap, owner: &Owners, imports: &[ImportEdge], root: Option<&Path>) -> (Vec<Violation>, Vec<Value>) {
    let mut found = Vec::new();
    let mut rows = Vec::new();
    for pipeline in &arch.pipelines {
        // The files it names that are neither on the board nor, like a guide, beside it on disk.
        let missing: Vec<(String, &str)> =
            pipeline_files(pipeline).into_iter().filter(|(_, path)| !owner.contains_key(*path) && !root.is_some_and(|root| root.join(path).is_file())).collect();
        for (what, path) in &missing {
            let message = format!("pipeline {}: its {what}, {path}, does not exist", pipeline.id);
            found.push(Violation::new("pipeline-file", "error", message, &owner_or_unmapped(arch, path)));
        }
        let order: HashMap<&str, usize> = pipeline.stages.iter().enumerate().map(|(i, stage)| (stage.file.as_str(), i)).collect();
        for edge in imports {
            if let (Some(earlier), Some(later)) = (order.get(edge.source.as_str()), order.get(edge.target.as_str())) {
                if later > earlier {
                    let message = format!("stage {} runs before {}, so must not import it", pipeline.stages[*earlier].id, pipeline.stages[*later].id);
                    found.push(Violation::new("stage-order", "error", message, &owner[&edge.source]).at(&edge.source, edge.line).target(&edge.target));
                }
            }
        }
        // The ways out it asks: those whose file one of its stages imports, or its runner.
        let mut asks = Vec::new();
        for pin in arch.pins.iter().filter(|pin| pin.way == "out") {
            let Some(file) = &pin.file else { continue };
            let files: Vec<&str> = pipeline.runs().into_iter().filter(|run| imports.iter().any(|edge| edge.source == *run && &edge.target == file)).collect();
            if !files.is_empty() {
                asks.push(json!({"pin": pin.id, "files": files}));
            }
        }
        let stages: Vec<Value> = pipeline.stages.iter().map(|stage| json!({"id": stage.id, "file": stage.file, "meta": stage.meta})).collect();
        rows.push(json!({
            "id": pipeline.id, "label": pipeline.label, "input": pipeline.input, "asks": asks, "stages": stages, "runner": pipeline.runner,
            "files": pipeline.files, "missing": missing.iter().map(|(_, path)| *path).collect::<Vec<_>>(), "meta": pipeline.meta,
        }));
    }
    (found, rows)
}

fn refers_to(arch: &ArchMap, owner: &Owners, named: &Reference, path: &str) -> bool {
    match named.kind.as_str() {
        "module" => owner[path] == named.id,
        "file" => named.pattern.as_ref().is_some_and(|pattern| pattern.matches(path)),
        _ => arch.pipelines.iter().filter(|pipeline| named.id == "*" || named.id == pipeline.id).any(|pipeline| pipeline.runs().contains(&path)),
    }
}

/// What the map makes visible only to some is imported by them and by its own district, and by no one else.
fn check_visibility(arch: &ArchMap, owner: &Owners, imports: &[ImportEdge]) -> Vec<Violation> {
    let mut found = Vec::new();
    for edge in imports {
        let hidden = arch.visible_to.iter().find(|rule| {
            rule.pattern.matches(&edge.target) && owner[&edge.source] != owner[&edge.target] && !rule.only.iter().any(|named| refers_to(arch, owner, named, &edge.source))
        });
        if let Some(rule) = hidden {
            let only: Vec<String> = rule.only.iter().map(Reference::to_string).collect();
            let message = format!("{} is visible only to {}: {}", edge.target, only.join(", "), rule.why);
            found.push(Violation::new("visibility", "error", message, &owner[&edge.source]).at(&edge.source, edge.line).target(&edge.target));
        }
    }
    found
}

/// Extract what the code does: each import that reaches a file of the codebase, and each that names a package outside it.
///
/// `all_paths` is everything scanned, including files left out of `facts`: they still tell the
/// resolver where packages are, even though nothing is drawn for them.
pub fn find_imports(arch: &ArchMap, facts: &Facts, all_paths: &[String], root: Option<&Path>) -> (Vec<ImportEdge>, Vec<(String, String, usize)>) {
    let entries: Vec<String> = arch.modules.values().filter(|module| module.entry).map(|module| module.folder.clone()).collect();
    let resolver = SourceResolver::new(all_paths, &arch.roots, root, facts, &entries);
    let mut imports = Vec::new();
    let mut external = Vec::new();
    for (path, file) in facts {
        if let Some(resolved) = &file.resolved {
            for import in resolved {
                match (&import.target, &import.package) {
                    (Some(target), _) if target != path && facts.contains_key(target) => {
                        imports.push(ImportEdge { source: path.clone(), target: target.clone(), line: import.line, type_only: import.type_only, deferred: import.deferred });
                    }
                    (None, Some(package)) => external.push((path.clone(), package.clone(), import.line)),
                    _ => {}
                }
            }
            continue;
        }
        for import in &file.imports {
            let targets: Vec<String> = resolver.resolve(path, import).into_iter().filter(|target| target != path && facts.contains_key(target)).collect();
            if targets.is_empty() {
                if let Some(package) = resolver.external_package(path, import) {
                    external.push((path.clone(), package, import.line));
                }
            }
            for target in targets {
                imports.push(ImportEdge { source: path.clone(), target, line: import.line, type_only: import.type_only, deferred: import.deferred });
            }
        }
    }
    (imports, external)
}

/// Maps each part to the main file in or above its folder, which names their building. A part with no main file stands alone.
fn main_files(arch: &ArchMap, owner: &Owners) -> BTreeMap<String, String> {
    let mut parts = BTreeMap::new();
    for (id, rule) in &arch.one_building {
        let mut files: Vec<&String> = owner.iter().filter(|(_, module)| *module == id).map(|(path, _)| path).collect();
        files.sort();
        let mut folders: IndexMap<&str, Vec<&String>> = IndexMap::new();
        for path in &files {
            folders.entry(folder_of(path)).or_default().push(path);
        }
        for (folder, paths) in folders {
            let main = rule.main.iter().find_map(|pattern| paths.iter().find(|path| pattern.matches(basename(path))));
            let Some(main) = main else { continue };
            let inside = format!("{folder}/");
            for path in files.iter().filter(|path| path.strip_prefix(&inside).is_some_and(|rest| rule.parts.matches(rest))) {
                parts.insert((*path).clone(), (*main).clone());
            }
        }
    }
    parts
}

/// Flags components that too few consumers reach, directly or through other components.
///
/// Pulling code out of a page doesn't make the page simpler if nothing else uses it. Parts of a
/// shared component count as shared, a type-only import doesn't use anything, and a route and its
/// parts are one consumer.
fn check_single_use(arch: &ArchMap, owner: &Owners, facts: &Facts, imports: &[ImportEdge], parts: &BTreeMap<String, String>) -> Vec<Violation> {
    let mut importers: HashMap<&str, Vec<&str>> = HashMap::new();
    for edge in imports.iter().filter(|edge| !edge.type_only) {
        importers.entry(edge.target.as_str()).or_default().push(edge.source.as_str());
    }
    let mut found = Vec::new();
    for (path, file) in facts {
        let Some((used_by, minimum)) = arch.single_use.get(&owner[path]) else { continue };
        let exports_something = file.classes.iter().any(|class| class.exported) || file.functions.iter().any(|function| function.exported);
        if file.is_package_entry() || !exports_something {
            continue;
        }
        let mut seen: HashSet<&str> = HashSet::new();
        let mut stack = vec![path.as_str()];
        while let Some(reached) = stack.pop() {
            for importer in importers.get(reached).into_iter().flatten() {
                if *importer != path && seen.insert(importer) {
                    stack.push(importer);
                }
            }
        }
        let users: BTreeSet<&str> = seen.into_iter().filter(|user| &owner[*user] == used_by).map(|user| parts.get(user).map_or(user, String::as_str)).collect();
        if (users.len() as i64) < *minimum {
            let place = &arch.modules[used_by].label;
            let count = match users.iter().next().filter(|_| users.len() == 1) {
                Some(only) => format!("only {} in {place}", basename(only)),
                None => format!("{} files in {place}", users.len()),
            };
            let message = format!("used by {count}, needs {minimum}: put it in the file using it, or share it");
            found.push(Violation::new("single-use", "warning", message, &owner[path]).file(path));
        }
    }
    found
}

fn check_external(arch: &ArchMap, owner: &Owners, external: &[(String, String, usize)]) -> Vec<Violation> {
    let mut found = Vec::new();
    for (file, package, line) in external {
        let module = &owner[file];
        if arch.denied_external.get(module).is_some_and(|denied| denied.contains(package)) {
            found.push(Violation::new("external-import", "error", format!("{module} must not import {package}"), module).at(file, *line));
        }
    }
    found
}

/// Groups of files that import each other in a ring, each sorted. Tarjan's algorithm, without recursion.
fn file_cycles(imports: &[ImportEdge]) -> Vec<Vec<&str>> {
    let mut adjacent: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    // Deferred and type-only imports exist precisely to break runtime cycles.
    for edge in imports.iter().filter(|edge| !edge.type_only && !edge.deferred) {
        adjacent.entry(edge.source.as_str()).or_default().insert(edge.target.as_str());
    }
    let none = BTreeSet::new();
    let mut index: HashMap<&str, usize> = HashMap::new();
    let mut low: HashMap<&str, usize> = HashMap::new();
    let mut on_stack: HashSet<&str> = HashSet::new();
    let mut stack: Vec<&str> = Vec::new();
    let mut groups = Vec::new();
    let starts: Vec<&str> = adjacent.keys().copied().collect();
    for start in starts {
        if index.contains_key(start) {
            continue;
        }
        let mut work = vec![(start, adjacent.get(start).unwrap_or(&none).iter())];
        index.insert(start, index.len());
        low.insert(start, index[start]);
        stack.push(start);
        on_stack.insert(start);
        while let Some((node, children)) = work.last_mut() {
            let node = *node;
            let mut unvisited = None;
            for child in children.by_ref() {
                if !index.contains_key(child) {
                    unvisited = Some(*child);
                    break;
                }
                if on_stack.contains(child) {
                    low.insert(node, low[node].min(index[child]));
                }
            }
            if let Some(child) = unvisited {
                index.insert(child, index.len());
                low.insert(child, index[child]);
                stack.push(child);
                on_stack.insert(child);
                work.push((child, adjacent.get(child).unwrap_or(&none).iter()));
                continue;
            }
            work.pop();
            if let Some((parent, _)) = work.last() {
                low.insert(parent, low[parent].min(low[node]));
            }
            if low[node] == index[node] {
                let mut group = Vec::new();
                while let Some(member) = stack.pop() {
                    on_stack.remove(member);
                    group.push(member);
                    if member == node {
                        break;
                    }
                }
                if group.len() > 1 {
                    group.sort();
                    groups.push(group);
                }
            }
        }
    }
    groups
}

/// Whether the code could ever show this use. TypeScript can't import Python, say, and a link with nothing to match says so itself.
fn observable(arch: &ArchMap, source: &str, target: &str) -> bool {
    let mut links = arch.links.iter().filter(|link| link.source == source && link.target == target).peekable();
    if links.peek().is_some() {
        return links.any(|link| link.matching.is_some());
    }
    let (a, b) = (&arch.modules[source], &arch.modules[target]);
    a.analyzed() && b.analyzed() && family(Some(a.lang.as_str())) == family(Some(b.lang.as_str()))
}

/// Splits violations into those still open and those a comment excuses. A comment that excuses nothing is itself an error.
fn apply_exceptions(owner: &Owners, facts: &Facts, violations: Vec<Violation>) -> (Vec<Violation>, Vec<Excepted>) {
    let usable = |rule: &str, reason: &str| EXCEPTABLE.contains(&rule) && !reason.is_empty();
    let mut still_open = Vec::new();
    let mut excepted = Vec::new();
    let mut used: HashSet<(&str, usize)> = HashSet::new();
    for violation in violations {
        let file = violation.file.as_deref().and_then(|file| facts.get_key_value(file));
        let found = file.and_then(|(path, facts)| {
            let at = facts.exceptions.iter().position(|e| usable(&e.rule, &e.reason) && e.rule == violation.rule && e.covers == violation.line)?;
            Some((path.as_str(), at, &facts.exceptions[at]))
        });
        match found {
            None => still_open.push(violation),
            Some((path, at, exception)) => {
                used.insert((path, at));
                excepted.push(Excepted { violation, reason: exception.reason.clone(), comment_line: exception.line });
            }
        }
    }
    for (path, file) in facts {
        for (at, exception) in file.exceptions.iter().enumerate() {
            let rule = &exception.rule;
            let problem = if !EXCEPTABLE.contains(&rule.as_str()) {
                format!("{EXCEPTION_MARK} can't excuse '{rule}': use one of {}, then a colon and the reason", EXCEPTABLE.join(", "))
            } else if exception.reason.is_empty() {
                format!("exception for {rule} needs a reason, after a colon")
            } else if used.contains(&(path.as_str(), at)) {
                continue;
            } else if let Some(covers) = exception.covers {
                format!("exception for {rule} excuses nothing on line {covers}. To excuse the file itself, use {EXCEPTION_MARK}-file")
            } else {
                format!("exception for {rule} excuses nothing: the file itself breaks no such rule. To excuse a line, use {EXCEPTION_MARK}")
            };
            still_open.push(Violation::new("exception", "error", problem, &owner[path]).at(path, exception.line));
        }
    }
    (still_open, excepted)
}

fn members(path: &str, file: &FileFacts) -> Vec<Value> {
    let mut rows = Vec::new();
    for class in &file.classes {
        rows.push(json!({
            "kind": "class", "name": class.name, "file": path, "line": class.line, "lines": class.lines, "exported": class.exported,
            "complexity": class.methods.iter().map(|method| method.complexity).sum::<usize>(), "methods": class.methods.len(),
        }));
    }
    for function in &file.functions {
        rows.push(json!({
            "kind": "function", "name": function.name, "file": path, "line": function.line, "lines": function.lines,
            "exported": function.exported, "complexity": function.complexity,
        }));
    }
    rows
}

/// One row per building: a file, with its parts' numbers added in. Findings keep the path of the file they're in.
fn file_metrics(facts: &Facts, owner: &Owners, imports: &[ImportEdge], violations: &[Violation], exceptions: &[Excepted], parts: &BTreeMap<String, String>) -> Vec<Value> {
    let building = |path: &str| parts.get(path).map_or(path, String::as_str).to_string();
    let mut excepted: HashMap<String, usize> = HashMap::new();
    for exception in exceptions {
        *excepted.entry(building(exception.violation.file.as_deref().unwrap_or(""))).or_default() += 1;
    }
    let mut fan_out: HashMap<String, HashSet<String>> = HashMap::new();
    let mut fan_in: HashMap<String, HashSet<String>> = HashMap::new();
    for edge in imports {
        let (source, target) = (building(&edge.source), building(&edge.target));
        if source != target {
            fan_out.entry(source.clone()).or_default().insert(target.clone());
            fan_in.entry(target).or_default().insert(source);
        }
    }
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut worst: HashMap<String, &str> = HashMap::new();
    for violation in violations.iter().filter(|violation| violation.severity != "info") {
        let Some(file) = &violation.file else { continue };
        let building = building(file);
        *counts.entry(building.clone()).or_default() += 1;
        if violation.severity == "error" || !worst.contains_key(&building) {
            worst.insert(building, violation.severity);
        }
    }
    let mut parts_of: HashMap<&str, Vec<&str>> = HashMap::new();
    for (part, main) in parts {
        parts_of.entry(main.as_str()).or_default().push(part.as_str());
    }
    let mut rows = Vec::new();
    for (path, file) in facts.iter().filter(|(path, _)| !parts.contains_key(*path)) {
        let own_parts: &[&str] = parts_of.get(path.as_str()).map_or(&[], Vec::as_slice);
        let files: Vec<(&str, &FileFacts)> = std::iter::once((path.as_str(), file)).chain(own_parts.iter().map(|part| (*part, &facts[*part]))).collect();
        let total = |number: fn(&FileFacts) -> usize| files.iter().map(|(_, file)| number(file)).sum::<usize>();
        rows.push(json!({
            "path": path,
            "lang": file.lang,
            "module": owner[path],
            "sloc": total(|file| file.sloc),
            "lines": total(|file| file.lines),
            "classes": total(|file| file.classes.len()),
            "functions": total(|file| file.all_functions().count()),
            "complexity": total(FileFacts::complexity),
            "max_complexity": files.iter().map(|(_, file)| file.max_complexity()).max().unwrap_or(0),
            "fan_in": fan_in.get(path).map_or(0, HashSet::len),
            "fan_out": fan_out.get(path).map_or(0, HashSet::len),
            "violations": counts.get(path).copied().unwrap_or(0),
            "worst": worst.get(path),
            "exceptions": excepted.get(path).copied().unwrap_or(0),
            "parse_error": files.iter().find_map(|(_, file)| file.parse_error.as_ref()),
            "members": files.iter().flat_map(|(path, file)| members(path, file)).collect::<Vec<_>>(),
            "parts": own_parts.iter().map(|part| json!({"path": part, "sloc": facts[*part].sloc})).collect::<Vec<_>>(),
        }));
    }
    rows
}

fn count(row: &Value, key: &str) -> u64 {
    row[key].as_u64().unwrap_or(0)
}

fn module_metrics(arch: &ArchMap, files: &[Value], edges: &[Value], violations: &[Violation], exceptions: &[Excepted]) -> Vec<Value> {
    let mut by_module: IndexMap<&str, Vec<&Value>> = IndexMap::new();
    for file in files {
        by_module.entry(file["module"].as_str().unwrap_or("")).or_default().push(file);
    }
    let unplaced: BTreeSet<&str> = by_module.keys().copied().filter(|module| is_unplaced(module)).collect();
    let mut rows = Vec::new();
    for id in arch.modules.keys().map(String::as_str).chain(unplaced) {
        let none = Vec::new();
        let members = by_module.get(id).unwrap_or(&none);
        let used = |end: &str| edges.iter().filter(|edge| edge[end] == id && count(edge, "weight") > 0).count();
        let (efferent, afferent) = (used("source"), used("target"));
        let mine = |severity: &str| violations.iter().filter(|violation| violation.module == id && violation.severity == severity).count();
        let total = |key: &str| members.iter().map(|file| count(file, key)).sum::<u64>();
        rows.push(json!({
            "id": id,
            "analyzed": arch.modules.get(id).is_none_or(|module| module.analyzed()),
            "files": members.iter().map(|file| 1 + file["parts"].as_array().map_or(0, Vec::len)).sum::<usize>(),
            "sloc": total("sloc"),
            "classes": total("classes"),
            "functions": total("functions"),
            "max_complexity": members.iter().map(|file| count(file, "max_complexity")).max().unwrap_or(0),
            "afferent": afferent,
            "efferent": efferent,
            "instability": if afferent + efferent > 0 { json!(efferent as f64 / (afferent + efferent) as f64) } else { Value::Null },
            "errors": mine("error"),
            "warnings": mine("warning"),
            "exceptions": exceptions.iter().filter(|exception| exception.violation.module == id).count(),
        }));
    }
    rows
}

fn severity_rank(severity: &str) -> u8 {
    match severity {
        "error" => 0,
        "warning" => 1,
        _ => 2,
    }
}

/// Everything a reflexion finds, before it is written out.
pub struct Reflexion {
    pub document: Value,
    pub violations: Vec<Violation>,
    pub exceptions: Vec<Excepted>,
}

/// Compares a codebase's facts with a map. `root` is where the codebase is on disk, for what the map names beside the sources.
pub fn reflect(arch: &ArchMap, all_facts: &Facts, root: Option<&Path>) -> Reflexion {
    let all_paths: Vec<String> = all_facts.keys().cloned().collect();
    // An empty __init__.py outside every module only says "this is a package".
    let shown = all_facts.iter().filter(|(path, file)| {
        let imports_something = !file.imports.is_empty() || file.resolved.as_ref().is_some_and(|resolved| !resolved.is_empty());
        !arch.is_ignored(path) && (file.parse_error.is_some() || imports_something || !file.is_package_marker() || arch.owner_of(path).is_some())
    });
    let (owner, mut violations) = assign_modules(arch, shown.map(|(path, _)| path));
    let facts: Facts = all_facts.iter().filter(|(path, _)| owner.contains_key(*path)).map(|(path, file)| (path.clone(), file.clone())).collect();
    let facts = &facts;
    let (mut imports, external) = find_imports(arch, facts, &all_paths, root);
    violations.extend(link(arch, &owner, facts, &mut imports));
    violations.extend(check_components(arch, &owner, facts));
    violations.extend(check_external(arch, &owner, &external));
    violations.extend(check_levels(arch, &owner));
    violations.extend(check_forbidden_files(arch, &owner));
    violations.extend(check_forbidden_imports(arch, &owner, &imports));
    violations.extend(check_private_imports(&owner, &imports));
    let parts = main_files(arch, &owner);
    violations.extend(check_single_use(arch, &owner, facts, &imports, &parts));
    let (pin_violations, pin_rows) = check_pins(arch, &owner, facts);
    let (pipeline_violations, pipeline_rows) = check_pipelines(arch, &owner, &imports, root);
    let (measurement_problems, measurement_rows) = measurements::read(arch, &owner, root);
    violations.extend(pin_violations);
    violations.extend(pipeline_violations);
    violations.extend(check_visibility(arch, &owner, &imports));
    for (path, problem) in measurement_problems {
        violations.push(Violation::new("measurement-file", "error", format!("{path} can't be read: {problem}"), &owner_or_unmapped(arch, &path)));
    }

    // Lift file-level imports to module pairs.
    let mut pairs: BTreeMap<(&str, &str), Vec<&ImportEdge>> = BTreeMap::new();
    for edge in &imports {
        let (a, b) = (owner[&edge.source].as_str(), owner[&edge.target].as_str());
        if a != b {
            pairs.entry((a, b)).or_default().push(edge);
        }
    }
    let edge_row = |source: &str, target: &str, state: &str, imports: &[&ImportEdge]| {
        json!({"source": source, "target": target, "state": state, "weight": imports.len(), "imports": imports.iter().map(|edge| edge.to_json()).collect::<Vec<_>>()})
    };
    let mut edges = Vec::new();
    for (source, targets) in &arch.allowed_imports {
        for target in targets {
            let found = pairs.get(&(source.as_str(), target.as_str())).map_or(&[][..], Vec::as_slice);
            let state = if !found.is_empty() {
                "convergence"
            } else if observable(arch, source, target) {
                "absence"
            } else {
                "unscanned"
            };
            edges.push(edge_row(source, target, state, found));
        }
    }
    for ((source, target), found) in &pairs {
        if is_unplaced(source) || is_unplaced(target) {
            edges.push(edge_row(source, target, "unmapped", found));
        } else if !arch.allowed_imports[*source].contains(*target) {
            edges.push(edge_row(source, target, "divergence", found));
            for edge in found {
                let qualifier = if edge.type_only { " (type-only)" } else if edge.deferred { " (deferred)" } else { "" };
                let message = format!("{source} must not import {target}: {}{qualifier}", edge.target);
                violations.push(Violation::new("forbidden-import", "error", message, source).at(&edge.source, edge.line).target(&edge.target));
            }
        }
    }

    for group in file_cycles(&imports) {
        let more = if group.len() > 4 { format!(" and {} more", group.len() - 4) } else { String::new() };
        let shown = format!("{}{more}", group[..group.len().min(4)].join(", "));
        for path in &group {
            violations.push(Violation::new("import-cycle", "error", format!("import cycle of {} files: {shown}", group.len()), &owner[*path]).file(path));
        }
    }

    let (mut violations, mut exceptions) = apply_exceptions(&owner, facts, violations);
    let file_rows = file_metrics(facts, &owner, &imports, &violations, &exceptions, &parts);
    let module_rows = module_metrics(arch, &file_rows, &edges, &violations, &exceptions);
    violations.sort_by(|a, b| (severity_rank(a.severity), a.rule, a.file.as_deref().unwrap_or("")).cmp(&(severity_rank(b.severity), b.rule, b.file.as_deref().unwrap_or(""))));
    exceptions.sort_by(|a, b| (a.violation.rule, &a.violation.file).cmp(&(b.violation.rule, &b.violation.file)));
    let state_count = |state: &str| edges.iter().filter(|edge| edge["state"] == state).count();
    let severity_count = |severity: &str| violations.iter().filter(|violation| violation.severity == severity).count();
    let total = |key: &str| file_rows.iter().map(|file| count(file, key)).sum::<u64>();
    // The share of buildings that break no rule, excused or not: the green ones.
    let green = file_rows.iter().filter(|file| file["worst"].is_null() && count(file, "exceptions") == 0).count();
    let file_imports: BTreeSet<(&str, &str)> = imports.iter().map(|edge| (edge.source.as_str(), edge.target.as_str())).collect();
    let document = json!({
        "schema": SCHEMA,
        "map": arch.name,
        "meta": arch.meta,
        "logical": arch.logical_graph(),
        "edges": edges,
        "modules": module_rows,
        "files": file_rows,
        "pins": pin_rows,
        "pipelines": pipeline_rows,
        "measurements": measurement_rows,
        "violations": violations.iter().map(Violation::to_json).collect::<Vec<_>>(),
        "exceptions": exceptions.iter().map(Excepted::to_json).collect::<Vec<_>>(),
        "summary": {
            "files": facts.len(),
            "sloc": total("sloc"),
            "classes": total("classes"),
            "functions": total("functions"),
            "convergences": state_count("convergence"),
            "divergences": state_count("divergence"),
            "absences": state_count("absence"),
            "unscanned_edges": state_count("unscanned"),
            "unmapped_files": file_rows.iter().filter(|file| is_unplaced(file["module"].as_str().unwrap_or(""))).count(),
            "errors": severity_count("error"),
            "warnings": severity_count("warning"),
            "exceptions": exceptions.len(),
            "conformance": if file_rows.is_empty() { Value::Null } else { json!(green as f64 / file_rows.len() as f64) },
        },
        "file_imports": file_imports.into_iter().map(|(source, target)| json!([source, target])).collect::<Vec<_>>(),
    });
    Reflexion { document, violations, exceptions }
}
