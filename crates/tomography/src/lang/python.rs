//! Static analysis of Python. Parses source text; never executes target code.

use std::collections::{HashMap, HashSet};

use indexmap::IndexMap;
use tree_sitter::Node;

use super::tree::{children, fielded, follows_code, line, named, parse, text, walk};
use crate::facts::{exceptions_in, text_lines, ClassFacts, Comment, FileFacts, FunctionFacts, ImportFacts, EXCEPTION_MARK};

/// Each of these adds a decision path, on top of the 1 every function starts with.
const BRANCHES: [&str; 11] = [
    "if_statement", "elif_clause", "for_statement", "while_statement", "except_clause", "except_group_clause", "conditional_expression",
    "assert_statement", "for_in_clause", "case_clause", "boolean_operator",
];

fn complexity(nodes: &[Node]) -> usize {
    1 + nodes.iter().flat_map(|node| walk(*node)).filter(|node| BRANCHES.contains(&node.kind())).count()
}

/// The row of the last token of a statement that isn't a comment, which is where its code ends.
fn last_code_row(node: Node) -> usize {
    let mut current = node;
    loop {
        let last = children(current).into_iter().rev().find(|child| child.kind() != "comment" && child.end_byte() > child.start_byte());
        match last {
            Some(child) => current = child,
            None => return current.end_position().row,
        }
    }
}

fn span(node: Node) -> usize {
    last_code_row(node) - node.start_position().row + 1
}

/// The last name of an expression: `a.b.c` is c, and anything that isn't a name is nothing.
fn name_of(node: Node, source: &str) -> String {
    match node.kind() {
        "identifier" => text(node, source).to_string(),
        "attribute" => node.child_by_field_name("attribute").map(|name| text(name, source).to_string()).unwrap_or_default(),
        _ => String::new(),
    }
}

/// Each decorator by its last name, called or not: `@get("/x")`, `@app.get("/x")` and `@get` are all get.
fn decorators(decorated: Option<Node>, source: &str) -> Vec<String> {
    let mut names = Vec::new();
    for decorator in decorated.map(children).unwrap_or_default().into_iter().filter(|child| child.kind() == "decorator") {
        let Some(mut target) = named(decorator).into_iter().find(|child| child.kind() != "comment") else { continue };
        if target.kind() == "call" {
            match target.child_by_field_name("function") {
                Some(function) => target = function,
                None => continue,
            }
        }
        let name = name_of(target, source);
        if !name.is_empty() {
            names.push(name);
        }
    }
    names
}

/// A definition with the `decorated_definition` around it, if it has one.
fn definition(statement: Node) -> (Node, Option<Node>) {
    match statement.kind() {
        "decorated_definition" => (statement.child_by_field_name("definition").unwrap_or(statement), Some(statement)),
        _ => (statement, None),
    }
}

fn function_facts(node: Node, decorated: Option<Node>, exported: bool, source: &str) -> FunctionFacts {
    let mut counted = vec![node];
    counted.extend(decorated.map(children).unwrap_or_default().into_iter().filter(|child| child.kind() == "decorator"));
    FunctionFacts {
        name: node.child_by_field_name("name").map(|name| text(name, source).to_string()).unwrap_or_default(),
        line: line(node),
        lines: span(node),
        complexity: complexity(&counted),
        exported,
        decorators: decorators(decorated, source),
    }
}

/// The text a string literal stands for, or nothing for a bytes or formatted string.
fn string_value(node: Node, source: &str) -> Option<String> {
    match node.kind() {
        "concatenated_string" => named(node).into_iter().map(|part| string_value(part, source)).collect(),
        "string" => {
            let parts = children(node);
            let prefix = parts.first().map(|start| text(*start, source).to_lowercase()).unwrap_or_default();
            if prefix.contains('b') || parts.iter().any(|part| part.kind() == "interpolation") {
                return None;
            }
            Some(parts.iter().filter(|part| part.kind() == "string_content").map(|part| text(*part, source)).collect())
        }
        _ => None,
    }
}

