//! The numbers a project measured, read from the files its map names and passed on as they are.

use std::collections::{BTreeSet, HashSet};
use std::path::Path;

use indexmap::IndexMap;
use serde_json::{json, Value};

use crate::lang::SKIP_DIRS;
use crate::map::{split_reference, ArchMap};
use crate::patterns::Glob;
use crate::value::{given, text};

/// The files under root that a glob of the map names, sorted. Only the folder a glob starts in is walked.
pub fn files(root: &Path, patterns: &[String]) -> Vec<String> {
    let mut found = BTreeSet::new();
    for pattern in patterns {
        let folders: Vec<&str> = pattern.split('/').collect();
        let fixed = folders.iter().position(|part| part.contains(['*', '?', '{'])).unwrap_or(folders.len() - 1);
        let glob = Glob::new(pattern);
        let mut pending = vec![folders[..fixed].join("/")];
        while let Some(folder) = pending.pop() {
            for entry in std::fs::read_dir(root.join(&folder)).into_iter().flatten().flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                let relative = if folder.is_empty() { name.clone() } else { format!("{folder}/{name}") };
                match entry.file_type() {
                    Ok(kind) if kind.is_dir() => {
                        if !SKIP_DIRS.contains(&name.as_str()) {
                            pending.push(relative);
                        }
                    }
                    Ok(_) if glob.matches(&relative) => {
                        found.insert(relative);
                    }
                    _ => {}
                }
            }
        }
    }
    found.into_iter().collect()
}

fn numbers(raw: Option<&Value>) -> Result<Vec<Value>, String> {
    let problem = || "a number needs a `label` and a `value` that is a number".to_string();
    let Some(raw) = raw else { return Ok(Vec::new()) };
    let mut found = Vec::new();
    for number in raw.as_array().ok_or_else(problem)? {
        let entry = number.as_object().filter(|entry| entry.contains_key("label") && entry.get("value").is_some_and(Value::is_number)).ok_or_else(problem)?;
        found.push(json!({
            "label": text(&entry["label"]),
            "value": entry["value"],
            "unit": entry.get("unit").map(text).unwrap_or_default(),
            "bad": given(entry.get("bad")),
        }));
    }
    Ok(found)
}

/// What a measurement can be of, by kind.
struct Known<'a> {
    files: HashSet<&'a str>,
    arch: &'a ArchMap,
}

impl Known<'_> {
    fn has(&self, kind: &str, id: &str) -> bool {
        match kind {
            "file" => self.files.contains(id),
            "module" => self.arch.modules.contains_key(id),
            "pin" => self.arch.pins.iter().any(|pin| pin.id == id),
            "pipeline" => self.arch.pipelines.iter().any(|pipeline| pipeline.id == id),
            _ => self.arch.pipelines.iter().any(|pipeline| pipeline.stages.iter().any(|stage| stage.id == id)),
        }
    }
}

/// One file's measurements: each says what it is of, its title and when.
///
/// `of` is a `kind:id`, as in `pipeline:matching` or `file:app/x.py`. A number is a label and a
/// value, with a unit where it has one; `bad` marks a count of what went wrong.
fn read_file(path: &Path, source: &str, known: &Known) -> Result<Vec<Value>, String> {
    let data = std::fs::read(path).map_err(|_| "it can't be opened".to_string())?;
    let raw: Value = serde_json::from_slice(&data).map_err(|_| "it is not JSON".to_string())?;
    let listed = raw.get("measurements").and_then(Value::as_array).ok_or("it needs a `measurements` list")?;
    let complete = |entry: &Value| entry.as_object().is_some_and(|entry| ["of", "title", "measured_at"].iter().all(|key| given(entry.get(*key))));
    if !listed.iter().all(complete) {
        return Err("each measurement needs an `of`, a `title` and a `measured_at`".to_string());
    }
    let mut found = Vec::new();
    for entry in listed {
        found.push(json!({
            "of": text(&entry["of"]),
            "title": text(&entry["title"]),
            "measured_at": text(&entry["measured_at"]),
            "numbers": numbers(entry.get("numbers"))?,
            "source": source,
        }));
    }
    for measurement in &found {
        let (kind, id) = split_reference(measurement["of"].as_str().unwrap_or(""))?;
        if !known.has(kind, id) {
            return Err(format!("there is no {kind} {id}"));
        }
    }
    Ok(found)
}

/// Reads the measurement files the map names. A file that can't be read is a problem, and none of its numbers are shown.
pub fn read(arch: &ArchMap, owner: &IndexMap<String, String>, root: Option<&Path>) -> (Vec<(String, String)>, Vec<Value>) {
    let mut problems = Vec::new();
    let mut rows = Vec::new();
    let Some(root) = root else { return (problems, rows) };
    let known = Known { files: owner.keys().map(String::as_str).collect(), arch };
    for path in files(root, &arch.measurements) {
        match read_file(&root.join(&path), &path, &known) {
            Ok(found) => rows.extend(found),
            Err(problem) => problems.push((path, problem)),
        }
    }
    (problems, rows)
}
