//! Static analysis of TypeScript and CSS. Parses source text; never executes target code.

use std::collections::{BTreeSet, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;

use indexmap::IndexMap;
use regex::Regex;
use serde_json::Value;
use tree_sitter::Node;

use super::tree::{children, follows_code, line, named, parse, text, walk};
use crate::facts::{byte_lines, exceptions_in, text_lines, ClassFacts, Comment, FileFacts, FunctionFacts, ImportFacts, EXCEPTION_MARK};

/// Each of these adds a decision path, on top of the 1 every function starts with.
const BRANCHES: [&str; 8] =
    ["if_statement", "for_statement", "for_in_statement", "while_statement", "do_statement", "catch_clause", "ternary_expression", "switch_case"];
const SHORT_CIRCUIT: [&str; 3] = ["&&", "||", "??"];
const FUNCTIONS: [&str; 4] = ["arrow_function", "function_expression", "generator_function", "method_definition"];
const DECLARED_FUNCTIONS: [&str; 2] = ["function_declaration", "generator_function_declaration"];
const DECLARED_CLASSES: [&str; 2] = ["class_declaration", "abstract_class_declaration"];
const VARIABLES: [&str; 2] = ["lexical_declaration", "variable_declaration"];

fn complexity(node: Node, source: &str) -> usize {
    let mut total = 1;
    for current in walk(node) {
        if BRANCHES.contains(&current.kind()) {
            total += 1;
        } else if current.kind() == "binary_expression" {
            let operator = current.child_by_field_name("operator").map(|operator| text(operator, source));
            if operator.is_some_and(|operator| SHORT_CIRCUIT.contains(&operator)) {
                total += 1;
            }
        }
    }
    total
}

fn span(node: Node) -> usize {
    node.end_position().row - node.start_position().row + 1
}

fn name(node: Node, source: &str) -> String {
    node.child_by_field_name("name").map_or("default", |name| text(name, source)).to_string()
}

/// A string literal without its quotes.
fn string_value(node: Node, source: &str) -> String {
    let mut inside = text(node, source).chars();
    inside.next();
    inside.next_back();
    inside.as_str().to_string()
}

fn has_child(node: Node, kind: &str) -> bool {
    children(node).iter().any(|child| child.kind() == kind)
}

/// `import type ...`, or a named import where every single name is `type`.
fn is_type_only(statement: Node) -> bool {
    if has_child(statement, "type") {
        return true;
    }
    let Some(clause) = children(statement).into_iter().find(|child| child.kind() == "import_clause") else { return false };
    let parts = named(clause);
    if parts.iter().any(|part| matches!(part.kind(), "identifier" | "namespace_import")) {
        return false;
    }
    let specifiers: Vec<Node> =
        parts.into_iter().filter(|part| part.kind() == "named_imports").flat_map(named).filter(|part| part.kind() == "import_specifier").collect();
    !specifiers.is_empty() && specifiers.into_iter().all(|specifier| has_child(specifier, "type"))
}

/// The names an import takes: "default", "*" for a namespace, or none for a side effect.
fn imported_names(statement: Node, source: &str) -> Vec<String> {
    let mut names = Vec::new();
    let clause = children(statement).into_iter().find(|child| child.kind() == "import_clause");
    for child in clause.map(named).unwrap_or_default() {
        match child.kind() {
            "identifier" => names.push("default".to_string()),
            "namespace_import" => names.push("*".to_string()),
            "named_imports" => names.extend(named(child).into_iter().filter(|part| part.kind() == "import_specifier").map(|part| name(part, source))),
            _ => {}
        }
    }
    names
}

/// (Name it's exposed as, name it has here) for each entry of `export { a, b as c }`.
fn exposed_names(statement: Node, source: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    for clause in named(statement).into_iter().filter(|child| child.kind() == "export_clause") {
        for specifier in named(clause).into_iter().filter(|child| child.kind() == "export_specifier") {
            let original = name(specifier, source);
            let exposed = specifier.child_by_field_name("alias").map_or_else(|| original.clone(), |alias| text(alias, source).to_string());
            pairs.push((exposed, original));
        }
    }
    pairs
}

fn record_reexports(statement: Node, from: &str, source: &str, facts: &mut FileFacts) {
    let pairs = exposed_names(statement, source);
    if !pairs.is_empty() {
        facts.reexports.extend(pairs.into_iter().map(|(exposed, original)| (exposed, original, from.to_string())));
        return;
    }
    match named(statement).into_iter().find(|child| child.kind() == "namespace_export") {
        // export * as ns from './x'
        Some(namespace) => {
            if let Some(identifier) = named(namespace).into_iter().find(|child| child.kind() == "identifier") {
                facts.reexports.push((text(identifier, source).to_string(), "*".to_string(), from.to_string()));
            }
        }
        // export * from './x'
        None => facts.reexports.push(("*".to_string(), "*".to_string(), from.to_string())),
    }
}

fn blank(bytes: &[u8]) -> bool {
    bytes.iter().all(u8::is_ascii_whitespace)
}

/// Lines with code on them: a line that only holds a comment doesn't count.
fn sloc(source: &str, comments: &[Node]) -> usize {
    let lines = byte_lines(source.as_bytes());
    let mut code: HashSet<usize> = (0..lines.len()).filter(|row| !blank(lines[*row])).collect();
    for node in comments {
        let (first, last) = (node.start_position(), node.end_position());
        for row in first.row..(last.row + 1).min(lines.len()) {
            let before = if row == first.row { &lines[row][..first.column.min(lines[row].len())] } else { &[][..] };
            let after = if row == last.row { &lines[row][last.column.min(lines[row].len())..] } else { &[][..] };
            if blank(before) && blank(after) {
                code.remove(&row);
            }
        }
    }
    code.len()
}

fn comments_of(source: &str, comments: &[Node]) -> Vec<Comment> {
    comments
        .iter()
        .map(|node| {
            let raw = text(*node, source);
            let inside = match raw.strip_prefix("/*") {
                Some(block) => block.strip_suffix("*/").unwrap_or(block).trim_matches(['*', ' ', '\t', '\r', '\n']),
                None => raw.get(2..).unwrap_or(""),
            };
            (line(*node), node.end_position().row + 1, inside.to_string(), follows_code(*node, source))
        })
        .collect()
}

/// A decorator by its last name, called or not: `@Get("/x")`, `@http.Get("/x")` and `@Get` are all Get.
fn decorator_name(node: Node, source: &str) -> String {
    let mut target = named(node).into_iter().next();
    if target.is_some_and(|found| found.kind() == "call_expression") {
        target = target.and_then(|found| found.child_by_field_name("function"));
    }
    if target.is_some_and(|found| found.kind() == "member_expression") {
        target = target.and_then(|found| found.child_by_field_name("property"));
    }
    target.map(|found| text(found, source).to_string()).unwrap_or_default()
}

/// The decorators written on a declaration, or on the `export` in front of it.
fn decorators(node: Node, source: &str) -> Vec<String> {
    children(node).into_iter().filter(|child| child.kind() == "decorator").map(|child| decorator_name(child, source)).filter(|name| !name.is_empty()).collect()
}

fn class_facts(node: Node, exported: bool, outer: Vec<String>, source: &str) -> ClassFacts {
    let mut facts = ClassFacts {
        name: name(node, source),
        line: line(node),
        lines: span(node),
        exported,
        decorators: outer.into_iter().chain(decorators(node, source)).collect(),
        ..ClassFacts::default()
    };
    // A method's decorators come before it in the body, not inside it.
    let mut pending: Vec<String> = Vec::new();
    for member in node.child_by_field_name("body").map(named).unwrap_or_default() {
        if member.kind() == "decorator" {
            pending.push(decorator_name(member, source));
            continue;
        }
        if member.kind() == "method_definition" {
            let method = name(member, source);
            let private = method.starts_with('#') || children(member).iter().any(|child| child.kind() == "accessibility_modifier" && text(*child, source) != "public");
            facts.methods.push(FunctionFacts {
                name: method,
                line: line(member),
                lines: span(member),
                complexity: complexity(member, source),
                exported: !private,
                decorators: pending.drain(..).chain(decorators(member, source)).filter(|name| !name.is_empty()).collect(),
            });
        }
        pending.clear();
    }
    facts
}

/// Every name a declaration introduces, types and plain values included, with its line.
fn declared_names(node: Node, source: &str) -> Vec<(String, usize)> {
    if VARIABLES.contains(&node.kind()) {
        return named(node).into_iter().filter(|child| child.kind() == "variable_declarator").map(|child| (name(child, source), line(child))).collect();
    }
    if node.kind() == "ambient_declaration" {
        return named(node).into_iter().flat_map(|child| declared_names(child, source)).collect();
    }
    node.child_by_field_name("name").map(|found| (text(found, source).to_string(), line(node))).into_iter().collect()
}

fn function(name: String, at: Node, counted: Node, exported: bool, source: &str) -> FunctionFacts {
    FunctionFacts { name, line: line(at), lines: span(at), complexity: complexity(counted, source), exported, decorators: Vec::new() }
}

fn declare(node: Node, exported: bool, outer: Vec<String>, source: &str, facts: &mut FileFacts) {
    if DECLARED_FUNCTIONS.contains(&node.kind()) {
        facts.functions.push(function(name(node, source), node, node, exported, source));
    } else if DECLARED_CLASSES.contains(&node.kind()) {
        facts.classes.push(class_facts(node, exported, outer, source));
    } else if VARIABLES.contains(&node.kind()) {
        // `const Page = () => ...` is a function, and so is `export const Route = create({ component: () => ... })`:
        // counting any value holding a function keeps its branches in the file's complexity.
        for declarator in named(node) {
            let value = if declarator.kind() == "variable_declarator" { declarator.child_by_field_name("value") } else { None };
            if let Some(value) = value.filter(|value| walk(*value).iter().any(|inner| FUNCTIONS.contains(&inner.kind()))) {
                facts.functions.push(function(name(declarator, source), declarator, value, exported, source));
            }
        }
    }
}

pub fn analyze(path: &str, source: &str) -> FileFacts {
    let mut facts = FileFacts::new(path, "typescript");
    facts.lines = text_lines(source).len();
    let language = if path.ends_with(".tsx") { tree_sitter_typescript::LANGUAGE_TSX } else { tree_sitter_typescript::LANGUAGE_TYPESCRIPT };
    let Some(tree) = parse(&language.into(), source) else {
        facts.parse_error = Some("it could not be parsed".to_string());
        return facts;
    };
    let root = tree.root_node();
    let everything = walk(root);
    let comments: Vec<Node> = everything.iter().copied().filter(|node| node.kind() == "comment").collect();
    facts.sloc = sloc(source, &comments);
    if root.has_error() {
        // Tree-sitter recovers around the error, so what follows is still mostly right.
        facts.parse_error = Some("syntax error in this file; its results may be incomplete".to_string());
    }

    let mut late_exports: HashSet<String> = HashSet::new();
    for statement in named(root) {
        match statement.kind() {
            "import_statement" => {
                if let Some(from) = statement.child_by_field_name("source") {
                    facts.imports.push(ImportFacts {
                        module: string_value(from, source),
                        names: imported_names(statement, source),
                        line: line(statement),
                        type_only: is_type_only(statement),
                        deferred: false,
                    });
                }
            }
            "export_statement" => {
                if let Some(from) = statement.child_by_field_name("source") {
                    let specifier = string_value(from, source);
                    facts.imports.push(ImportFacts { module: specifier.clone(), names: Vec::new(), line: line(statement), type_only: is_type_only(statement), deferred: false });
                    record_reexports(statement, &specifier, source, &mut facts);
                    continue;
                }
                if has_child(statement, "default") {
                    facts.exports.entry("default".to_string()).or_insert(line(statement));
                }
                let value = statement.child_by_field_name("value");
                if let Some(declaration) = statement.child_by_field_name("declaration") {
                    for (declared, at) in declared_names(declaration, source) {
                        facts.exports.entry(declared).or_insert(at);
                    }
                    declare(declaration, true, decorators(statement, source), source, &mut facts);
                } else if let Some(value) = value.filter(|value| value.kind() == "identifier") {
                    late_exports.insert(text(value, source).to_string());
                } else if let Some(value) = value.filter(|value| FUNCTIONS.contains(&value.kind())) {
                    facts.functions.push(function("default".to_string(), value, value, true, source));
                } else if let Some(value) = value.filter(|value| value.kind() == "class") {
                    facts.classes.push(class_facts(value, true, decorators(statement, source), source));
                } else {
                    for (exposed, original) in exposed_names(statement, source) {
                        facts.exports.entry(exposed).or_insert(line(statement));
                        late_exports.insert(original);
                    }
                }
            }
            _ => declare(statement, false, Vec::new(), source, &mut facts),
        }
    }

    for function in &mut facts.functions {
        function.exported |= late_exports.contains(&function.name);
    }
    for class in &mut facts.classes {
        class.exported |= late_exports.contains(&class.name);
    }

    for node in &everything {
        if node.kind() == "call_expression" && node.child_by_field_name("function").is_some_and(|function| function.kind() == "import") {
            let literal = node.child_by_field_name("arguments").map(named).unwrap_or_default().into_iter().find(|argument| argument.kind() == "string");
            if let Some(literal) = literal {
                facts.imports.push(ImportFacts { module: string_value(literal, source), names: Vec::new(), line: line(*node), type_only: false, deferred: true });
            }
        }
    }
    if source.contains(EXCEPTION_MARK) {
        facts.exceptions = exceptions_in(comments_of(source, &comments));
    }
    facts
}

static CSS_COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)/\*.*?\*/").expect("a fixed pattern"));
static CSS_IMPORT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"@import\s+(?:url\(\s*)?["']?([^"')\s;]+)"#).expect("a fixed pattern"));
static CSS_COMPOSES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"composes\s*:[^;}]*?\bfrom\s+["']([^"']+)["']"#).expect("a fixed pattern"));

fn newlines(text: &str) -> usize {
    text.matches('\n').count()
}

pub fn analyze_css(path: &str, source: &str) -> FileFacts {
    // Blank comments out but keep their newlines, so that line numbers stay right.
    let code = CSS_COMMENT.replace_all(source, |found: &regex::Captures| "\n".repeat(newlines(&found[0])));
    let mut facts = FileFacts::new(path, "css");
    facts.lines = text_lines(source).len();
    facts.sloc = text_lines(&code).iter().filter(|line| !line.trim().is_empty()).count();
    for pattern in [&*CSS_IMPORT, &*CSS_COMPOSES] {
        for found in pattern.captures_iter(&code) {
            let start = found.get(0).map_or(0, |whole| whole.start());
            facts.imports.push(ImportFacts { module: found[1].to_string(), names: Vec::new(), line: newlines(&code[..start]) + 1, type_only: false, deferred: false });
        }
    }
    if source.contains(EXCEPTION_MARK) {
        let comments = CSS_COMMENT
            .find_iter(source)
            .map(|found| {
                let line_start = source[..found.start()].rfind('\n').map_or(0, |at| at + 1);
                let inside = &found.as_str()[2..found.as_str().len() - 2];
                (newlines(&source[..found.start()]) + 1, newlines(&source[..found.end()]) + 1, inside.to_string(), !source[line_start..found.start()].trim().is_empty())
            })
            .collect();
        facts.exceptions = exceptions_in(comments);
    }
    facts
}

// Import resolution

const EXTENSIONS: [&str; 5] = [".ts", ".tsx", ".mts", ".cts", ".d.ts"];
static NOT_A_PACKAGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\.|/|#|[a-z]+://|//|data:)").expect("a fixed pattern"));

fn js_to_ts(suffix: &str) -> &'static [&'static str] {
    match suffix {
        ".js" => &[".ts", ".tsx"],
        ".jsx" => &[".tsx"],
        ".mjs" => &[".mts"],
        ".cjs" => &[".cts"],
        _ => &[],
    }
}