/// The names `__all__` lists, where the module assigns it a literal list at its top level.
fn dunder_all(root: Node, source: &str) -> Option<HashSet<String>> {
    for statement in named(root) {
        if statement.kind() != "expression_statement" {
            continue;
        }
        let Some(assignment) = named(statement).into_iter().find(|child| child.kind() == "assignment") else { continue };
        let (Some(left), Some(right)) = (assignment.child_by_field_name("left"), assignment.child_by_field_name("right")) else { continue };
        if left.kind() == "identifier" && text(left, source) == "__all__" && matches!(right.kind(), "list" | "tuple" | "set" | "expression_list") {
            return Some(named(right).into_iter().filter_map(|item| string_value(item, source)).collect());
        }
    }
    None
}

fn is_type_checking(condition: Option<Node>, source: &str) -> bool {
    condition.is_some_and(|test| matches!(test.kind(), "identifier" | "attribute") && name_of(test, source) == "TYPE_CHECKING")
}

/// The name an import statement takes, whether or not it gives it an alias.
fn imported_name(node: Node, source: &str) -> String {
    let name = if node.kind() == "aliased_import" { node.child_by_field_name("name").unwrap_or(node) } else { node };
    text(name, source).split_whitespace().collect()
}

fn collect_imports(root: Node, path: &str, source: &str) -> Vec<ImportFacts> {
    let folders: Vec<&str> = path.strip_suffix(".py").unwrap_or(path).split('/').collect();
    let package = &folders[..folders.len() - 1];
    let mut found = Vec::new();
    // (node, under `if TYPE_CHECKING:`, inside a function body)
    let mut stack = vec![(root, false, false)];
    while let Some((node, type_only, deferred)) = stack.pop() {
        match node.kind() {
            "import_statement" => {
                for name in fielded(node, "name") {
                    found.push(ImportFacts { module: imported_name(name, source), names: Vec::new(), line: line(node), type_only, deferred });
                }
            }
            "import_from_statement" | "future_import_statement" => {
                let mut names: Vec<String> = fielded(node, "name").into_iter().map(|name| imported_name(name, source)).collect();
                if children(node).iter().any(|child| child.kind() == "wildcard_import") {
                    names.push("*".to_string());
                }
                let module = match node.child_by_field_name("module_name") {
                    None => "__future__".to_string(),
                    Some(module) if module.kind() == "relative_import" => {
                        // `from . import x` is relative to the importing file's package.
                        let level = children(module).iter().filter(|child| child.kind() == "import_prefix").map(|dots| text(*dots, source).matches('.').count()).sum::<usize>();
                        let mut parts: Vec<String> =
                            if level - 1 <= package.len() { package[..package.len() - (level - 1)].iter().map(|part| part.to_string()).collect() } else { Vec::new() };
                        if let Some(name) = named(module).into_iter().find(|child| child.kind() == "dotted_name") {
                            parts.push(imported_name(name, source));
                        }
                        parts.join(".")
                    }
                    Some(module) => imported_name(module, source),
                };
                found.push(ImportFacts { module, names, line: line(node), type_only, deferred });
            }
            "if_statement" | "elif_clause" if is_type_checking(node.child_by_field_name("condition"), source) => {
                let consequence = node.child_by_field_name("consequence");
                let mut next = Vec::new();
                for child in children(node) {
                    if Some(child) == consequence {
                        next.extend(children(child).into_iter().map(|inner| (inner, true, deferred)));
                    } else if Some(child) != node.child_by_field_name("condition") {
                        next.push((child, type_only, deferred));
                    }
                }
                stack.extend(next.into_iter().rev());
            }
            kind => {
                let nested = deferred || matches!(kind, "function_definition" | "lambda");
                stack.extend(children(node).into_iter().rev().map(|child| (child, type_only, nested)));
            }
        }
    }
    found
}

