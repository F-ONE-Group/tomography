//! `explain`: what each rule means, how to fix what it finds, and whether a comment can excuse it.

use serde_json::json;
use tomography::facts::EXCEPTION_MARK;
use tomography::reflect::EXCEPTABLE;

use super::Format;

struct Rule {
    id: &'static str,
    severity: &'static str,
    summary: &'static str,
    fix: &'static str,
    /// Whether what it finds is about a line of code, or about the file itself.
    about_a_line: bool,
}

const RULES: [Rule; 19] = [
    Rule {
        id: "forbidden-import",
        severity: "error",
        summary: "A file imports what the map doesn't permit: its module may not use the other one, or `rules.forbid_imports` names the file imported.",
        fix: "Import from a module the map permits, move the shared code to one, or permit the use under `rules.imports` if the map is what's wrong.",
        about_a_line: true,
    },
    Rule {
        id: "import-cycle",
        severity: "error",
        summary: "Files import each other in a ring. Type-only imports and imports inside a function don't count.",
        fix: "Move what both sides need into a file neither side imports from, or make one of the imports type-only or deferred.",
        about_a_line: false,
    },
    Rule {
        id: "private-import",
        severity: "error",
        summary: "A Python `_folder` is imported from outside the folder that holds it.",
        fix: "Import what the folder beside it exposes, or move the code out of the `_folder` if it is meant to be shared.",
        about_a_line: true,
    },
    Rule {
        id: "external-import",
        severity: "error",
        summary: "A module imports a third-party package that `rules.external_deny` denies it.",
        fix: "Reach the package through the module that is allowed to use it.",
        about_a_line: true,
    },
    Rule {
        id: "visibility",
        severity: "error",
        summary: "A file imports one that `rules.visible_to` makes visible only to others.",
        fix: "Go through one of the importers the rule names, or add this importer to the rule's `only` if it belongs there.",
        about_a_line: true,
    },
    Rule {
        id: "unmatched-link",
        severity: "error or warning",
        summary: "A name that a link matches has no counterpart in the other module. On the `from` side it uses what isn't there, which is an error; on the `to` side it is offered to no one, which is a warning.",
        fix: "Add or remove the counterpart, or regenerate the side that is generated.",
        about_a_line: true,
    },
    Rule {
        id: "stage-order",
        severity: "error",
        summary: "A stage of a pipeline imports a stage that runs after it.",
        fix: "Pass what the earlier stage needs in through the runner, or move it to a file both stages may import.",
        about_a_line: true,
    },
    Rule {
        id: "naming",
        severity: "warning",
        summary: "A file, class or function doesn't match the name patterns its module sets under `components`, or a subclass doesn't match `rules.subclasses`.",
        fix: "Rename it to match, or move it to the module whose names it has.",
        about_a_line: true,
    },
    Rule {
        id: "shape",
        severity: "error",
        summary: "A file exports more classes or functions than `rules.shape` permits for its module.",
        fix: "Give the extra class or function a file of its own, or stop exporting it.",
        about_a_line: true,
    },
    Rule {
        id: "single-use",
        severity: "warning",
        summary: "A component is used by fewer files of another module than `rules.single_use` asks.",
        fix: "Put it in the file that uses it, or share it with a second one.",
        about_a_line: false,
    },
    Rule {
        id: "forbidden-file",
        severity: "error",
        summary: "A file exists that `rules.forbid_files` says must not.",
        fix: "Move or rename the file, as the rule's reason says.",
        about_a_line: false,
    },
    Rule {
        id: "unpinned",
        severity: "error",
        summary: "A file of a module under `rules.pinned` has no pin, so the code meets the outside somewhere the map doesn't name.",
        fix: "Add a pin for the file under `pins`.",
        about_a_line: false,
    },
    Rule {
        id: "unmapped",
        severity: "error",
        summary: "A file belongs to no module.",
        fix: "Give its folder a module in the map, or list it under `ignore` if the map isn't meant to cover it.",
        about_a_line: false,
    },
    Rule {
        id: "level-split",
        severity: "warning",
        summary: "A folder sits beside modules but isn't one, so its files are on no module.",
        fix: "Make it a module too, or list it under `ignore`.",
        about_a_line: false,
    },
    Rule { id: "parse-error", severity: "error", summary: "A file could not be parsed.", fix: "Fix its syntax.", about_a_line: false },
    Rule {
        id: "pipeline-file",
        severity: "error",
        summary: "A file that a pipeline names as a stage, its runner or one of its `files` doesn't exist.",
        fix: "Correct the path in the map, or restore the file.",
        about_a_line: false,
    },
    Rule {
        id: "pin-file",
        severity: "error",
        summary: "A pin's file is not on the map: it doesn't exist, or no module holds it.",
        fix: "Correct the path in the map, or give the file's folder a module.",
        about_a_line: false,
    },
    Rule {
        id: "measurement-file",
        severity: "error",
        summary: "A file named under `measurements` can't be read, or measures something the map doesn't have.",
        fix: "Write it as `{\"measurements\": [{\"of\": \"kind:id\", \"title\": ..., \"measured_at\": ..., \"numbers\": [{\"label\": ..., \"value\": ...}]}]}`, with `of` naming a file, module, pin, pipeline or stage that exists.",
        about_a_line: false,
    },
    Rule {
        id: "exception",
        severity: "error",
        summary: "A `tomography-allow` comment names no rule it can excuse, gives no reason, or excuses nothing.",
        fix: "Name the rule and the reason after a colon, or delete the comment once it has nothing left to excuse.",
        about_a_line: false,
    },
];

