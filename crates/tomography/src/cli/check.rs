//! `check`: the report on a codebase, and the gate that fails when it has errors the project hasn't agreed to live with.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use tomography::project::Project;
use tomography::reflect::{reflect, Excepted, Reflexion, Violation};

use super::{plural, scan_project, Format};

/// An error as a baseline names it: its rule, where it is and what it says. Its line is left out, because lines move.
type Known = (String, String, String);

fn known_key(violation: &Violation) -> Known {
    (violation.rule.to_string(), violation.file.clone().unwrap_or_else(|| violation.module.clone()), violation.message.clone())
}

fn read_baseline(path: &Path) -> Result<BTreeSet<Known>, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("baseline: can't read {}: {error}", path.display()))?;
    let malformed = || format!("baseline: {} is not a list of {{rule, where, message}}", path.display());
    let listed: Vec<Value> = serde_json::from_str(&text).map_err(|_| malformed())?;
    listed
        .iter()
        .map(|entry| Some((entry["rule"].as_str()?.to_string(), entry["where"].as_str()?.to_string(), entry["message"].as_str()?.to_string())))
        .collect::<Option<BTreeSet<Known>>>()
        .ok_or_else(malformed)
}

/// Writes the errors found now as the baseline. With none, there is nothing to agree to, so the file goes.
fn update_baseline(path: &Path, errors: &BTreeSet<Known>) -> i32 {
    if errors.is_empty() {
        if path.exists() && std::fs::remove_file(path).is_err() {
            eprintln!("baseline: can't remove {}", path.display());
            return 2;
        }
        println!("baseline: no errors, so there is no {}", path.display());
        return 0;
    }
    let listed: Vec<Value> = errors.iter().map(|(rule, place, message)| json!({"rule": rule, "where": place, "message": message})).collect();
    let text = serde_json::to_string_pretty(&listed).unwrap_or_default() + "\n";
    if let Err(error) = std::fs::write(path, text) {
        eprintln!("baseline: can't write {}: {error}", path.display());
        return 2;
    }
    println!("baseline: {} written to {}", plural(listed.len(), "known error"), path.display());
    0
}

/// Which findings a run reports: all of them, or those in the paths it was given.
struct Scope(Vec<String>);

impl Scope {
    fn new(project: &Project, paths: &[PathBuf]) -> Result<Scope, String> {
        paths.iter().map(|path| project.from_root(path).ok_or_else(|| format!("scan: {} is outside {}", path.display(), project.root.display()))).collect::<Result<_, _>>().map(Scope)
    }

    fn whole(&self) -> bool {
        self.0.is_empty()
    }

    fn holds(&self, file: Option<&str>) -> bool {
        self.whole() || file.is_some_and(|file| self.0.iter().any(|path| path.is_empty() || file == path || file.starts_with(&format!("{path}/"))))
    }
}

fn place(file: Option<&str>, line: Option<usize>, map: &str) -> String {
    match (file, line) {
        (Some(file), Some(line)) => format!("{file}:{line}"),
        (Some(file), None) => file.to_string(),
        (None, _) => map.to_string(),
    }
}

fn text_report(reflexion: &Reflexion, violations: &[&Violation], exceptions: &[&Excepted], known: &BTreeSet<Known>, scope: &Scope, map: &str) -> String {
    let mut out = String::new();
    let is_known = |violation: &Violation| violation.severity == "error" && known.contains(&known_key(violation));
    for violation in violations {
        let severity = if is_known(violation) { "known" } else { violation.severity };
        out += &format!("{}: {severity}[{}] {}\n", place(violation.file.as_deref(), violation.line, map), violation.rule, violation.message);
    }
    for exception in exceptions {
        let violation = &exception.violation;
        out += &format!("{}: allowed[{}] {}: allowed because {}\n", place(violation.file.as_deref(), violation.line, map), violation.rule, violation.message, exception.reason);
    }
    if !out.is_empty() {
        out.push('\n');
    }
    let counts = |violations: &[&Violation], exceptions: usize| {
        let errors = violations.iter().filter(|violation| violation.severity == "error").count();
        let agreed = violations.iter().filter(|violation| is_known(violation)).count();
        let warnings = violations.iter().filter(|violation| violation.severity == "warning").count();
        let agreed = if agreed > 0 { format!(" ({agreed} known)") } else { String::new() };
        format!("{}{agreed}, {}, {}", plural(errors, "error"), plural(warnings, "warning"), plural(exceptions, "exception"))
    };
    let summary = &reflexion.document["summary"];
    let all: Vec<&Violation> = reflexion.violations.iter().collect();
    if scope.whole() {
        out += &format!(
            "{}, {}: {}, {}, {}, {}\n",
            plural(summary["files"].as_u64().unwrap_or(0) as usize, "file"),
            plural(summary["sloc"].as_u64().unwrap_or(0) as usize, "line"),
            plural(summary["convergences"].as_u64().unwrap_or(0) as usize, "convergence"),
            plural(summary["divergences"].as_u64().unwrap_or(0) as usize, "divergence"),
            plural(summary["absences"].as_u64().unwrap_or(0) as usize, "absence"),
            counts(&all, reflexion.exceptions.len()),
        );
    } else {
        out += &format!("{}: {}\n", scope.0.join(", "), counts(violations, exceptions.len()));
        out += &format!("whole codebase: {}, {}\n", plural(summary["files"].as_u64().unwrap_or(0) as usize, "file"), counts(&all, reflexion.exceptions.len()));
    }
    out
}

