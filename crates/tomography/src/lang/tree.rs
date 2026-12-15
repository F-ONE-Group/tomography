//! Small helpers over tree-sitter nodes.

use tree_sitter::{Language, Node, Parser, Tree};

pub fn parse(language: &Language, source: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(language).ok()?;
    parser.parse(source, None)
}

pub fn children(node: Node) -> Vec<Node> {
    let mut cursor = node.walk();
    node.children(&mut cursor).collect()
}

pub fn named(node: Node) -> Vec<Node> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}

/// The children a node holds under one field name, in order.
pub fn fielded<'a>(node: Node<'a>, field: &str) -> Vec<Node<'a>> {
    let mut cursor = node.walk();
    node.children_by_field_name(field, &mut cursor).collect()
}

pub fn text<'a>(node: Node, source: &'a str) -> &'a str {
    node.utf8_text(source.as_bytes()).unwrap_or("")
}

pub fn line(node: Node) -> usize {
    node.start_position().row + 1
}

/// Every node under and including one, parents before children, later children before earlier ones.
pub fn walk(node: Node) -> Vec<Node> {
    let mut found = Vec::new();
    let mut stack = vec![node];
    while let Some(current) = stack.pop() {
        found.push(current);
        stack.extend(children(current));
    }
    found
}

/// Whether anything comes before a node on the line it starts on.
pub fn follows_code(node: Node, source: &str) -> bool {
    let start = node.start_byte();
    let line_start = start.saturating_sub(node.start_position().column);
    source.as_bytes()[line_start..start].iter().any(|byte| !byte.is_ascii_whitespace())
}
