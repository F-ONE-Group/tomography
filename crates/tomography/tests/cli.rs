//! The `tomography` command, run as a user would run it.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// A project in a folder of its own, removed again when it goes out of scope.
struct Project(PathBuf);

impl Project {
    fn new(files: &[(&str, &str)]) -> Project {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("tomography-cli-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let project = Project(root);
        for (path, text) in files {
            project.write(path, text);
        }
        project
    }

    fn write(&self, path: &str, text: &str) {
        let target = self.0.join(path);
        std::fs::create_dir_all(target.parent().expect("a file is in a folder")).expect("the folder can be made");
        std::fs::write(target, text).expect("the file can be written");
    }

    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.0.join(path)).expect("the file is there")
    }

    /// Runs the command in the project's folder. Gives its exit code, what it printed, and what it said beside that.
    fn run(&self, arguments: &[&str]) -> (i32, String, String) {
        self.run_in(&self.0, arguments)
    }

    fn run_in(&self, folder: &Path, arguments: &[&str]) -> (i32, String, String) {
        let output = Command::new(env!("CARGO_BIN_EXE_tomography")).args(arguments).current_dir(folder).output().expect("the command runs");
        (output.status.code().unwrap_or(-1), String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"), String::from_utf8_lossy(&output.stderr).replace("\r\n", "\n"))
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const MAP: &str = "
name: t
modules:
  - {id: a, folder: a, at: [0, 0], components: {file: '*_a.py'}}
  - {id: b, folder: b, at: [10, 0]}
rules:
  imports: {a: [b]}
  limits: {complexity: 1}
";

fn project() -> Project {
    Project::new(&[
        ("tomography.yaml", MAP),
        ("a/x_a.py", "from b import y\n"),
        ("a/wrong.py", "def f(v):\n    if v:\n        pass\n"),
        ("b/y.py", "from a import x_a\n"),
    ])
}

#[test]
fn check_lists_findings_one_a_line_and_fails_on_errors() {
    let (code, out, _) = project().run(&["check"]);
    assert_eq!(code, 1);
    assert_eq!(
        out,
        "b/y.py:1: error[forbidden-import] b must not import a: a/x_a.py\n\
         a/x_a.py: error[import-cycle] import cycle of 2 files: a/x_a.py, b/y.py\n\
         b/y.py: error[import-cycle] import cycle of 2 files: a/x_a.py, b/y.py\n\
         a/wrong.py: warning[naming] file wrong.py should match *_a.py\n\
         \n\
         3 files, 5 lines: 1 convergence, 1 divergence, 0 absences, 3 errors, 1 warning, 0 exceptions\n"
    );
}

#[test]
fn a_clean_codebase_passes() {
    let (code, out, _) = Project::new(&[("tomography.yaml", MAP), ("a/x_a.py", "from b import y\n"), ("b/y.py", "")]).run(&["check"]);
    assert_eq!((code, out.as_str()), (0, "2 files, 1 line: 1 convergence, 0 divergences, 0 absences, 0 errors, 0 warnings, 0 exceptions\n"));
}

#[test]
fn the_map_is_found_from_a_folder_below_it_and_paths_scope_the_report() {
    let project = project();
    let (code, out, _) = project.run_in(&project.0.join("a"), &["check", "wrong.py"]);
    assert_eq!(code, 0, "a warning alone doesn't fail a scoped check");
    assert_eq!(out, "a/wrong.py: warning[naming] file wrong.py should match *_a.py\n\na/wrong.py: 0 errors, 1 warning, 0 exceptions\nwhole codebase: 3 files, 3 errors, 1 warning, 0 exceptions\n");
    let (code, out, _) = project.run(&["check", "b"]);
    assert_eq!(code, 1);
    assert!(out.contains("b: 2 errors, 0 warnings, 0 exceptions"), "{out}");
    let (code, _, said) = project.run(&["check", "../elsewhere"]);
    assert_eq!(code, 2);
    assert!(said.starts_with("scan: ../elsewhere is outside "), "{said}");
}

#[test]
fn the_baseline_lets_known_errors_pass_and_fails_a_new_one_or_a_fixed_one() {
    let project = project();
    let (code, out, _) = project.run(&["check", "--update-baseline"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("baseline: 3 known errors written to "), "{out}");
    let listed: Value = serde_json::from_str(&project.read("tomography.baseline.json")).expect("the baseline is JSON");
    assert_eq!(listed[0], serde_json::json!({"rule": "forbidden-import", "where": "b/y.py", "message": "b must not import a: a/x_a.py"}));

    let (code, out, said) = project.run(&["check"]);
    assert_eq!(code, 0, "{said}");
    assert!(out.contains("b/y.py:1: known[forbidden-import]") && out.contains("3 errors (3 known)"), "{out}");
    assert_eq!(said, "baseline: 0 new errors, 3 known, 0 fixed and still listed\n");

    let (code, _, _) = project.run(&["check", "--no-baseline"]);
    assert_eq!(code, 1, "without the baseline every error fails");

    project.write("b/z.py", "import sqlalchemy\nfrom a import x_a\n");
    let (code, _, said) = project.run(&["check"]);
    assert_eq!(code, 1);
    assert!(said.contains("baseline: 1 new error, 3 known, 0 fixed and still listed"), "{said}");

    project.write("b/z.py", "");
    project.write("b/y.py", "");
    let (code, _, said) = project.run(&["check"]);
    assert_eq!(code, 1, "a listed error that is gone has to come off the list");
    assert!(said.contains("is fixed, so take it out with `tomography check --update-baseline`") && said.contains("3 fixed and still listed"), "{said}");

    let (code, out, _) = project.run(&["check", "--update-baseline"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("baseline: no errors, so there is no "), "{out}");
    assert!(!project.0.join("tomography.baseline.json").exists(), "an empty baseline is removed");
}

#[test]
fn the_other_formats_carry_the_same_findings() {
    let project = project();
    let (code, out, _) = project.run(&["check", "--format", "json"]);
    let document: Value = serde_json::from_str(&out).expect("the report is JSON");
    assert_eq!((code, document["schema"].as_u64(), document["summary"]["errors"].as_u64()), (1, Some(1), Some(3)));
    let (_, out, _) = project.run(&["check", "a", "--format", "json"]);
    let scoped: Value = serde_json::from_str(&out).expect("the report is JSON");
    assert_eq!(scoped["violations"].as_array().map(Vec::len), Some(2), "a scoped document lists only the findings in scope");
    assert_eq!(scoped["summary"], document["summary"]);

    let (_, out, _) = project.run(&["check", "--format", "github"]);
    assert_eq!(out.lines().next(), Some("::error file=b/y.py,line=1,title=forbidden-import::b must not import a: a/x_a.py"));
    assert!(out.contains("::warning file=a/wrong.py,title=naming::"), "{out}");

    let (_, out, _) = project.run(&["check", "--format", "sarif"]);
    let sarif: Value = serde_json::from_str(&out).expect("the report is JSON");
    assert_eq!(sarif["version"], "2.1.0");
    assert_eq!(sarif["runs"][0]["results"][0]["locations"][0]["physicalLocation"], serde_json::json!({"artifactLocation": {"uri": "b/y.py"}, "region": {"startLine": 1}}));
}

#[test]
fn what_cant_run_says_why_and_exits_2() {
    let empty = Project::new(&[("readme.txt", "")]);
    let (code, _, said) = empty.run(&["check"]);
    assert_eq!(code, 2);
    assert!(said.starts_with("map: no tomography.yaml here or in any folder above."), "{said}");
    let broken = Project::new(&[("tomography.yaml", "modules: [{id: a, folder: a, colour: red}]\nrules: {imports: {a: [ghost]}}\n")]);
    let (code, _, said) = broken.run(&["check"]);
    assert_eq!(code, 2);
    assert_eq!(said, "map: module a: unknown keys colour; use id, label, zone, lang, folder, entry, components, at, size, meta\nmap: rules.imports.a: unknown module ghost\n");
}

#[test]
fn complexity_lists_what_goes_over_and_never_fails() {
    let (code, out, _) = project().run(&["complexity"]);
    assert_eq!((code, out.as_str()), (0, "a/wrong.py:1: f has complexity 2, limit 1\n\n1 finding over the limits: complexity 1\n"));
}

#[test]
fn show_says_what_a_file_that_isnt_there_yet_would_be_held_to() {
    let (code, out, _) = project().run(&["show", "a/new_a.py"]);
    assert_eq!(code, 0);
    assert_eq!(out, "a/new_a.py (not there yet)\nmodule       a (a), zone default\nnames        file *_a.py\nmay import   b\nimported by  nothing\n");
    let (_, out, _) = project().run(&["show", "nowhere/x.py"]);
    assert!(out.contains("module       none: it would be unplaced"), "{out}");
    let (_, out, _) = project().run(&["show", "b", "--format", "json"]);
    let card: Value = serde_json::from_str(&out).expect("the card is JSON");
    assert_eq!((card["kind"].as_str(), card["imported_by"][0].as_str(), card["code"]["errors"].as_u64()), (Some("module"), Some("a"), Some(2)));
}

#[test]
fn explain_knows_every_rule_check_can_report() {
    let project = project();
    let (_, listed, _) = project.run(&["explain"]);
    let (_, out, _) = project.run(&["check", "--format", "json"]);
    let document: Value = serde_json::from_str(&out).expect("the report is JSON");
    for violation in document["violations"].as_array().expect("there are findings") {
        let rule = violation["rule"].as_str().unwrap_or("");
        assert!(listed.lines().any(|line| line.starts_with(rule)), "{rule} is not explained");
    }
    let (code, out, _) = project.run(&["explain", "import-cycle"]);
    assert_eq!(code, 0);
    assert!(out.contains("tomography-allow-file import-cycle: <reason>"), "{out}");
    assert_eq!(project.run(&["explain", "nonsense"]).0, 2);
}

#[test]
fn init_drafts_a_map_that_describes_the_code_and_forbids_nothing() {
    let project = Project::new(&[
        ("backend/api/orders.py", "from services.orders import load\nfrom services import pricing\n"),
        ("backend/services/orders.py", "from repos import order_repo\ndef load(): pass\n"),
        ("backend/services/pricing.py", ""),
        ("backend/repos/order_repo.py", "import sqlalchemy\n"),
        ("backend/tests/test_orders.py", "from api import orders\n"),
        ("web/src/pages/Orders.tsx", "import { load } from '../data/orders'\nexport const Orders = () => load()\n"),
        ("web/src/data/orders.ts", "export const load = () => fetch('/orders')\n"),
        ("web/vite.config.ts", "export default {}\n"),
        ("manage.py", "import backend\n"),
    ]);
    let (code, out, said) = project.run(&["init"]);
    assert_eq!(code, 0, "{said}");
    assert!(out.contains("with 5 modules.") && out.contains("0 errors, 0 warnings"), "{out}");
    let map = project.read("tomography.yaml");
    assert!(map.contains("roots: [\"backend\"]"), "{map}");
    assert!(map.contains("    api: [services]\n") && map.contains("    services: [repos]\n") && map.contains("    pages: [data]\n"), "{map}");
    assert!(map.contains("  - \"manage.py\"\n"), "a file beside the modules is listed under ignore: {map}");

    let (code, out, _) = project.run(&["check"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.ends_with("6 files, 8 lines: 3 convergences, 0 divergences, 0 absences, 0 errors, 0 warnings, 0 exceptions\n"), "{out}");
    let (code, _, said) = project.run(&["init"]);
    assert_eq!(code, 2);
    assert!(said.contains("is there already. Use --force to write over it"), "{said}");
}

#[test]
fn export_writes_the_document_or_a_page_holding_it_whatever_the_scan_finds() {
    let project = project();
    project.write("tomography.css", "tomography-board { --tomography-critical: #c62828; }\n");
    let (code, out, _) = project.run(&["export"]);
    assert_eq!(code, 0, "errors in the code don't fail an export");
    assert_eq!(serde_json::from_str::<Value>(&out).expect("the document is JSON")["map"], "t");
    let (code, _, said) = project.run(&["export", "--html", "-o", "board.html"]);
    if said.contains("this build has no board in it") {
        return; // The board is built by npm, and this run of the tests has none.
    }
    assert_eq!(code, 0, "{said}");
    let page = project.read("board.html");
    assert!(page.contains(r#"<script id="tomography-data" type="application/json">{"schema":1,"#), "the data is in the page");
    assert!(page.contains("--tomography-critical: #c62828"), "the project's theme is in the page");
}

#[test]
fn facts_from_another_tool_join_the_check() {
    let project = Project::new(&[
        ("tomography.yaml", "modules:\n  - {id: app, lang: kotlin, folder: app, at: [0, 0]}\n  - {id: data, lang: kotlin, folder: data, at: [10, 0]}\nrules: {imports: {app: [data]}}\n"),
        ("kotlin.json", r#"{"schema": 1, "files": [
            {"path": "app/Home.kt", "lang": "kotlin", "sloc": 4, "imports": [{"target": "data/Orders.kt", "line": 1}]},
            {"path": "data/Orders.kt", "lang": "kotlin", "sloc": 9, "imports": [{"target": "app/Home.kt", "line": 4, "deferred": true}]}]}"#),
    ]);
    let (code, out, _) = project.run(&["check"]);
    assert_eq!((code, out.as_str()), (0, "0 files, 0 lines: 0 convergences, 0 divergences, 0 absences, 0 errors, 0 warnings, 0 exceptions\n"));
    let (code, out, _) = project.run(&["check", "--facts", "kotlin.json"]);
    assert_eq!(code, 1);
    assert_eq!(out, "data/Orders.kt:4: error[forbidden-import] data must not import app: app/Home.kt (deferred)\n\n2 files, 13 lines: 1 convergence, 1 divergence, 0 absences, 1 error, 0 warnings, 0 exceptions\n");
    let (_, out, _) = project.run(&["facts", "--facts", "kotlin.json"]);
    let written: Value = serde_json::from_str(&out).expect("the facts are JSON");
    assert_eq!(written["files"][0]["imports"][0]["target"], "data/Orders.kt");
}
