//! `complexity`: what goes over the map's size and complexity limits, for a reviewer to weigh. Findings don't fail it.

use std::path::PathBuf;

use serde_json::Value;
use tomography::complexity::report;
use tomography::project::Project;

use super::{plural, scan_project, Format};

pub fn run(project: &Project, paths: &[PathBuf], format: Format) -> i32 {
    let (arch, facts) = match scan_project(project) {
        Ok(scanned) => scanned,
        Err(code) => return code,
    };
    let mut scope = Vec::new();
    for path in paths {
        match project.from_root(path) {
            Some(inside) => scope.push(inside),
            None => {
                eprintln!("scan: {} is outside {}", path.display(), project.root.display());
                return 2;
            }
        }
    }
    let mut found = report(&arch, &facts);
    let inside = |finding: &Value| {
        let file = finding["file"].as_str().unwrap_or("");
        scope.is_empty() || scope.iter().any(|path| path.is_empty() || file == path || file.starts_with(&format!("{path}/")))
    };
    let findings: Vec<Value> = found["findings"].as_array().into_iter().flatten().filter(|finding| inside(finding)).cloned().collect();
    if matches!(format, Format::Json) {
        found["findings"] = Value::Array(findings);
        println!("{}", serde_json::to_string_pretty(&found).unwrap_or_default());
    } else if arch.limits.is_empty() {
        println!("the map sets no limits");
    } else {
        for finding in &findings {
            let line = finding["line"].as_u64().map(|line| format!(":{line}")).unwrap_or_default();
            println!("{}{line}: {}", finding["file"].as_str().unwrap_or(""), finding["message"].as_str().unwrap_or(""));
        }
        let limits: Vec<String> = arch.limits.iter().map(|(key, limit)| format!("{key} {limit}")).collect();
        println!("{}{} over the limits: {}", if findings.is_empty() { "" } else { "\n" }, plural(findings.len(), "finding"), limits.join(", "));
    }
    0
}
