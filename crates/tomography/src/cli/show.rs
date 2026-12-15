//! `show`: what the map says about one file, folder, module, pipeline or pin, and what the code has there.
//!
//! It answers what a writer needs before writing: which module a file would be in, what it has
//! to be called, and what it may import. A path doesn't have to exist yet.

use serde_json::{json, Value};
use tomography::map::{ArchMap, Module};
use tomography::project::Project;
use tomography::reflect::reflect;

use super::{plural, scan_project, Format};

fn rows<'a>(document: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    document[key].as_array().into_iter().flatten()
}

/// What the map holds a module's files to.
fn module_rules(arch: &ArchMap, module: &Module) -> Value {
    let names: serde_json::Map<String, Value> = module.components.iter().map(|(kind, names)| (kind.clone(), json!(names.patterns))).collect();
    let imported_by: Vec<&String> = arch.allowed_imports.iter().filter(|(_, targets)| targets.contains(&module.id)).map(|(source, _)| source).collect();
    let links: Vec<Value> = arch
        .links
        .iter()
        .filter(|link| link.source == module.id || link.target == module.id)
        .map(|link| json!({"from": link.source, "to": link.target, "matched_by_names": link.matching.is_some()}))
        .collect();
    let shape = arch.shapes.get(&module.id).map(|shape| json!({"max_classes": shape.max_classes, "max_functions": shape.max_functions}));
    let single_use = arch.single_use.get(&module.id).map(|(used_by, least)| json!({"used_by": used_by, "min": least}));
    json!({
        "id": module.id, "label": module.label, "folder": module.folder, "zone": module.zone, "lang": module.lang, "entry": module.entry,
        "names": names, "shape": shape, "may_import": arch.allowed_imports.get(&module.id), "imported_by": imported_by, "links": links,
        "denied_packages": arch.denied_external.get(&module.id), "single_use": single_use, "pinned": arch.pinned.contains(&module.id), "meta": module.meta,
    })
}

fn module_card(arch: &ArchMap, module: &Module, document: &Value) -> Value {
    let code = rows(document, "modules").find(|row| row["id"] == module.id.as_str());
    let pins: Vec<&Value> = rows(document, "pins").filter(|pin| pin["module"] == module.id.as_str()).collect();
    let mut card = module_rules(arch, module);
    card["kind"] = json!("module");
    card["pins"] = json!(pins);
    card["code"] = json!(code);
    card["findings"] = rows(document, "violations").filter(|found| found["module"] == module.id.as_str()).cloned().collect();
    card
}

fn file_card(arch: &ArchMap, path: &str, exists: bool, document: &Value) -> Value {
    let module = arch.owner_of(path);
    let in_files = |pipeline: &Value, role: &str| pipeline["files"][role].as_array().is_some_and(|files| files.iter().any(|file| file == path));
    let mut roles = Vec::new();
    for pipeline in rows(document, "pipelines") {
        let stages = pipeline["stages"].as_array().map_or(&[][..], Vec::as_slice);
        if let Some(at) = stages.iter().position(|stage| stage["file"] == path) {
            roles.push(json!({"pipeline": pipeline["id"], "role": "stage", "stage": stages[at]["id"], "order": at + 1, "of": stages.len()}));
        }
        if pipeline["runner"] == path {
            roles.push(json!({"pipeline": pipeline["id"], "role": "runner"}));
        }
        for role in pipeline["files"].as_object().into_iter().flatten().map(|(role, _)| role).filter(|role| in_files(pipeline, role)) {
            roles.push(json!({"pipeline": pipeline["id"], "role": role}));
        }
    }
    let visible_to: Vec<Value> =
        arch.visible_to.iter().filter(|rule| rule.pattern.matches(path)).map(|rule| json!({"only": rule.only.iter().map(ToString::to_string).collect::<Vec<_>>(), "why": rule.why})).collect();
    json!({
        "kind": "file",
        "path": path,
        "exists": exists,
        "ignored": arch.is_ignored(path),
        "module": module.map(|module| module_rules(arch, module)),
        "internal": module.is_some_and(|module| module.is_internal(path)),
        "must_not_exist": arch.forbid_files.iter().find(|rule| rule.pattern.matches(path)).map(|rule| &rule.why),
        "forbidden_imports": module.and_then(|module| arch.forbid_imports.get(&module.id)).map(|rules| rules.iter().map(|rule| &rule.why).collect::<Vec<_>>()),
        "visible_to": visible_to,
        "pins": rows(document, "pins").filter(|pin| pin["file"] == path).collect::<Vec<_>>(),
        "pipelines": roles,
        "code": rows(document, "files").find(|row| row["path"] == path || row["parts"].as_array().is_some_and(|parts| parts.iter().any(|part| part["path"] == path))),
        "measurements": rows(document, "measurements").filter(|measured| measured["of"] == format!("file:{path}")).collect::<Vec<_>>(),
        "findings": rows(document, "violations").filter(|found| found["file"] == path).collect::<Vec<_>>(),
        "exceptions": rows(document, "exceptions").filter(|found| found["file"] == path).collect::<Vec<_>>(),
    })
}

