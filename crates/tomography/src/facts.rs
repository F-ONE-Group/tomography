//! What static analysis finds in one file, whatever its language.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use indexmap::IndexMap;
use regex::Regex;
use serde::Serialize;

pub const EXCEPTION_MARK: &str = "tomography-allow";

#[derive(Debug, Clone, Default, Serialize)]
pub struct FunctionFacts {
    pub name: String,
    pub line: usize,
    pub lines: usize,
    pub complexity: usize,
    pub exported: bool,
    /// Each by its last name: `@app.get("/x")` is get.
    pub decorators: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ClassFacts {
    pub name: String,
    pub line: usize,
    pub lines: usize,
    pub exported: bool,
    pub methods: Vec<FunctionFacts>,
    /// As written, without any module: `pydantic.BaseModel` is BaseModel.
    pub bases: Vec<String>,
    pub decorators: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ImportFacts {
    /// What is imported, as the language names it: a dotted name, or a specifier.
    pub module: String,
    /// The names taken from it, which may be submodules of it.
    pub names: Vec<String>,
    pub line: usize,
    /// Only for types, so nothing runs because of it.
    pub type_only: bool,
    /// Inside a function body, or a dynamic import.
    pub deferred: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ExceptionFacts {
    pub rule: String,
    pub reason: String,
    /// Where the comment is.
    pub line: usize,
    /// The line it excuses, or none for the file itself.
    pub covers: Option<usize>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct FileFacts {
    /// Posix path relative to the scanned root.
    pub path: String,
    pub lang: String,
    pub sloc: usize,
    pub lines: usize,
    pub classes: Vec<ClassFacts>,
    pub functions: Vec<FunctionFacts>,
    pub imports: Vec<ImportFacts>,
    /// Names declared here and exported, with the line of each.
    pub exports: IndexMap<String, usize>,
    /// (Exposed name, its original name, from where).
    pub reexports: Vec<(String, String, String)>,
    pub exceptions: Vec<ExceptionFacts>,
    pub parse_error: Option<String>,
    /// Where each import leads, when whoever found the facts has already worked that out.
    #[serde(skip)]
    pub resolved: Option<Vec<ResolvedImport>>,
    /// Whether the file only stands for its folder, where its name alone doesn't say so.
    #[serde(skip)]
    pub entry: bool,
}

/// An import that has been followed: to a file of the codebase, or to a package outside it.
#[derive(Debug, Clone, Default)]
pub struct ResolvedImport {
    pub target: Option<String>,
    pub package: Option<String>,
    pub line: usize,
    pub type_only: bool,
    pub deferred: bool,
}

impl FileFacts {
    pub fn new(path: &str, lang: &str) -> FileFacts {
        FileFacts { path: path.to_string(), lang: lang.to_string(), ..FileFacts::default() }
    }

    /// Whether the file only stands for its folder, as `__init__.py` and `index.ts` do.
    pub fn is_package_entry(&self) -> bool {
        self.entry || matches!(self.path.rsplit('/').next(), Some("__init__.py" | "index.ts" | "index.tsx"))
    }

    pub fn is_package_marker(&self) -> bool {
        self.is_package_entry() && self.classes.is_empty() && self.functions.is_empty()
    }

    /// Its functions, then the methods of its classes.
    pub fn all_functions(&self) -> impl Iterator<Item = &FunctionFacts> {
        self.functions.iter().chain(self.classes.iter().flat_map(|class| class.methods.iter()))
    }

    pub fn complexity(&self) -> usize {
        self.all_functions().map(|function| function.complexity).sum()
    }

    pub fn max_complexity(&self) -> usize {
        self.all_functions().map(|function| function.complexity).max().unwrap_or(0)
    }
}

/// A comment as an analyzer found it: its first and last line, its text, and whether it follows code on its line.
pub type Comment = (usize, usize, String, bool);

static EXCEPTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"(?s)\A{EXCEPTION_MARK}(-file)?\b([^:]*):?(.*)\z")).expect("a fixed pattern"));

/// Reads `tomography-allow` comments.
///
/// A comment beside code covers that line, and one on its own covers the next line of code.
/// `tomography-allow-file` covers the file itself.
pub fn exceptions_in(mut comments: Vec<Comment>) -> Vec<ExceptionFacts> {
    let standalone: BTreeSet<usize> = comments.iter().filter(|comment| !comment.3).flat_map(|comment| comment.0..=comment.1).collect();
    comments.sort();
    let mut found = Vec::new();
    for (first, last, text, beside_code) in comments {
        let Some(parts) = EXCEPTION.captures(text.trim()) else { continue };
        let covers = if parts.get(1).is_some() {
            None
        } else {
            let mut line = if beside_code { first } else { last + 1 };
            while standalone.contains(&line) {
                line += 1;
            }
            Some(line)
        };
        found.push(ExceptionFacts {
            rule: parts[2].trim().to_string(),
            reason: parts[3].split_whitespace().collect::<Vec<_>>().join(" "),
            line: first,
            covers,
        });
    }
    found
}

/// The lines of a text, split wherever Python's `str.splitlines` would split it.
pub fn text_lines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((at, ch)) = chars.next() {
        let breaks = matches!(ch, '\n' | '\r' | '\x0b' | '\x0c' | '\x1c' | '\x1d' | '\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}');
        if !breaks {
            continue;
        }
        lines.push(&text[start..at]);
        let mut next = at + ch.len_utf8();
        if ch == '\r' && chars.peek().is_some_and(|(_, following)| *following == '\n') {
            chars.next();
            next += 1;
        }
        start = next;
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}

/// The lines of some bytes, split at `\n`, `\r\n` and `\r` only.
pub fn byte_lines(data: &[u8]) -> Vec<&[u8]> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut at = 0;
    while at < data.len() {
        if data[at] == b'\n' || data[at] == b'\r' {
            lines.push(&data[start..at]);
            if data[at] == b'\r' && data.get(at + 1) == Some(&b'\n') {
                at += 1;
            }
            start = at + 1;
        }
        at += 1;
    }
    if start < data.len() {
        lines.push(&data[start..]);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_split_where_python_splits_them() {
        assert_eq!(text_lines("a\nb\r\nc\rd"), ["a", "b", "c", "d"]);
        assert_eq!(text_lines("a\n"), ["a"]);
        assert_eq!(text_lines("a\n\n"), ["a", ""]);
        assert_eq!(text_lines(""), Vec::<&str>::new());
        assert_eq!(byte_lines(b"a\r\n\r\nb").len(), 3);
    }
}
