//! The patterns a map is written in: path globs, name patterns and the keys a link matches by.

use std::sync::LazyLock;

use regex::Regex;

/// What `{Pascal}` and its like stand for in a pattern.
pub const NAME_SHAPES: [(&str, &str); 3] = [
    ("{Pascal}", "[A-Z][A-Za-z0-9]*"),
    ("{camel}", "[a-z][A-Za-z0-9]*"),
    ("{kebab}", "[a-z][a-z0-9-]*"),
];
/// The part of a name that both sides of a link share.
pub const KEY_SHAPE: &str = "{key}";

pub fn shape_names() -> String {
    NAME_SHAPES.iter().map(|(name, _)| *name).collect::<Vec<_>>().join(", ")
}

fn shape_at(pattern: &str) -> Option<(&'static str, &'static str)> {
    NAME_SHAPES.iter().copied().find(|(name, _)| pattern.starts_with(name))
}

/// A path as a map writes it: forward slashes, and none at either end.
pub fn clean_path(path: &str) -> String {
    path.replace('\\', "/").trim_matches('/').to_string()
}

/// The regex source a path glob stands for. `**` spans directories, `*` and `?` do not, and `{Pascal}` is a name shape.
fn glob_source(pattern: &str) -> String {
    let pattern = clean_path(pattern);
    let mut out = String::new();
    let mut rest = pattern.as_str();
    while let Some(ch) = rest.chars().next() {
        if let Some((name, shape)) = shape_at(rest) {
            out += shape;
            rest = &rest[name.len()..];
        } else if let Some(after) = rest.strip_prefix("**/") {
            out += "(?:.*/)?";
            rest = after;
        } else if let Some(after) = rest.strip_prefix("**") {
            out += ".*";
            rest = after;
        } else {
            match ch {
                '*' => out += "[^/]*",
                '?' => out += "[^/]",
                _ => out += &regex::escape(ch.encode_utf8(&mut [0; 4])),
            }
            rest = &rest[ch.len_utf8()..];
        }
    }
    out
}

fn whole(source: &str) -> Regex {
    // Every source here is built from escaped text and fixed pieces, so it compiles.
    Regex::new(&format!(r"\A(?:{source})\z")).unwrap_or_else(|_| Regex::new(r"\A\z").expect("a fixed pattern"))
}

/// A path glob, which may leave out the paths another glob matches.
#[derive(Debug, Clone)]
pub struct Glob {
    pattern: Regex,
    except: Option<Regex>,
}

impl Glob {
    pub fn new(pattern: &str) -> Glob {
        Glob { pattern: whole(&glob_source(pattern)), except: None }
    }

    pub fn except(pattern: &str, except: &str) -> Glob {
        Glob { pattern: whole(&glob_source(pattern)), except: Some(whole(&glob_source(except))) }
    }

    pub fn matches(&self, path: &str) -> bool {
        self.pattern.is_match(path) && !self.except.as_ref().is_some_and(|except| except.is_match(path))
    }
}

/// The parts of a pattern, with each `{shape}` a part of its own.
fn split_shapes(pattern: &str) -> Vec<&str> {
    static SHAPE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{\w+\}").expect("a fixed pattern"));
    let mut parts = Vec::new();
    let mut last = 0;
    for found in SHAPE.find_iter(pattern) {
        parts.push(&pattern[last..found.start()]);
        parts.push(found.as_str());
        last = found.end();
    }
    parts.push(&pattern[last..]);
    parts
}

fn part_source(part: &str) -> String {
    match NAME_SHAPES.iter().find(|(name, _)| *name == part) {
        Some((_, shape)) => shape.to_string(),
        None => regex::escape(part).replace(r"\*", ".*"),
    }
}

/// A name pattern holding a `{shape}`: the shapes stand for themselves and `*` is anything.
fn shaped_source(pattern: &str) -> String {
    split_shapes(pattern).into_iter().map(part_source).collect()
}

/// A name pattern with no shape in it, as a shell would read it: `*`, `?` and `[abc]`.
fn wildcard_source(pattern: &str) -> String {
    let chars: Vec<char> = pattern.chars().collect();
    let mut out = String::from("(?s:");
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        i += 1;
        match ch {
            '*' => {
                while i < chars.len() && chars[i] == '*' {
                    i += 1;
                }
                out += ".*";
            }
            '?' => out.push('.'),
            '[' => {
                let mut j = i;
                if j < chars.len() && chars[j] == '!' {
                    j += 1;
                }
                if j < chars.len() && chars[j] == ']' {
                    j += 1;
                }
                while j < chars.len() && chars[j] != ']' {
                    j += 1;
                }
                if j >= chars.len() {
                    out += r"\[";
                } else {
                    let mut inside: String = chars[i..j].iter().collect::<String>().replace('\\', r"\\");
                    if let Some(rest) = inside.strip_prefix('!') {
                        inside = format!("^{rest}");
                    } else if inside.starts_with('^') {
                        inside = format!(r"\{inside}");
                    }
                    out += &format!("[{}]", inside.replace('[', r"\["));
                    i = j + 1;
                }
            }
            _ => out += &regex::escape(ch.encode_utf8(&mut [0; 4])),
        }
    }
    out + ")"
}

