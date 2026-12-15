//! Holds the engine to the recorded cases in `spec/cases`: for each, the same input has to give what was recorded.
//!
//! Run with `TOMOGRAPHY_CASE=<text>` to run only the cases whose test name holds that text.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use serde_json::{json, Value};
use tomography::facts::{FileFacts, ImportFacts};
use tomography::lang::{analyze_file, python, typescript};
use tomography::map::parse_map;
use tomography::{complexity, measurements, reflect};

fn spec() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/cases")
}

fn cases(kind: &str) -> Vec<Value> {
    let only = std::env::var("TOMOGRAPHY_CASE").unwrap_or_default();
    std::fs::read_to_string(spec().join(format!("{kind}.jsonl")))
        .expect("the cases are recorded")
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("a case is JSON"))
        .filter(|case| case["test"].as_str().unwrap_or("").contains(&only))
        .collect()
}

fn map_text(case: &Value) -> String {
    std::fs::read_to_string(spec().join("maps").join(format!("{}.yaml", case["map"].as_str().unwrap_or("")))).expect("the case's map is recorded")
}

/// Whether two values say the same, where a whole number and its float are the same number.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        // A parser words a syntax error its own way, so only what comes before its words is compared.
        (Value::String(x), Value::String(y)) => x.split("invalid syntax").next() == y.split("invalid syntax").next() && x.contains("invalid syntax") == y.contains("invalid syntax"),
        (Value::Number(x), Value::Number(y)) => (x.as_f64().unwrap_or(f64::NAN) - y.as_f64().unwrap_or(f64::NAN)).abs() < 1e-9,
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(key, value)| y.get(key).is_some_and(|other| same(value, other))),
        _ => a == b,
    }
}

/// Where two values first differ, as a path and both sides.
fn difference(path: &str, got: &Value, expected: &Value) -> Option<String> {
    match (got, expected) {
        (Value::Object(x), Value::Object(y)) => {
            for key in x.keys().chain(y.keys()) {
                match (x.get(key), y.get(key)) {
                    (Some(a), Some(b)) => {
                        if let Some(found) = difference(&format!("{path}.{key}"), a, b) {
                            return Some(found);
                        }
                    }
                    (a, b) => return Some(format!("{path}.{key}: got {}, expected {}", a.unwrap_or(&json!("nothing")), b.unwrap_or(&json!("nothing")))),
                }
            }
            None
        }
        (Value::Array(x), Value::Array(y)) => {
            for (i, (a, b)) in x.iter().zip(y).enumerate() {
                if let Some(found) = difference(&format!("{path}[{i}]"), a, b) {
                    return Some(found);
                }
            }
            (x.len() != y.len()).then(|| format!("{path}: got {} items, expected {}: got {}", x.len(), y.len(), Value::Array(x.clone())))
        }
        _ => (!same(got, expected)).then(|| format!("{path}: got {got}, expected {expected}")),
    }
}

/// Runs every case of a kind and fails with each one that differs.
fn hold(kind: &str, run: impl Fn(&Value) -> Value) {
    let mut failures = Vec::new();
    let all = cases(kind);
    for case in &all {
        let got = run(case);
        if let Some(found) = difference("", &got, &case["expected"]) {
            failures.push(format!("{}\n    {found}", case["test"].as_str().unwrap_or("")));
        }
    }
    assert!(failures.is_empty(), "{} of {} {kind} cases differ:\n{}", failures.len(), all.len(), failures.join("\n"));
}

/// A folder holding a case's files, removed again when it goes out of scope.
struct Disk(PathBuf);