fn listed(value: &Value) -> String {
    let items: Vec<String> = value.as_array().into_iter().flatten().map(|item| item.as_str().map_or_else(|| item.to_string(), str::to_string)).collect();
    if items.is_empty() { "nothing".to_string() } else { items.join(", ") }
}

fn line(out: &mut String, label: &str, text: impl AsRef<str>) {
    *out += &format!("{label:<13}{}\n", text.as_ref());
}

fn finding_lines(out: &mut String, card: &Value) {
    for found in rows(card, "findings") {
        let place = match (found["file"].as_str(), found["line"].as_u64()) {
            (Some(file), Some(line)) => format!("{file}:{line}: "),
            (Some(file), None) => format!("{file}: "),
            _ => String::new(),
        };
        line(out, "", format!("{place}{}[{}] {}", found["severity"].as_str().unwrap_or(""), found["rule"].as_str().unwrap_or(""), found["message"].as_str().unwrap_or("")));
    }
    for found in rows(card, "exceptions") {
        line(out, "", format!("allowed[{}] {}: allowed because {}", found["rule"].as_str().unwrap_or(""), found["message"].as_str().unwrap_or(""), found["reason"].as_str().unwrap_or("")));
    }
}

/// The lines about a module's rules, which a file of it is held to as well.
fn rule_lines(out: &mut String, module: &Value) {
    let names: Vec<String> = module["names"].as_object().into_iter().flatten().map(|(kind, patterns)| format!("{kind} {}", listed(patterns).replace(", ", " or "))).collect();
    line(out, "names", if names.is_empty() { "free".to_string() } else { names.join("; ") });
    if let Some(shape) = module["shape"].as_object() {
        let limits: Vec<String> =
            [("max_classes", "exported class"), ("max_functions", "exported function")].iter().filter_map(|(key, noun)| Some(plural(shape[*key].as_u64()? as usize, noun))).collect();
        line(out, "shape", format!("at most {} a file", limits.join(" and ")));
    }
    line(out, "may import", listed(&module["may_import"]));
    line(out, "imported by", listed(&module["imported_by"]));
    for link in rows(module, "links") {
        let how = if link["matched_by_names"] == true { "matched by names" } else { "declared, not confirmed" };
        line(out, "link", format!("{} to {}, {how}", link["from"].as_str().unwrap_or(""), link["to"].as_str().unwrap_or("")));
    }
    if module["denied_packages"].as_array().is_some_and(|denied| !denied.is_empty()) {
        line(out, "no packages", listed(&module["denied_packages"]));
    }
    if let Some(rule) = module["single_use"].as_object() {
        line(out, "single use", format!("a component needs {} in {}", plural(rule["min"].as_u64().unwrap_or(0) as usize, "user"), rule["used_by"].as_str().unwrap_or("")));
    }
    if module["pinned"] == true {
        line(out, "pinned", "every file needs a pin");
    }
    if module["entry"] == true {
        line(out, "entry", "importing through it counts as importing it");
    }
}

