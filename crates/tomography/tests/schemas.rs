//! The schemas have to describe what the engine reads and writes: every recorded map and result, and the demo's files.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::Value;
use tomography::facts_document::write;
use tomography::lang::scan;
use tomography::map::parse_map;
use tomography::schemas;
use tomography::value::from_yaml;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn cases(kind: &str) -> Vec<Value> {
    let text = std::fs::read_to_string(repo().join(format!("spec/cases/{kind}.jsonl"))).expect("the cases are recorded");
    text.lines().map(|line| serde_json::from_str(line).expect("a case is JSON")).collect()
}

/// What a schema finds wrong with a value, each with where it is.
fn problems(schema: &str, value: &Value) -> Vec<String> {
    let schema: Value = serde_json::from_str(schema).expect("a schema is JSON");
    let validator = jsonschema::validator_for(&schema).expect("a schema is a valid schema");
    validator.iter_errors(value).map(|error| format!("{}: {error}", error.instance_path())).collect()
}

#[test]
fn every_map_the_engine_accepts_fits_the_map_schema() {
    let mut checked = 0;
    for case in cases("map").iter().filter(|case| case["expected"]["problems"].is_null()) {
        let id = case["map"].as_str().unwrap_or("");
        let text = std::fs::read_to_string(repo().join(format!("spec/cases/maps/{id}.yaml"))).expect("the map is recorded");
        let found = problems(schemas::MAP, &from_yaml(&text).expect("an accepted map is YAML"));
        assert!(found.is_empty(), "map {id} of {}:\n{}", case["test"], found.join("\n"));
        checked += 1;
    }
    assert!(checked >= 40, "only {checked} maps were checked");
}

#[test]
fn every_result_the_engine_gives_fits_the_result_schema() {
    let logical: HashMap<String, Value> = cases("map").into_iter().map(|case| (case["map"].as_str().unwrap_or("").to_string(), case["expected"]["logical"].clone())).collect();
    for case in cases("reflect") {
        let mut document = case["expected"].clone();
        document["logical"] = logical[case["map"].as_str().unwrap_or("")].clone();
        let found = problems(schemas::RESULT, &document);
        assert!(found.is_empty(), "{}:\n{}", case["test"], found[..found.len().min(5)].join("\n"));
    }
}

#[test]
fn the_demos_facts_and_measurements_fit_their_schemas() {
    let root = repo().join("examples/shop");
    let arch = parse_map(&std::fs::read_to_string(root.join("tomography.yaml")).expect("the demo has a map")).expect("the demo's map is valid");
    let facts = write(&arch, &scan(&root).expect("the demo can be scanned"), Some(&root));
    assert_eq!(problems(schemas::FACTS, &facts), Vec::<String>::new());
    let measured: Value = serde_json::from_str(&std::fs::read_to_string(root.join("measurements/coverage.json")).expect("the demo has measurements")).expect("they are JSON");
    assert_eq!(problems(schemas::MEASUREMENTS, &measured), Vec::<String>::new());
}

#[test]
fn a_schema_refuses_what_the_engine_refuses() {
    for wrong in ["modules: [{id: a, folder: a, colour: red}]", "modules: [{id: a, folder: a}]\nrules: {stage_only: []}", "modules: [{id: a}]", "modules: []"] {
        assert!(parse_map(wrong).is_err(), "{wrong} should be refused by the engine");
        assert!(!problems(schemas::MAP, &from_yaml(wrong).expect("it is YAML")).is_empty(), "{wrong} should be refused by the schema");
    }
}
