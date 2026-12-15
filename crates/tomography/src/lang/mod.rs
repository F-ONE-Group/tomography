//! Walks a codebase and hands each source file to the analyzer for its language.

use std::io;
use std::path::Path;

use indexmap::IndexMap;
use rayon::prelude::*;

use crate::facts::{FileFacts, ImportFacts};

pub mod python;
mod tree;
pub mod typescript;

/// Folders no scan goes into.
pub const SKIP_DIRS: [&str; 14] = [
    ".git", "__pycache__", ".venv", "venv", "node_modules", ".mypy_cache", ".pytest_cache", ".ruff_cache", ".tox", "dist", "build", "site-packages",
    "storybook-static", "coverage",
];

pub fn language_of(path: &str) -> Option<&'static str> {
    let name = path.rsplit('/').next().unwrap_or(path);
    match name.rfind('.').filter(|at| *at > 0).map(|at| &name[at..]) {
        Some(".py") => Some("python"),
        Some(".ts" | ".tsx" | ".mts" | ".cts") => Some("typescript"),
        Some(".css") => Some("css"),
        _ => None,
    }
}

/// Every source file under root as a posix relative path, sorted so scans are reproducible.
pub fn discover(root: &Path) -> io::Result<Vec<String>> {
    if !std::fs::metadata(root)?.is_dir() {
        return Err(io::Error::new(io::ErrorKind::NotADirectory, format!("Not a directory: {}", root.display())));
    }
    let mut found = Vec::new();
    let mut folders = vec![String::new()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(root.join(&folder))? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let relative = if folder.is_empty() { name.clone() } else { format!("{folder}/{name}") };
            let kind = entry.file_type()?;
            // A link to a folder is not followed, so a scan can't loop or leave the root.
            if kind.is_dir() {
                if !SKIP_DIRS.contains(&name.as_str()) && !name.starts_with('.') {
                    folders.push(relative);
                }
            } else if language_of(&name).is_some() && (kind.is_file() || std::fs::metadata(entry.path()).is_ok_and(|target| target.is_file())) {
                found.push(relative);
            }
        }
    }
    found.sort();
    Ok(found)
}

/// A file's text. Nearly everything is UTF-8, and reading the rest byte for byte keeps a stray legacy file in the scan.
pub fn read(path: &Path) -> io::Result<String> {
    let data = std::fs::read(path)?;
    Ok(match String::from_utf8(data) {
        Ok(text) => text.strip_prefix('\u{feff}').map(str::to_string).unwrap_or(text),
        Err(error) => error.into_bytes().into_iter().map(char::from).collect(),
    })
}

pub fn analyze_file(path: &str, source: &str) -> FileFacts {
    match language_of(path) {
        Some("python") => python::analyze(path, source),
        Some("css") => typescript::analyze_css(path, source),
        _ => typescript::analyze(path, source),
    }
}

/// The facts of every source file under root, in the order of their paths.
pub fn scan(root: &Path) -> io::Result<IndexMap<String, FileFacts>> {
    let analyzed: Vec<io::Result<(String, FileFacts)>> = discover(root)?
        .into_par_iter()
        .map(|relative| {
            let source = read(&root.join(&relative))?;
            let facts = analyze_file(&relative, &source);
            Ok((relative, facts))
        })
        .collect();
    analyzed.into_iter().collect()
}

/// Resolves any file's imports, using the rules of that file's language.
pub struct SourceResolver<'a> {
    python: python::Resolver<'a>,
    web: typescript::Resolver<'a>,
}

impl<'a> SourceResolver<'a> {
    pub fn new(paths: &[String], roots: &[String], root: Option<&Path>, facts: &'a IndexMap<String, FileFacts>, entries: &[String]) -> SourceResolver<'a> {
        let (python, web): (Vec<String>, Vec<String>) = paths.iter().cloned().partition(|path| language_of(path) == Some("python"));
        SourceResolver { python: python::Resolver::new(&python, roots, facts, entries), web: typescript::Resolver::new(&web, root, facts, entries) }
    }

    pub fn resolve(&self, importer: &str, import: &ImportFacts) -> Vec<String> {
        if language_of(importer) == Some("python") { self.python.resolve(import) } else { self.web.resolve(importer, import) }
    }

    pub fn external_package(&self, importer: &str, import: &ImportFacts) -> Option<String> {
        if language_of(importer) == Some("python") {
            import.module.split('.').next().filter(|package| !package.is_empty()).map(str::to_string)
        } else {
            self.web.external_package(importer, import)
        }
    }
}
