//! Facts as a document: what the analyzers found in each file, with every import followed.
//!
//! This is how a language Tomography doesn't read joins in. Any tool can write this document for
//! its files, and `--facts` hands it to the engine, which treats those files like its own.

use std::path::Path;

use indexmap::IndexMap;
use serde_json::{json, Value};

use crate::facts::{ClassFacts, ExceptionFacts, FileFacts, FunctionFacts, ResolvedImport};
use crate::lang::SourceResolver;
use crate::map::ArchMap;

/// The version of the facts document.
pub const SCHEMA: u64 = 1;

fn function_json(function: &FunctionFacts) -> Value {
    json!({"name": function.name, "line": function.line, "lines": function.lines, "complexity": function.complexity, "exported": function.exported, "decorators": function.decorators})
}

/// The facts of a codebase as a document, with each import followed to a file or named as a package.
pub fn write(arch: &ArchMap, facts: &IndexMap<String, FileFacts>, root: Option<&Path>) -> Value {
    let paths: Vec<String> = facts.keys().cloned().collect();
    let entries: Vec<String> = arch.modules.values().filter(|module| module.entry).map(|module| module.folder.clone()).collect();
    let resolver = SourceResolver::new(&paths, &arch.roots, root, facts, &entries);
    let mut files = Vec::new();
    for (path, file) in facts {
        let mut imports = Vec::new();
        let followed = |target: Option<&str>, package: Option<&str>, line: usize, type_only: bool, deferred: bool| {
            json!({"target": target, "package": package, "line": line, "type_only": type_only, "deferred": deferred})
        };
        match &file.resolved {
            Some(resolved) => imports.extend(resolved.iter().map(|import| followed(import.target.as_deref(), import.package.as_deref(), import.line, import.type_only, import.deferred))),
            None => {
                for import in &file.imports {
                    let targets = resolver.resolve(path, import);
                    if targets.is_empty() {
                        if let Some(package) = resolver.external_package(path, import) {
                            imports.push(followed(None, Some(&package), import.line, import.type_only, import.deferred));
                        }
                    }
                    imports.extend(targets.iter().filter(|target| *target != path).map(|target| followed(Some(target), None, import.line, import.type_only, import.deferred)));
                }
            }
        }
        let classes: Vec<Value> = file
            .classes
            .iter()
            .map(|class| {
                json!({
                    "name": class.name, "line": class.line, "lines": class.lines, "exported": class.exported, "bases": class.bases,
                    "decorators": class.decorators, "methods": class.methods.iter().map(function_json).collect::<Vec<_>>(),
                })
            })
            .collect();
        let exceptions: Vec<Value> = file.exceptions.iter().map(|e| json!({"rule": e.rule, "reason": e.reason, "line": e.line, "covers": e.covers})).collect();
        files.push(json!({
            "path": path, "lang": file.lang, "sloc": file.sloc, "lines": file.lines, "entry": file.is_package_entry(), "classes": classes,
            "functions": file.functions.iter().map(function_json).collect::<Vec<_>>(), "exports": file.exports, "imports": imports,
            "exceptions": exceptions, "parse_error": file.parse_error,
        }));
    }
    json!({"schema": SCHEMA, "files": files})
}

fn count(value: &Value, key: &str) -> usize {
    value[key].as_u64().unwrap_or(0) as usize
}

fn names(value: &Value) -> Vec<String> {
    value.as_array().into_iter().flatten().filter_map(|name| name.as_str().map(str::to_string)).collect()
}

fn function(value: &Value) -> Result<FunctionFacts, String> {
    let name = value["name"].as_str().ok_or("a function needs a `name`")?;
    Ok(FunctionFacts {
        name: name.to_string(),
        line: count(value, "line"),
        lines: count(value, "lines").max(1),
        complexity: count(value, "complexity").max(1),
        exported: value["exported"].as_bool().unwrap_or(true),
        decorators: names(&value["decorators"]),
    })
}

/// Reads a facts document. Only a file's `path` and `lang` are required; everything it leaves out is empty.
pub fn read(document: &Value) -> Result<IndexMap<String, FileFacts>, String> {
    if document["schema"].as_u64() != Some(SCHEMA) {
        return Err(format!("its `schema` must be {SCHEMA}"));
    }
    let listed = document["files"].as_array().ok_or("it needs a `files` list")?;
    let mut found = IndexMap::new();
    for entry in listed {
        let (Some(path), Some(lang)) = (entry["path"].as_str(), entry["lang"].as_str()) else { return Err("each file needs a `path` and a `lang`".to_string()) };
        let path = crate::patterns::clean_path(path);
        let mut file = FileFacts::new(&path, lang);
        file.sloc = count(entry, "sloc");
        file.lines = count(entry, "lines").max(file.sloc);
        file.entry = entry["entry"].as_bool().unwrap_or(false);
        file.parse_error = entry["parse_error"].as_str().map(str::to_string);
        for value in entry["functions"].as_array().into_iter().flatten() {
            file.functions.push(function(value).map_err(|problem| format!("{path}: {problem}"))?);
        }
        for value in entry["classes"].as_array().into_iter().flatten() {
            let name = value["name"].as_str().ok_or_else(|| format!("{path}: a class needs a `name`"))?;
            let methods = value["methods"].as_array().into_iter().flatten().map(function).collect::<Result<_, _>>().map_err(|problem| format!("{path}: {problem}"))?;
            file.classes.push(ClassFacts {
                name: name.to_string(),
                line: count(value, "line"),
                lines: count(value, "lines").max(1),
                exported: value["exported"].as_bool().unwrap_or(true),
                methods,
                bases: names(&value["bases"]),
                decorators: names(&value["decorators"]),
            });
        }
        for (name, line) in entry["exports"].as_object().into_iter().flatten() {
            file.exports.insert(name.clone(), line.as_u64().unwrap_or(0) as usize);
        }
        for value in entry["exceptions"].as_array().into_iter().flatten() {
            file.exceptions.push(ExceptionFacts {
                rule: value["rule"].as_str().unwrap_or("").to_string(),
                reason: value["reason"].as_str().unwrap_or("").to_string(),
                line: count(value, "line"),
                covers: value["covers"].as_u64().map(|line| line as usize),
            });
        }
        let followed = entry["imports"].as_array().into_iter().flatten().map(|value| ResolvedImport {
            target: value["target"].as_str().map(crate::patterns::clean_path),
            package: value["package"].as_str().map(str::to_string),
            line: count(value, "line"),
            type_only: value["type_only"].as_bool().unwrap_or(false),
            deferred: value["deferred"].as_bool().unwrap_or(false),
        });
        file.resolved = Some(followed.collect());
        found.insert(path, file);
    }
    Ok(found)
}