/// A posix path with its empty and `.` parts dropped, as a path type would hold it.
fn tidy(path: &str) -> String {
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty() && *part != ".").collect();
    match (path.starts_with('/'), parts.is_empty()) {
        (true, _) => format!("/{}", parts.join("/")),
        (false, true) => ".".to_string(),
        (false, false) => parts.join("/"),
    }
}

fn join(base: &str, other: &str) -> String {
    if other.starts_with('/') { tidy(other) } else { tidy(&format!("{base}/{other}")) }
}

fn parent(path: &str) -> String {
    match tidy(path).rsplit_once('/') {
        Some(("", _)) => "/".to_string(),
        Some((parent, _)) => parent.to_string(),
        None => ".".to_string(),
    }
}

/// Collapses `..` segments. None if the path climbs out of the scanned root.
fn normalize(path: &str) -> Option<String> {
    let tidied = tidy(path);
    let mut parts: Vec<&str> = Vec::new();
    for part in tidied.split('/') {
        if part == ".." {
            parts.pop()?;
        } else if part != "." {
            parts.push(part);
        }
    }
    Some(parts.join("/"))
}

/// The extension of a path's last part, as `.ts` is of `a.d.ts`, or nothing.
fn suffix(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    match name.rfind('.') {
        Some(at) if at > 0 && at + 1 < name.len() => &name[at..],
        _ => "",
    }
}