fn class_facts(node: Node, decorated: Option<Node>, exported: bool, source: &str) -> ClassFacts {
    let bases = node
        .child_by_field_name("superclasses")
        .map(named)
        .unwrap_or_default()
        .into_iter()
        .filter(|base| !matches!(base.kind(), "keyword_argument" | "dictionary_splat" | "comment"))
        .map(|base| name_of(base, source))
        .collect();
    let mut methods = Vec::new();
    for member in node.child_by_field_name("body").map(named).unwrap_or_default() {
        let (inner, around) = definition(member);
        if inner.kind() == "function_definition" {
            let name = inner.child_by_field_name("name").map(|name| text(name, source)).unwrap_or("");
            methods.push(function_facts(inner, around, !name.starts_with('_'), source));
        }
    }
    ClassFacts {
        name: node.child_by_field_name("name").map(|name| text(name, source).to_string()).unwrap_or_default(),
        line: line(node),
        lines: span(node),
        exported,
        methods,
        bases,
        decorators: decorators(decorated, source),
    }
}

fn first_error_line(root: Node) -> usize {
    let mut stack = vec![root];
    let mut first = None;
    while let Some(node) = stack.pop() {
        if node.is_error() || node.is_missing() {
            first = Some(first.map_or(line(node), |found: usize| found.min(line(node))));
        } else if node.has_error() {
            stack.extend(children(node));
        }
    }
    first.unwrap_or(1)
}

pub fn analyze(path: &str, source: &str) -> FileFacts {
    let lines = text_lines(source);
    let mut facts = FileFacts::new(path, "python");
    facts.lines = lines.len();
    facts.sloc = lines.iter().filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#')).count();
    let Some(tree) = parse(&tree_sitter_python::LANGUAGE.into(), source) else {
        facts.parse_error = Some("it could not be parsed".to_string());
        return facts;
    };
    let root = tree.root_node();
    if root.has_error() {
        facts.parse_error = Some(format!("invalid syntax on line {}", first_error_line(root)));
        return facts;
    }

    let declared = dunder_all(root, source);
    let is_exported = |name: &str| match &declared {
        Some(declared) => declared.contains(name),
        None => !name.starts_with('_'),
    };
    for statement in named(root) {
        let (node, decorated) = definition(statement);
        let name = node.child_by_field_name("name").map(|name| text(name, source)).unwrap_or("");
        match node.kind() {
            "function_definition" => facts.functions.push(function_facts(node, decorated, is_exported(name), source)),
            "class_definition" => facts.classes.push(class_facts(node, decorated, is_exported(name), source)),
            _ => {}
        }
    }
    for function in facts.functions.iter().filter(|function| function.exported) {
        facts.exports.insert(function.name.clone(), function.line);
    }
    for class in facts.classes.iter().filter(|class| class.exported) {
        facts.exports.insert(class.name.clone(), class.line);
    }
    facts.imports = collect_imports(root, path, source);
    if source.contains(EXCEPTION_MARK) {
        let mut comments: Vec<Comment> = Vec::new();
        // A comment above a decorator is about what's decorated, and violations point at its `def`.
        let mut decorated: HashMap<usize, usize> = HashMap::new();
        for node in walk(root) {
            if node.kind() == "comment" {
                comments.push((line(node), line(node), text(node, source).trim_start_matches('#').to_string(), follows_code(node, source)));
            } else if node.kind() == "decorated_definition" {
                let first = children(node).into_iter().find(|child| child.kind() == "decorator").map(line);
                if let (Some(first), Some(defined)) = (first, node.child_by_field_name("definition").map(line)) {
                    decorated.extend((first..defined).map(|row| (row, defined)));
                }
            }
        }
        facts.exceptions = exceptions_in(comments);
        for exception in &mut facts.exceptions {
            exception.covers = exception.covers.map(|covered| decorated.get(&covered).copied().unwrap_or(covered));
        }
    }
    facts
}

/// The directory above the topmost `__init__.py` chain holding this file.
///
/// Lets `from app.x import y` resolve in backend/app/x.py with no configuration. Loose scripts
/// outside a package get no implied root, so scripts/json.py can't capture `import json`.
/// Namespace packages need `roots` in the map.
fn package_root(path: &str, known: &HashSet<&str>) -> String {
    let parts: Vec<&str> = path.split('/').collect();
    let parts = &parts[..parts.len() - 1];
    let mut depth = parts.len();
    while depth > 0 && known.contains(format!("{}/__init__.py", parts[..depth].join("/")).as_str()) {
        depth -= 1;
    }
    if depth == parts.len() { String::new() } else { parts[..depth].join("/") }
}