fn meta_lines(out: &mut String, meta: &Value) {
    for (key, value) in meta.as_object().into_iter().flatten() {
        line(out, "meta", format!("{key}: {}", value.as_str().map_or_else(|| value.to_string(), str::to_string)));
    }
}

fn module_text(card: &Value) -> String {
    let mut out = format!("module {} ({})\n", card["id"].as_str().unwrap_or(""), card["label"].as_str().unwrap_or(""));
    line(&mut out, "folder", format!("{}, {}, zone {}", card["folder"].as_str().unwrap_or(""), card["lang"].as_str().unwrap_or(""), card["zone"].as_str().unwrap_or("")));
    rule_lines(&mut out, card);
    for pin in rows(card, "pins") {
        line(&mut out, "pin", format!("{}, a way {}", pin["id"].as_str().unwrap_or(""), pin["way"].as_str().unwrap_or("")));
    }
    meta_lines(&mut out, &card["meta"]);
    if let Some(code) = card["code"].as_object() {
        let count = |key: &str| code[key].as_u64().unwrap_or(0) as usize;
        line(&mut out, "code", format!("{}, {}; {}, {}, {}", plural(count("files"), "file"), plural(count("sloc"), "line"), plural(count("errors"), "error"), plural(count("warnings"), "warning"), plural(count("exceptions"), "exception")));
    }
    finding_lines(&mut out, card);
    out
}

fn file_text(card: &Value) -> String {
    let path = card["path"].as_str().unwrap_or("");
    let mut out = format!("{path}{}\n", if card["exists"] == true { "" } else { " (not there yet)" });
    if card["ignored"] == true {
        line(&mut out, "ignored", "the map leaves it out, so no rule holds it");
        return out;
    }
    match card["module"].as_object() {
        None => line(&mut out, "module", "none: it would be unplaced, which is an error. Give its folder a module, or list it under `ignore`"),
        Some(module) => {
            line(&mut out, "module", format!("{} ({}), zone {}", module["id"].as_str().unwrap_or(""), module["label"].as_str().unwrap_or(""), module["zone"].as_str().unwrap_or("")));
            if card["internal"] == true {
                line(&mut out, "private", "in a `_folder`: its names are free, and only the folder holding it may import it");
            }
            rule_lines(&mut out, &card["module"]);
        }
    }
    if let Some(why) = card["must_not_exist"].as_str() {
        line(&mut out, "forbidden", format!("it must not exist: {why}"));
    }
    for why in rows(card, "forbidden_imports") {
        line(&mut out, "no import of", why.as_str().unwrap_or(""));
    }
    for rule in rows(card, "visible_to") {
        line(&mut out, "visible to", format!("{} and its own module: {}", listed(&rule["only"]), rule["why"].as_str().unwrap_or("")));
    }
    for pin in rows(card, "pins") {
        line(&mut out, "pin", format!("{}, a way {}", pin["id"].as_str().unwrap_or(""), pin["way"].as_str().unwrap_or("")));
    }
    for role in rows(card, "pipelines") {
        let pipeline = role["pipeline"].as_str().unwrap_or("");
        let text = match role["role"].as_str().unwrap_or("") {
            "stage" => format!("stage {} of {} in {pipeline}", role["order"], role["of"]),
            "runner" => format!("runs the stages of {pipeline}"),
            other => format!("{other} in {pipeline}"),
        };
        line(&mut out, "pipeline", text);
    }
    if let Some(code) = card["code"].as_object() {
        let count = |key: &str| code[key].as_u64().unwrap_or(0) as usize;
        let numbers = format!("{}, {}, {}; imported by {}, imports {}", plural(count("sloc"), "line"), plural(count("classes"), "class"), plural(count("functions"), "function"), count("fan_in"), count("fan_out"));
        line(&mut out, "code", numbers);
    }
    for measured in rows(card, "measurements") {
        let numbers: Vec<String> =
            rows(measured, "numbers").map(|number| format!("{} {}{}", number["label"].as_str().unwrap_or(""), number["value"], number["unit"].as_str().unwrap_or(""))).collect();
        line(&mut out, "measured", format!("{} ({}): {}", measured["title"].as_str().unwrap_or(""), measured["measured_at"].as_str().unwrap_or(""), numbers.join(", ")));
    }
    finding_lines(&mut out, card);
    out
}