/// tsconfig allows comments and trailing commas. String literals are matched first so they survive.
fn parse_jsonc(text: &str) -> Option<Value> {
    static TOKEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?s)"(?:\\.|[^"\\])*"|//[^\n]*|/\*.*?\*/"#).expect("a fixed pattern"));
    static TRAILING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r",(\s*[}\]])").expect("a fixed pattern"));
    let stripped = TOKEN.replace_all(text, |found: &regex::Captures| if found[0].starts_with('"') { found[0].to_string() } else { String::new() });
    serde_json::from_str(&TRAILING.replace_all(&stripped, "$1")).ok()
}

/// A path with its `.` and `..` parts worked out, without asking the disk.
fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

#[derive(Default)]
struct Options {
    base_url: Option<String>,
    paths: Option<Value>,
    declared_in: Option<PathBuf>,
}

/// compilerOptions from a tsconfig, following `extends` to local files.
fn read_tsconfig(path: &Path, seen: &mut HashSet<PathBuf>) -> Options {
    let mut options = Options::default();
    if seen.contains(path) || !path.is_file() {
        return options;
    }
    seen.insert(path.to_path_buf());
    let Some(config) = std::fs::read(path).ok().and_then(|data| parse_jsonc(String::from_utf8_lossy(&data).trim_start_matches('\u{feff}'))) else { return options };
    let folder = path.parent().unwrap_or(Path::new(""));
    let extends: Vec<&str> = match config.get("extends") {
        Some(Value::String(one)) => vec![one.as_str()],
        Some(Value::Array(several)) => several.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    for base in extends.into_iter().filter(|base| base.starts_with('.')) {
        let mut base_path = folder.join(base);
        if base_path.extension().is_none() {
            base_path.set_extension("json");
        }
        let inherited = read_tsconfig(&base_path, seen);
        options.base_url = inherited.base_url.or(options.base_url);
        options.paths = inherited.paths.or(options.paths);
        options.declared_in = inherited.declared_in.or(options.declared_in);
    }
    // paths and baseUrl resolve against the file that declares them, wherever it's extended from.
    let own = config.get("compilerOptions");
    if let Some(base_url) = own.and_then(|own| own.get("baseUrl")) {
        options.base_url = Some(base_url.as_str().unwrap_or(".").to_string());
        options.declared_in = Some(folder.to_path_buf());
    }
    if let Some(paths) = own.and_then(|own| own.get("paths")) {
        options.paths = Some(paths.clone());
        options.declared_in = Some(folder.to_path_buf());
    }
    options
}

struct Alias {
    /// The directory the alias applies under.
    directory: String,
    prefix: String,
    wildcard: bool,
    targets: Vec<String>,
}

/// Resolves import specifiers to files inside the scanned codebase.
pub struct Resolver<'a> {
    known: HashSet<String>,
    facts: &'a IndexMap<String, FileFacts>,
    /// Folders whose barrels aren't looked through.
    entries: Vec<String>,
    aliases: Vec<Alias>,
    base_urls: Vec<(String, String)>,
}