/// The patterns a name may match, any one of them.
#[derive(Debug, Clone, Default)]
pub struct Names {
    pub patterns: Vec<String>,
    compiled: Vec<Option<Regex>>,
}

impl Names {
    pub fn new(patterns: Vec<String>) -> Names {
        let compiled = patterns
            .iter()
            .map(|p| {
                let source = if p.contains('{') { shaped_source(p) } else { wildcard_source(p) };
                Regex::new(&format!(r"\A(?:{source})\z")).ok()
            })
            .collect();
        Names { patterns, compiled }
    }

    pub fn is_empty(&self) -> bool {
        self.patterns.is_empty()
    }

    pub fn matches(&self, name: &str) -> bool {
        self.compiled.iter().zip(&self.patterns).any(|(regex, pattern)| match regex {
            Some(regex) => regex.is_match(name),
            None => pattern == name,
        })
    }

    /// The patterns as a message names them.
    pub fn either(&self) -> String {
        self.patterns.join(" or ")
    }
}

pub fn name_matches(name: &str, patterns: &[String]) -> bool {
    Names::new(patterns.to_vec()).matches(name)
}

/// `list_orders`, `listOrders` and `list-orders` are the same key.
pub fn link_key(name: &str) -> String {
    name.replace(['_', '-'], "").to_lowercase()
}

/// A name pattern whose `key` group is what `{key}` stands for, or the whole name where the pattern has none.
pub fn key_regex(pattern: &str) -> Regex {
    let parts = split_shapes(pattern);
    let source = if parts.contains(&KEY_SHAPE) {
        parts.into_iter().map(|part| if part == KEY_SHAPE { "(?P<key>.+)".to_string() } else { part_source(part) }).collect()
    } else {
        format!("(?P<key>{})", shaped_source(pattern))
    };
    whole(&source)
}

/// The key a name stands for under a pattern, if the pattern takes the name at all.
pub fn key_of(pattern: &Regex, name: &str) -> Option<String> {
    pattern.captures(name).and_then(|found| found.name("key")).map(|key| key.as_str().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globs_span_folders_only_with_two_stars() {
        for (pattern, path, expected) in [
            ("app/**", "app/x.py", true),
            ("app/**", "app/deep/x.py", true),
            ("app/*.py", "app/deep/x.py", false),
            ("**/tests/**", "tests/x.py", true),
            ("**/tests/**", "app/tests/x.py", true),
            ("**/tests/**", "app/mytests/x.py", false),
            ("app/?.py", "app/x.py", true),
        ] {
            assert_eq!(Glob::new(pattern).matches(path), expected, "{pattern} on {path}");
        }
    }

    #[test]
    fn a_glob_can_leave_out_what_another_matches() {
        let glob = Glob::except("web/**/-*/**", "web/**/-components/{Pascal}.tsx");
        assert!(glob.matches("web/routes/-parts/Card.tsx"));
        assert!(!glob.matches("web/routes/-components/Card.tsx"));
        assert!(glob.matches("web/routes/-components/card.tsx"));
    }

    #[test]
    fn name_shapes_match_a_whole_word() {
        let names = |patterns: &[&str]| Names::new(patterns.iter().map(|p| p.to_string()).collect());
        assert!(names(&["{Pascal}.tsx"]).matches("StopCard.tsx"));
        assert!(!names(&["{Pascal}.tsx"]).matches("stopCard.tsx"));
        assert!(names(&["{camel}.ts"]).matches("useThing.ts"));
        assert!(names(&["{kebab}.css"]).matches("stop-card.css"));
        assert!(names(&["*_repo.py"]).matches("user_repo.py"));
        assert!(names(&["*Repo", "*Error"]).matches("NotFoundError"));
        assert!(!names(&["*Repo"]).matches("RepoHelper"));
        assert!(names(&["[a-c]?.py"]).matches("b1.py"));
    }

    #[test]
    fn keys_are_compared_whatever_their_case_and_separators() {
        assert_eq!(link_key("list_orders"), link_key("listOrders"));
        assert_eq!(link_key("ListOrders"), link_key("list-orders"));
    }

    #[test]
    fn a_pattern_gives_the_key_a_name_stands_for() {
        for (pattern, name, key) in [
            ("get{key}Url", "getListOrdersUrl", Some("ListOrders")),
            ("{key}", "list_orders", Some("list_orders")),
            ("*", "list_orders", Some("list_orders")),
            ("{Pascal}Handler", "OrdersHandler", Some("OrdersHandler")),
            ("use{key}*", "useOrdersQuery", Some("OrdersQuery")),
            ("get{key}Url", "listOrders", None),
        ] {
            assert_eq!(key_of(&key_regex(pattern), name).as_deref(), key, "{pattern} on {name}");
        }
    }
}
