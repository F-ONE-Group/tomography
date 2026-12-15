//! The commands of the `tomography` program.

use std::path::PathBuf;

use indexmap::IndexMap;
use tomography::facts::FileFacts;
use tomography::lang::scan;
use tomography::map::ArchMap;
use tomography::project::Project;

pub mod check;
pub mod complexity;
pub mod explain;
pub mod export;
pub mod facts;
pub mod init;
pub mod serve;
pub mod show;
pub mod theme;

/// The built board, put inside the program by the build script.
pub mod assets {
    include!(concat!(env!("OUT_DIR"), "/assets.rs"));
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Format {
    /// One finding a line, as editors and people read them.
    Text,
    /// The whole result document.
    Json,
    /// SARIF 2.1.0, for code scanning.
    Sarif,
    /// GitHub workflow commands, which annotate a pull request.
    Github,
}

/// A count with its noun, in the singular for one.
pub fn plural(count: usize, noun: &str) -> String {
    match (count, noun.ends_with('s')) {
        (1, _) => format!("1 {noun}"),
        (_, true) => format!("{count} {noun}es"),
        (_, false) => format!("{count} {noun}s"),
    }
}

/// Adds the facts other tools found, for files in languages Tomography doesn't read. They count like its own.
pub fn add_facts(arch: &mut ArchMap, facts: &mut IndexMap<String, FileFacts>, given: &[PathBuf]) -> Result<(), String> {
    for file in given {
        let text = std::fs::read_to_string(file).map_err(|error| format!("facts: can't read {}: {error}", file.display()))?;
        let document = serde_json::from_str(&text).map_err(|_| format!("facts: {} is not JSON", file.display()))?;
        let added = tomography::facts_document::read(&document).map_err(|problem| format!("facts: {}: {problem}", file.display()))?;
        arch.also_scanned(added.values().map(|file| file.lang.as_str()));
        facts.extend(added);
    }
    Ok(())
}

/// A project's map and the facts of its code, or the exit code after saying what went wrong.
pub fn scan_project(project: &Project) -> Result<(ArchMap, IndexMap<String, FileFacts>), i32> {
    let mut arch = project.load().map_err(|problems| {
        for problem in problems {
            eprintln!("{problem}");
        }
        2
    })?;
    let mut facts = scan(&project.root).map_err(|error| {
        eprintln!("scan: {error}");
        2
    })?;
    add_facts(&mut arch, &mut facts, &project.facts).map_err(|problem| {
        eprintln!("{problem}");
        2
    })?;
    Ok((arch, facts))
}