impl<'a> Resolver<'a> {
    pub fn new(paths: &[String], root: Option<&Path>, facts: &'a IndexMap<String, FileFacts>, entries: &[String]) -> Resolver<'a> {
        let mut resolver = Resolver {
            known: paths.iter().cloned().collect(),
            facts,
            entries: entries.iter().map(|folder| format!("{folder}/")).collect(),
            aliases: Vec::new(),
            base_urls: Vec::new(),
        };
        if let Some(root) = root {
            resolver.load_tsconfigs(root, paths);
        }
        resolver
    }

    fn load_tsconfigs(&mut self, root: &Path, paths: &[String]) {
        let root = lexical(&std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf()));
        let mut directories: BTreeSet<String> = BTreeSet::new();
        for path in paths.iter().filter(|path| [".ts", ".tsx", ".mts", ".cts"].iter().any(|ext| path.ends_with(ext))) {
            // A tsconfig can sit above all the sources, as in frontend/tsconfig.json over frontend/src.
            let mut directory = parent(path);
            while directories.insert(directory.clone()) && directory != "." {
                directory = parent(&directory);
            }
        }
        for directory in directories {
            let mut configs: Vec<PathBuf> = std::fs::read_dir(root.join(&directory))
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| path.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.starts_with("tsconfig") && name.ends_with(".json")))
                .collect();
            configs.sort();
            for config in configs {
                let options = read_tsconfig(&config, &mut HashSet::new());
                let Some(declared) = options.declared_in else { continue };
                let base = lexical(&declared.join(options.base_url.as_deref().unwrap_or(".")));
                let Ok(relative) = base.strip_prefix(&root) else { continue };
                let base_rel = tidy(&relative.to_string_lossy().replace('\\', "/"));
                if options.base_url.is_some() {
                    self.base_urls.push((directory.clone(), base_rel.clone()));
                }
                for (alias, targets) in options.paths.as_ref().and_then(Value::as_object).into_iter().flatten() {
                    let wildcard = alias.ends_with("/*") || alias == "*";
                    let prefix = if wildcard { &alias[..alias.len() - 1] } else { alias.as_str() };
                    let targets = targets
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .map(|target| {
                            let joined = join(&base_rel, target.strip_prefix("./").unwrap_or(target));
                            joined.strip_suffix('*').unwrap_or(&joined).to_string()
                        })
                        .collect();
                    self.aliases.push(Alias { directory: directory.clone(), prefix: prefix.to_string(), wildcard, targets });
                }
            }
        }
        self.aliases.sort_by(|a, b| b.prefix.len().cmp(&a.prefix.len()));
    }

    fn candidates(&self, base: &str) -> Vec<String> {
        let base = tidy(base);
        let mut candidates = vec![base.clone()];
        let extension = suffix(&base);
        for ts in js_to_ts(extension) {
            candidates.push(format!("{}{ts}", &base[..base.len() - extension.len()]));
        }
        candidates.extend(EXTENSIONS.iter().map(|ext| format!("{base}{ext}")));
        candidates.extend(EXTENSIONS.iter().map(|ext| format!("{base}/index{ext}")));
        candidates
    }

    fn first_known(&self, base: &str) -> Option<String> {
        let normalized = normalize(base).filter(|normalized| !normalized.is_empty())?;
        self.candidates(&normalized).into_iter().find(|candidate| self.known.contains(candidate))
    }

    fn applies(directory: &str, importer: &str) -> bool {
        directory == "." || importer.starts_with(&format!("{directory}/"))
    }

    /// Where an alias sends this specifier, or None when no alias claims it.
    fn alias_targets(&self, importer: &str, specifier: &str) -> Option<Vec<String>> {
        for alias in self.aliases.iter().filter(|alias| Self::applies(&alias.directory, importer)) {
            if alias.wildcard && specifier.starts_with(&alias.prefix) {
                return Some(alias.targets.iter().map(|target| format!("{target}{}", &specifier[alias.prefix.len()..])).collect());
            }
            if !alias.wildcard && specifier == alias.prefix {
                return Some(alias.targets.clone());
            }
        }
        None
    }

    /// Files this import reaches. A named import reaches the file declaring that name, not the barrel it came through, unless that barrel is an entry.
    pub fn resolve(&self, importer: &str, import: &ImportFacts) -> Vec<String> {
        let targets = self.resolve_specifier(importer, &import.module);
        if targets.is_empty() || import.names.is_empty() {
            return targets;
        }
        let mut found: Vec<String> = Vec::new();
        for taken in &import.names {
            let target = self.find_declaration(&targets[0], taken, &mut HashSet::new()).unwrap_or_else(|| targets[0].clone());
            if !found.contains(&target) {
                found.push(target);
            }
        }
        found
    }

    /// Follows `name` through re-exports to the file declaring it. None if this file doesn't expose it.
    fn find_declaration(&self, file: &str, taken: &str, seen: &mut HashSet<(String, String)>) -> Option<String> {
        if !seen.insert((file.to_string(), taken.to_string())) {
            return None; // barrels re-exporting each other
        }
        let Some(facts) = self.facts.get(file) else { return Some(file.to_string()) };
        if taken == "*" || facts.exports.contains_key(taken) || self.entries.iter().any(|entry| file.starts_with(entry)) {
            return Some(file.to_string());
        }
        if let Some((_, original, specifier)) = facts.reexports.iter().find(|(exposed, _, _)| exposed == taken) {
            return match self.resolve_specifier(file, specifier).first() {
                Some(target) => self.find_declaration(target, original, seen).or_else(|| Some(target.clone())),
                None => Some(file.to_string()),
            };
        }
        if taken != "default" {
            // `export *` never passes a default along
            for (_, _, specifier) in facts.reexports.iter().filter(|(exposed, _, _)| exposed == "*") {
                let found = self.resolve_specifier(file, specifier).first().and_then(|target| self.find_declaration(target, taken, seen));
                if found.is_some() {
                    return found;
                }
            }
        }
        None
    }

    fn resolve_specifier(&self, importer: &str, module: &str) -> Vec<String> {
        let specifier = module.split('?').next().unwrap_or(module); // vite's ./x.css?inline
        let beside = || self.first_known(&format!("{}/{specifier}", parent(importer)));
        if specifier.starts_with('.') {
            return beside().into_iter().collect();
        }
        // CSS says `@import "x.css"` for a sibling: it has no bare package syntax of its own.
        if importer.ends_with(".css") && !NOT_A_PACKAGE.is_match(specifier) {
            if let Some(target) = beside() {
                return vec![target];
            }
        }
        for base in self.alias_targets(importer, specifier).unwrap_or_default() {
            if let Some(target) = self.first_known(&base) {
                return vec![target];
            }
        }
        for (directory, base_url) in &self.base_urls {
            if Self::applies(directory, importer) {
                if let Some(target) = self.first_known(&join(base_url, specifier)) {
                    return vec![target];
                }
            }
        }
        Vec::new()
    }

    /// The npm package an unresolved import names. None for a local path that isn't scanned, like an image.
    pub fn external_package(&self, importer: &str, import: &ImportFacts) -> Option<String> {
        let specifier = import.module.split('?').next().unwrap_or(&import.module);
        if NOT_A_PACKAGE.is_match(specifier) || self.alias_targets(importer, specifier).is_some() {
            return None;
        }
        let parts: Vec<&str> = specifier.split('/').collect();
        if specifier.starts_with('@') {
            return Some(parts.iter().take(2).copied().collect::<Vec<_>>().join("/"));
        }
        Some(if parts[0].starts_with("node:") { "node".to_string() } else { parts[0].to_string() })
    }
}