/// GitHub's workflow commands, which it shows as annotations on the lines of a pull request.
fn github_report(violations: &[&Violation], known: &BTreeSet<Known>, map: &str) -> String {
    let data = |text: &str| text.replace('%', "%25").replace('\r', "%0D").replace('\n', "%0A");
    let property = |text: &str| data(text).replace(':', "%3A").replace(',', "%2C");
    let mut out = String::new();
    for violation in violations {
        let level = if violation.severity == "error" && !known.contains(&known_key(violation)) { "error" } else { "warning" };
        let line = violation.line.map(|line| format!(",line={line}")).unwrap_or_default();
        out += &format!("::{level} file={}{line},title={}::{}\n", property(violation.file.as_deref().unwrap_or(map)), property(violation.rule), data(&violation.message));
    }
    out
}

/// SARIF 2.1.0, which code scanning tools read.
fn sarif_report(violations: &[&Violation], known: &BTreeSet<Known>, map: &str) -> Value {
    let rules: BTreeSet<&str> = violations.iter().map(|violation| violation.rule).collect();
    let results: Vec<Value> = violations
        .iter()
        .map(|violation| {
            let level = if violation.severity == "error" && !known.contains(&known_key(violation)) { "error" } else { "warning" };
            let mut location = json!({"artifactLocation": {"uri": violation.file.as_deref().unwrap_or(map)}});
            if let Some(line) = violation.line {
                location["region"] = json!({"startLine": line});
            }
            json!({"ruleId": violation.rule, "level": level, "message": {"text": violation.message}, "locations": [{"physicalLocation": location}]})
        })
        .collect();
    json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [{
            "tool": {"driver": {
                "name": "tomography",
                "version": env!("CARGO_PKG_VERSION"),
                "rules": rules.into_iter().map(|rule| json!({"id": rule, "shortDescription": {"text": super::explain::summary(rule)}})).collect::<Vec<_>>(),
            }},
            "results": results,
        }],
    })
}

pub fn run(project: &Project, paths: &[PathBuf], format: Format, update: bool, no_baseline: bool) -> i32 {
    let (arch, facts) = match scan_project(project) {
        Ok(scanned) => scanned,
        Err(code) => return code,
    };
    let reflexion = reflect(&arch, &facts, Some(&project.root));
    let errors: BTreeSet<Known> = reflexion.violations.iter().filter(|violation| violation.severity == "error").map(known_key).collect();
    let baseline = project.baseline();
    if update {
        return update_baseline(&baseline, &errors);
    }
    let known = if no_baseline || !baseline.is_file() {
        BTreeSet::new()
    } else {
        match read_baseline(&baseline) {
            Ok(known) => known,
            Err(problem) => {
                eprintln!("{problem}");
                return 2;
            }
        }
    };
    let scope = match Scope::new(project, paths) {
        Ok(scope) => scope,
        Err(problem) => {
            eprintln!("{problem}");
            return 2;
        }
    };
    let violations: Vec<&Violation> = reflexion.violations.iter().filter(|violation| scope.holds(violation.file.as_deref())).collect();
    let exceptions: Vec<&Excepted> = reflexion.exceptions.iter().filter(|exception| scope.holds(exception.violation.file.as_deref())).collect();
    let map = project.map_label();
    match format {
        Format::Text => print!("{}", text_report(&reflexion, &violations, &exceptions, &known, &scope, &map)),
        Format::Json => {
            let mut document = reflexion.document.clone();
            if !scope.whole() {
                document["violations"] = violations.iter().map(|violation| violation.to_json()).collect();
                document["exceptions"] = exceptions.iter().map(|exception| exception.to_json()).collect();
            }
            println!("{}", serde_json::to_string_pretty(&document).unwrap_or_default());
        }
        Format::Github => print!("{}", github_report(&violations, &known, &map)),
        Format::Sarif => println!("{}", serde_json::to_string_pretty(&sarif_report(&violations, &known, &map)).unwrap_or_default()),
    }

    let shown: BTreeSet<Known> = violations.iter().filter(|violation| violation.severity == "error").map(|violation| known_key(violation)).collect();
    let new = shown.difference(&known).count();
    if known.is_empty() || !scope.whole() {
        return if new > 0 { 1 } else { 0 };
    }
    // The report goes to stdout, which a format may fill, so what the baseline finds goes to stderr.
    let fixed: Vec<&Known> = known.difference(&errors).collect();
    for (rule, place, message) in &fixed {
        eprintln!("baseline: {rule} at {place} is fixed, so take it out with `tomography check --update-baseline`: {message}");
    }
    eprintln!("baseline: {}, {} known, {} fixed and still listed", plural(new, "new error"), errors.intersection(&known).count(), fixed.len());
    if new > 0 || !fixed.is_empty() { 1 } else { 0 }
}
