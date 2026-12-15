//! Facts written as a document and read back have to say what the scan said.

use std::path::Path;

use serde_json::json;
use tomography::facts_document::{read, write};
use tomography::lang::scan;
use tomography::map::parse_map;
use tomography::reflect::reflect;

fn repo() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn facts_read_back_from_their_document_reflect_the_same() {
    let root = repo().join("examples/shop");
    let arch = parse_map(&std::fs::read_to_string(root.join("tomography.yaml")).expect("the demo has a map")).expect("the demo's map is valid");
    let scanned = scan(&root).expect("the demo can be scanned");
    let direct = reflect(&arch, &scanned, Some(&root)).document;
    let read_back = read(&write(&arch, &scanned, Some(&root))).expect("a document the engine wrote can be read");
    assert_eq!(read_back.len(), scanned.len());
    assert_eq!(reflect(&arch, &read_back, Some(&root)).document, direct);
}

const MAP: &str = "
modules:
  - {id: app, lang: kotlin, folder: app, at: [0, 0], components: {class: '*Screen'}}
  - {id: data, lang: kotlin, folder: data, at: [10, 0]}
  - {id: web, lang: typescript, folder: web, at: [20, 0]}
rules:
  imports: {app: [data]}
  external_deny: {app: [okhttp]}
";

#[test]
fn facts_from_another_tool_are_held_to_the_map_like_the_engines_own() {
    let given = json!({"schema": 1, "files": [
        {"path": "app/Home.kt", "lang": "kotlin", "sloc": 20, "classes": [{"name": "HomeView", "line": 3}],
         "imports": [{"target": "data/Orders.kt", "line": 1}, {"package": "okhttp", "line": 2}]},
        {"path": "data/Orders.kt", "lang": "kotlin", "sloc": 9, "imports": [{"target": "app/Home.kt", "line": 4}]},
    ]});
    let mut arch = parse_map(MAP).expect("the map is valid");
    assert!(!arch.modules["app"].analyzed(), "nothing reads Kotlin until facts are given for it");
    let facts = read(&given).expect("the document is valid");
    arch.also_scanned(facts.values().map(|file| file.lang.as_str()));
    assert!(arch.modules["app"].analyzed() && arch.modules["web"].analyzed());
    let found = reflect(&arch, &facts, None);
    let rules: Vec<(&str, &str)> = found.violations.iter().map(|violation| (violation.rule, violation.file.as_deref().unwrap_or(""))).collect();
    assert_eq!(rules, [("external-import", "app/Home.kt"), ("forbidden-import", "data/Orders.kt"), ("import-cycle", "app/Home.kt"), ("import-cycle", "data/Orders.kt"), ("naming", "app/Home.kt")]);
    let state = |source: &str, target: &str| found.document["edges"].as_array().unwrap().iter().find(|edge| edge["source"] == source && edge["target"] == target).map(|edge| edge["state"].clone());
    assert_eq!(state("app", "data"), Some(json!("convergence")));
    assert_eq!(state("data", "app"), Some(json!("divergence")));
}

#[test]
fn a_facts_document_says_what_is_wrong_with_it() {
    for (document, problem) in [
        (json!({"files": []}), "its `schema` must be 1"),
        (json!({"schema": 1}), "it needs a `files` list"),
        (json!({"schema": 1, "files": [{"path": "a.kt"}]}), "each file needs a `path` and a `lang`"),
        (json!({"schema": 1, "files": [{"path": "a.kt", "lang": "kotlin", "classes": [{}]}]}), "a.kt: a class needs a `name`"),
    ] {
        assert_eq!(read(&document).err().as_deref(), Some(problem));
    }
}