impl Disk {
    fn new(files: &Value) -> Option<Disk> {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let entries = files.as_object()?;
        let root = std::env::temp_dir().join(format!("tomography-case-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        for (path, text) in entries {
            let target = root.join(path);
            std::fs::create_dir_all(target.parent().expect("a file is in a folder")).expect("the folder can be made");
            std::fs::write(target, text.as_str().unwrap_or("")).expect("the file can be written");
        }
        std::fs::create_dir_all(&root).expect("the folder can be made");
        Some(Disk(root))
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn facts_of(files: &Value) -> IndexMap<String, FileFacts> {
    files.as_object().into_iter().flatten().map(|(path, source)| (path.clone(), analyze_file(path, source.as_str().unwrap_or("")))).collect()
}

fn strings(value: &Value) -> Vec<String> {
    value.as_array().into_iter().flatten().filter_map(|item| item.as_str().map(str::to_string)).collect()
}

#[test]
fn maps() {
    hold("map", |case| match parse_map(&map_text(case)) {
        Ok(arch) => json!({"problems": null, "logical": arch.logical_graph()}),
        Err(error) => {
            // A YAML library words a syntax error its own way.
            let recorded = &case["expected"]["problems"];
            let yaml = |problems: &[String]| problems.len() == 1 && problems[0].starts_with("YAML syntax: ");
            if yaml(&error.problems) && yaml(&strings(recorded)) { json!({"problems": recorded}) } else { json!({"problems": error.problems}) }
        }
    });
}

#[test]
fn facts() {
    hold("facts", |case| {
        let found = analyze_file(case["path"].as_str().unwrap_or(""), case["source"].as_str().unwrap_or(""));
        let mut got = serde_json::to_value(&found).expect("facts are JSON");
        // A parser words a syntax error its own way, so only whether there is one is compared.
        if found.lang == "python" && found.parse_error.is_some() && !case["expected"]["parse_error"].is_null() {
            got["parse_error"] = case["expected"]["parse_error"].clone();
        }
        got
    });
}

#[test]
fn resolving() {
    hold("resolve", |case| {
        let disk = Disk::new(&case["disk"]);
        let facts = facts_of(&case["files"]);
        let (paths, roots, entries) = (strings(&case["paths"]), strings(&case["roots"]), strings(&case["entries"]));
        let import: ImportFacts = ImportFacts {
            module: case["import"]["module"].as_str().unwrap_or("").to_string(),
            names: strings(&case["import"]["names"]),
            line: case["import"]["line"].as_u64().unwrap_or(0) as usize,
            type_only: case["import"]["type_only"].as_bool().unwrap_or(false),
            deferred: case["import"]["deferred"].as_bool().unwrap_or(false),
        };
        let importer = case["importer"].as_str().unwrap_or("");
        if case["lang"] == "python" {
            json!(python::Resolver::new(&paths, &roots, &facts, &entries).resolve(&import))
        } else {
            let resolver = typescript::Resolver::new(&paths, disk.as_ref().map(|disk| disk.0.as_path()), &facts, &entries);
            if case["method"] == "resolve" { json!(resolver.resolve(importer, &import)) } else { json!(resolver.external_package(importer, &import)) }
        }
    });
}

#[test]
fn reflexion() {
    let logical: HashMap<String, Value> = cases("map").into_iter().map(|case| (case["map"].as_str().unwrap_or("").to_string(), case["expected"]["logical"].clone())).collect();
    hold("reflect", |case| {
        let arch = parse_map(&map_text(case)).expect("a reflected map is valid");
        let disk = Disk::new(&case["disk"]);
        let mut document = reflect::reflect(&arch, &facts_of(&case["files"]), disk.as_ref().map(|disk| disk.0.as_path())).document;
        let drawn = document.as_object_mut().and_then(|document| document.remove("logical")).unwrap_or_default();
        if let Some(expected) = logical.get(case["map"].as_str().unwrap_or("")).filter(|expected| !expected.is_null()) {
            assert!(same(&drawn, expected), "the logical graph of {} differs between its two cases", case["map"]);
        }
        document
    });
}

#[test]
fn over_the_limits() {
    hold("complexity", |case| {
        let arch = parse_map(&map_text(case)).expect("a map with limits is valid");
        json!(complexity::over_limits(&arch, &facts_of(&case["files"])))
    });
}

#[test]
fn measurement_globs() {
    hold("measurement_files", |case| {
        let files: serde_json::Map<String, Value> = strings(&case["disk"]).into_iter().map(|path| (path, json!("{}"))).collect();
        let disk = Disk::new(&Value::Object(files)).expect("a case has files");
        json!(measurements::files(&disk.0, &strings(&case["patterns"])))
    });
}
