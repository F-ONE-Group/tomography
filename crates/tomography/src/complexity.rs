//! Size and complexity against the map's limits, for a reviewer to weigh.
//!
//! These numbers are prompts for judgement, not rules: code bent to fit them gets worse. So they
//! stay out of `check` and the board's conformance, nothing fails on them, and no comment needs to
//! excuse them.

use indexmap::IndexMap;
use serde_json::{json, Value};

use crate::facts::FileFacts;
use crate::map::ArchMap;

/// What goes over a limit in the mapped code, furthest over first. Files count one by one, even when drawn as one building.
pub fn over_limits(arch: &ArchMap, facts: &IndexMap<String, FileFacts>) -> Vec<Value> {
    let limit = |key: &str| arch.limits.get(key).copied();
    let finding = |metric: &str, value: usize, limit: i64, message: String, file: &str, line: Option<usize>| {
        json!({"metric": metric, "value": value, "limit": limit, "message": message, "file": file, "line": line})
    };
    let mut found = Vec::new();
    for (path, file) in facts {
        if arch.is_ignored(path) || arch.owner_of(path).is_none() || file.parse_error.is_some() || file.is_package_marker() {
            continue;
        }
        if let Some(most) = limit("file_lines").filter(|most| file.sloc as i64 > *most) {
            found.push(finding("file_lines", file.sloc, most, format!("{} lines of code, limit {most}", file.sloc), path, None));
        }
        for function in file.all_functions() {
            if let Some(most) = limit("function_lines").filter(|most| function.lines as i64 > *most) {
                found.push(finding("function_lines", function.lines, most, format!("{} spans {} lines, limit {most}", function.name, function.lines), path, Some(function.line)));
            }
            if let Some(most) = limit("complexity").filter(|most| function.complexity as i64 > *most) {
                let message = format!("{} has complexity {}, limit {most}", function.name, function.complexity);
                found.push(finding("complexity", function.complexity, most, message, path, Some(function.line)));
            }
        }
    }
    let over = |row: &Value| row["value"].as_f64().unwrap_or(0.0) / row["limit"].as_f64().unwrap_or(1.0);
    found.sort_by(|a, b| {
        over(b).total_cmp(&over(a)).then_with(|| a["file"].as_str().cmp(&b["file"].as_str())).then_with(|| a["line"].as_u64().unwrap_or(0).cmp(&b["line"].as_u64().unwrap_or(0)))
    });
    found
}

/// The report `complexity` prints: the map's limits and what goes over them.
pub fn report(arch: &ArchMap, facts: &IndexMap<String, FileFacts>) -> Value {
    json!({"map": arch.name, "limits": arch.limits, "findings": over_limits(arch, facts)})
}