/// Resolves dotted import names to files inside the scanned codebase.
pub struct Resolver<'a> {
    facts: &'a IndexMap<String, FileFacts>,
    /// Folders whose packages aren't looked through.
    entries: Vec<String>,
    by_dotted: HashMap<String, String>,
}

impl<'a> Resolver<'a> {
    pub fn new(paths: &[String], roots: &[String], facts: &'a IndexMap<String, FileFacts>, entries: &[String]) -> Resolver<'a> {
        let known: HashSet<&str> = paths.iter().map(String::as_str).collect();
        let declared: HashSet<String> = roots.iter().map(|root| crate::patterns::clean_path(root)).chain([String::new()]).collect();
        let mut by_dotted = HashMap::new();
        for path in paths {
            // Longest first, so a declared root's name wins over the scan-relative one.
            let mut prefixes: Vec<String> = declared.iter().cloned().chain([package_root(path, &known)]).collect::<HashSet<_>>().into_iter().collect();
            prefixes.sort_by(|a, b| b.len().cmp(&a.len()).then(a.cmp(b)));
            for prefix in prefixes {
                if !prefix.is_empty() && !path.starts_with(&format!("{prefix}/")) {
                    continue;
                }
                let relative = if prefix.is_empty() { path.as_str() } else { &path[prefix.len() + 1..] };
                let mut dotted = relative.strip_suffix(".py").unwrap_or(relative).replace('/', ".");
                if let Some(package) = dotted.strip_suffix(".__init__") {
                    dotted = package.to_string();
                } else if dotted == "__init__" {
                    continue;
                }
                by_dotted.entry(dotted).or_insert_with(|| path.clone());
            }
        }
        Resolver { facts, entries: entries.iter().map(|folder| format!("{folder}/")).collect(), by_dotted }
    }

    /// Files this import reaches. Empty means the import is external.
    pub fn resolve(&self, import: &ImportFacts) -> Vec<String> {
        let mut files: Vec<String> = Vec::new();
        let mut unmatched = false;
        for name in &import.names {
            let dotted = if import.module.is_empty() { name.clone() } else { format!("{}.{name}", import.module) };
            match self.by_dotted.get(&dotted).cloned().or_else(|| self.through_package(&import.module, name, &mut HashSet::new())) {
                Some(target) => files.push(target),
                None => unmatched = true,
            }
        }
        // `from m import f` where f is an attribute of m, or a plain `import m`.
        if unmatched || import.names.is_empty() {
            let mut module = import.module.as_str();
            while !module.is_empty() {
                if let Some(target) = self.by_dotted.get(module) {
                    files.push(target.clone());
                    break;
                }
                // `import a.b.c` where only a.b is ours; `from` imports don't fall back
                // because a missing `from a.b import c` target isn't reaching a.
                if !import.names.is_empty() {
                    break;
                }
                module = module.rsplit_once('.').map_or("", |(parent, _)| parent);
            }
        }
        let mut seen = HashSet::new();
        files.retain(|file| seen.insert(file.clone()));
        files
    }

    /// Where a package's `__init__.py` imports `name` from, so `from pkg import X` reaches the file declaring X.
    fn through_package(&self, module: &str, name: &str, seen: &mut HashSet<String>) -> Option<String> {
        let package = self.by_dotted.get(module)?;
        let facts = self.facts.get(package)?;
        if !package.ends_with("__init__.py") || self.entries.iter().any(|entry| package.starts_with(entry)) || !seen.insert(module.to_string()) {
            return None;
        }
        let import = facts.imports.iter().find(|import| import.names.iter().any(|taken| taken == name))?;
        self.by_dotted
            .get(&format!("{}.{name}", import.module))
            .cloned()
            .or_else(|| self.through_package(&import.module, name, seen))
            .or_else(|| self.by_dotted.get(&import.module).cloned())
    }
}