/// One sentence on what a rule finds.
pub fn summary(rule: &str) -> &'static str {
    RULES.iter().find(|known| known.id == rule).map_or("", |known| known.summary)
}

fn exception(rule: &Rule) -> String {
    if !EXCEPTABLE.contains(&rule.id) {
        return "A comment can't excuse it: it needs fixing.".to_string();
    }
    if rule.about_a_line && rule.id != "naming" {
        format!("To excuse it, put `{EXCEPTION_MARK} {}: <reason>` in a comment on the line, or on the line above it.", rule.id)
    } else {
        format!(
            "To excuse it, put `{EXCEPTION_MARK}-file {}: <reason>` in a comment anywhere in the file{}.",
            rule.id,
            if rule.id == "naming" { format!(", or `{EXCEPTION_MARK} naming: <reason>` above a class or function") } else { String::new() }
        )
    }
}

pub fn run(rule: Option<&str>, format: Format) -> i32 {
    let as_json = |rule: &Rule| json!({"rule": rule.id, "severity": rule.severity, "summary": rule.summary, "fix": rule.fix, "exceptable": EXCEPTABLE.contains(&rule.id), "exception": exception(rule)});
    match rule {
        None if format == Format::Json => println!("{}", serde_json::to_string_pretty(&RULES.iter().map(as_json).collect::<Vec<_>>()).unwrap_or_default()),
        None => {
            for rule in &RULES {
                println!("{:<18}{}", rule.id, rule.summary);
            }
            println!("\n`tomography explain <rule>` says how to fix what a rule finds, and how to excuse it.");
        }
        Some(id) => {
            let Some(rule) = RULES.iter().find(|rule| rule.id == id) else {
                eprintln!("explain: there is no rule {id}. `tomography explain` lists them");
                return 2;
            };
            if format == Format::Json {
                println!("{}", serde_json::to_string_pretty(&as_json(rule)).unwrap_or_default());
            } else {
                println!("{} ({})\n\n{}\n\nFix: {}\n\n{}", rule.id, rule.severity, rule.summary, rule.fix, exception(rule));
            }
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rule_a_comment_can_excuse_is_explained() {
        for rule in EXCEPTABLE {
            assert!(RULES.iter().any(|known| known.id == rule), "{rule} is not explained");
        }
    }
}