fn other_text(kind: &str, row: &Value) -> String {
    let mut out = format!("{kind} {} ({})\n", row["id"].as_str().unwrap_or(""), row["label"].as_str().unwrap_or(""));
    for (key, value) in row.as_object().into_iter().flatten().filter(|(key, _)| !matches!(key.as_str(), "id" | "label" | "meta" | "kind")) {
        let shown = match value {
            Value::Null => continue,
            Value::Array(items) if items.is_empty() => continue,
            Value::Object(entries) if entries.is_empty() => continue,
            Value::String(text) => text.clone(),
            Value::Array(items) if items.iter().all(Value::is_string) => listed(value),
            other => other.to_string(),
        };
        line(&mut out, key, shown);
    }
    meta_lines(&mut out, &row["meta"]);
    out
}

pub fn run(project: &Project, thing: &str, format: Format) -> i32 {
    let (arch, facts) = match scan_project(project) {
        Ok(scanned) => scanned,
        Err(code) => return code,
    };
    let document = reflect(&arch, &facts, Some(&project.root)).document;
    let (kind, id) = match thing.split_once(':').filter(|(kind, _)| matches!(*kind, "module" | "pipeline" | "pin" | "file")) {
        Some((kind, id)) => (kind, id),
        None if arch.modules.contains_key(thing) => ("module", thing),
        None if arch.pipelines.iter().any(|pipeline| pipeline.id == thing) => ("pipeline", thing),
        None if arch.pins.iter().any(|pin| pin.id == thing) => ("pin", thing),
        None => ("file", thing),
    };
    let row = |key: &str| rows(&document, key).find(|row| row["id"] == id).cloned();
    let (card, text) = match kind {
        "module" => match arch.modules.get(id) {
            Some(module) => {
                let card = module_card(&arch, module, &document);
                let text = module_text(&card);
                (card, text)
            }
            None => {
                eprintln!("show: the map has no module {id}");
                return 2;
            }
        },
        "pipeline" | "pin" => match row(if kind == "pin" { "pins" } else { "pipelines" }) {
            Some(mut row) => {
                let text = other_text(kind, &row);
                row["kind"] = json!(kind);
                (row, text)
            }
            None => {
                eprintln!("show: the map has no {kind} {id}");
                return 2;
            }
        },
        _ => {
            let Some(path) = project.from_root(std::path::Path::new(id)) else {
                eprintln!("show: {id} is outside {}", project.root.display());
                return 2;
            };
            let on_disk = project.root.join(&path);
            // A folder that is a module, or inside one, is shown as that module.
            let module = arch.modules.values().find(|module| module.folder == path || (on_disk.is_dir() && module.owns(&format!("{path}/"))));
            match module {
                Some(module) => {
                    let card = module_card(&arch, module, &document);
                    let text = module_text(&card);
                    (card, text)
                }
                None if on_disk.is_dir() => {
                    let inside: Vec<&Module> = arch.modules.values().filter(|module| path.is_empty() || module.folder.starts_with(&format!("{path}/"))).collect();
                    let mut text = format!("{}\n", if path.is_empty() { "the codebase" } else { &path });
                    for module in &inside {
                        line(&mut text, "module", format!("{} ({}) in {}", module.id, module.label, module.folder));
                    }
                    if inside.is_empty() {
                        line(&mut text, "module", "none: no module is in this folder");
                    }
                    (json!({"kind": "folder", "path": path, "modules": inside.iter().map(|module| &module.id).collect::<Vec<_>>()}), text)
                }
                None => {
                    let card = file_card(&arch, &path, on_disk.is_file(), &document);
                    let text = file_text(&card);
                    (card, text)
                }
            }
        }
    };
    if format == Format::Json {
        println!("{}", serde_json::to_string_pretty(&card).unwrap_or_default());
    } else {
        print!("{text}");
    }
    0
}
