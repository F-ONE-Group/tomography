//! `init`: drafts a map from the codebase as it is.
//!
//! The draft says what the code does today: each folder of sources is a module, and every use
//! between two modules is permitted. So the first board shows the structure and no divergences.
//! The map starts to say something once its owner takes out what should not be permitted.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use indexmap::IndexMap;
use tomography::facts::FileFacts;
use tomography::lang::scan;
use tomography::map::parse_map;
use tomography::patterns::Glob;
use tomography::project::MAP_NAME;
use tomography::reflect::reflect;

use super::plural;

/// What a draft leaves off the map: tests and generated code say little about the architecture.
const IGNORED: [&str; 8] = ["**/tests/**", "**/test/**", "**/__tests__/**", "**/*.test.*", "**/*.spec.*", "**/migrations/**", "**/*.config.*", "**/conftest.py"];
/// More districts than this are hard to read on one board, so folders are split less deep.
const MOST_MODULES: usize = 48;
const HEIGHT: i64 = 6;
/// A row and the lane under it, where wires pass.
const ROW_PITCH: i64 = 9;
const GAP: i64 = 3;
const MOST_IN_A_ROW: usize = 5;

#[derive(Default)]
struct Folder {
    /// Files directly in it that a map would have to place.
    files: Vec<String>,
    folders: BTreeMap<String, Folder>,
}

impl Folder {
    fn total(&self) -> usize {
        self.files.len() + self.folders.values().map(Folder::total).sum::<usize>()
    }
}

/// The folders that become modules, and the files left beside them, which no folder of their own holds.
fn districts(folder: &Folder, path: &str, depth: usize, deepest: usize, found: &mut Vec<String>, loose: &mut Vec<String>) {
    let join = |name: &str| if path.is_empty() { name.to_string() } else { format!("{path}/{name}") };
    let container = folder.files.is_empty() && !folder.folders.is_empty();
    // A folder with a few files beside its subfolders is split too, and those files are left for its owner to place.
    let mostly_subfolders = folder.files.len() * 3 <= folder.total() && folder.total() >= 12;
    if path.is_empty() || (depth < deepest && (container || mostly_subfolders)) {
        loose.extend(folder.files.iter().cloned());
        for (name, inner) in &folder.folders {
            districts(inner, &join(name), depth + 1, deepest, found, loose);
        }
    } else {
        found.push(path.to_string());
    }
}

/// A module's id: its folder's own name, with as many of the folders above it as it takes to be the only one.
fn id_of(folder: &str, taken: &BTreeSet<String>) -> String {
    let clean = |text: &str| text.chars().map(|ch| if ch.is_ascii_alphanumeric() { ch.to_ascii_lowercase() } else { '_' }).collect::<String>().trim_matches('_').to_string();
    let parts: Vec<&str> = folder.split('/').collect();
    for take in 1..=parts.len() {
        let id = clean(&parts[parts.len() - take..].join("_"));
        // A name every codebase has says nothing unless there is no more to add.
        let says_little = take < parts.len() && matches!(id.as_str(), "src" | "app" | "lib" | "source");
        if !id.is_empty() && !taken.contains(&id) && !says_little {
            return id;
        }
    }
    format!("module_{}", taken.len() + 1)
}

fn label_of(folder: &str) -> String {
    let name = folder.rsplit('/').next().unwrap_or(folder).replace(['_', '-'], " ");
    let mut letters = name.chars();
    letters.next().map(|first| first.to_uppercase().collect::<String>() + letters.as_str()).unwrap_or_default()
}

struct Draft {
    id: String,
    label: String,
    folder: String,
    lang: &'static str,
    zone: String,
    files: usize,
    at: [i64; 2],
}

/// How far down the board each module sits: what imports is above what it imports.
/// Modules that import each other in a ring share a row.
fn layers(ids: &[String], uses: &BTreeSet<(String, String)>) -> HashMap<String, usize> {
    let mut layer: HashMap<String, usize> = ids.iter().map(|id| (id.clone(), 0)).collect();
    // Longest path by relaxation. A ring would push its members down for ever, so the passes are bounded.
    for _ in 0..ids.len() {
        let mut moved = false;
        for (source, target) in uses {
            if layer[target] < layer[source] + 1 && !reaches(target, source, uses) {
                layer.insert(target.clone(), layer[source] + 1);
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    layer
}

fn reaches(from: &str, to: &str, uses: &BTreeSet<(String, String)>) -> bool {
    let mut seen = BTreeSet::new();
    let mut stack = vec![from];
    while let Some(at) = stack.pop() {
        if at == to {
            return true;
        }
        for (source, target) in uses.iter().filter(|(source, _)| source == at) {
            if seen.insert((source.as_str(), target.as_str())) {
                stack.push(target);
            }
        }
    }
    false
}

/// The folders Python imports start from, where that isn't the root: `backend`, if files under it say `from services import x`
/// and `backend/services` is there. A folder counts once files inside it import two of its children by their bare names.
fn python_roots(facts: &IndexMap<String, FileFacts>, ignored: &[Glob]) -> Vec<String> {
    // Every (folder, name) such that the folder holds a Python package or module of that name.
    let mut children: BTreeSet<(String, String)> = BTreeSet::new();
    for path in facts.keys().filter(|path| path.ends_with(".py")) {
        let parts: Vec<&str> = path.split('/').collect();
        for depth in 0..parts.len() {
            let name = parts[depth].strip_suffix(".py").unwrap_or(parts[depth]);
            children.insert((parts[..depth].join("/"), name.to_string()));
        }
    }
    let mut named: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    for (path, file) in facts.iter().filter(|(path, _)| path.ends_with(".py") && !ignored.iter().any(|glob| glob.matches(path))) {
        for import in &file.imports {
            let top = import.module.split('.').next().unwrap_or("");
            if top.is_empty() || children.contains(&(String::new(), top.to_string())) {
                continue;
            }
            // The innermost folder above the importer that holds what it names is where its imports start.
            let mut folder = path.as_str();
            while let Some((above, _)) = folder.rsplit_once('/') {
                if children.contains(&(above.to_string(), top.to_string())) {
                    named.entry(above.to_string()).or_default().insert(top);
                    break;
                }
                folder = above;
            }
        }
    }
    named.into_iter().filter(|(_, names)| names.len() >= 2).map(|(folder, _)| folder).collect()
}

fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

fn modules_text(drafts: &[Draft], width: i64, zoned: bool) -> String {
    let mut out = String::new();
    for draft in drafts {
        out += &format!("  - id: {}\n    label: {}\n", draft.id, quoted(&draft.label));
        if zoned {
            out += &format!("    zone: {}\n", draft.zone);
        }
        out += &format!("    lang: {}\n    folder: {}\n    at: [{}, {}]\n    size: [{width}, {HEIGHT}]\n", draft.lang, quoted(&draft.folder), draft.at[0], draft.at[1]);
    }
    out
}

/// The map of a codebase as it is, and how many files it leaves beside its modules.
pub fn draft(name: &str, facts: &IndexMap<String, FileFacts>, root: &Path) -> Result<(String, usize), String> {
    let ignored: Vec<Glob> = IGNORED.iter().map(|glob| Glob::new(glob)).collect();
    let mut tree = Folder::default();
    let mut counted: Vec<&String> = Vec::new();
    for (path, file) in facts {
        // An empty __init__.py only says "this is a package", and no map has to place it.
        if ignored.iter().any(|glob| glob.matches(path)) || (file.is_package_marker() && file.imports.is_empty()) {
            continue;
        }
        counted.push(path);
        let mut folder = &mut tree;
        let parts: Vec<&str> = path.split('/').collect();
        for part in &parts[..parts.len() - 1] {
            folder = folder.folders.entry(part.to_string()).or_default();
        }
        folder.files.push(path.clone());
    }
    if counted.is_empty() {
        return Err("init: there is no Python, TypeScript or CSS here to map".to_string());
    }
    let (mut folders, mut loose) = (Vec::new(), Vec::new());
    for deepest in (1..=5).rev() {
        (folders, loose) = (Vec::new(), Vec::new());
        districts(&tree, "", 0, deepest, &mut folders, &mut loose);
        if folders.len() <= MOST_MODULES {
            break;
        }
    }
    if folders.is_empty() {
        return Err("init: every source file is directly in the root, and a module is a folder. Move the sources into folders first".to_string());
    }

    let firsts: BTreeSet<&str> = folders.iter().map(|folder| folder.split('/').next().unwrap_or("")).collect();
    let zoned = firsts.len() >= 2 && firsts.len() <= 6;
    let mut taken = BTreeSet::new();
    let mut drafts: Vec<Draft> = Vec::new();
    for folder in &folders {
        let inside: Vec<&FileFacts> = counted.iter().filter(|path| path.starts_with(&format!("{folder}/"))).map(|path| &facts[*path]).collect();
        let python = inside.iter().filter(|file| file.lang == "python").count();
        let id = id_of(folder, &taken);
        taken.insert(id.clone());
        let zone = folder.split('/').next().unwrap_or("").chars().map(|ch| if ch.is_ascii_alphanumeric() { ch.to_ascii_lowercase() } else { '_' }).collect();
        drafts.push(Draft { id, label: label_of(folder), folder: folder.clone(), lang: if python * 2 >= inside.len() { "python" } else { "typescript" }, zone, files: inside.len(), at: [0, 0] });
    }

    // What uses what today, read off a map that permits nothing.
    let roots = python_roots(facts, &ignored);
    let roots_line = format!("roots: [{}]", roots.iter().map(|root| quoted(root)).collect::<Vec<_>>().join(", "));
    let left_out: Vec<String> = IGNORED.iter().map(|glob| quoted(glob)).chain(loose.iter().map(|path| quoted(path))).collect();
    let bare = format!("name: draft\n{roots_line}\nignore: [{}]\nmodules:\n{}", left_out.join(", "), modules_text(placed_in_a_line(&mut drafts), 6, false));
    let arch = parse_map(&bare).map_err(|error| format!("init: the draft is not a map: {}", error.problems.join("; ")))?;
    let found = reflect(&arch, facts, Some(root));
    let uses: BTreeSet<(String, String)> = found.document["edges"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|edge| edge["state"] == "divergence")
        .filter_map(|edge| Some((edge["source"].as_str()?.to_string(), edge["target"].as_str()?.to_string())))
        .collect();

    // Rows by layer, so that imports run down the board; zones stacked in the order their first row comes.
    let ids: Vec<String> = drafts.iter().map(|draft| draft.id.clone()).collect();
    let layer = layers(&ids, &uses);
    let most = drafts.iter().map(|draft| draft.files).max().unwrap_or(0);
    let width = (12 + 2 * (most as f64).sqrt() as i64).clamp(14, 28);
    let mut zones: Vec<String> = Vec::new();
    let mut by_first_row: Vec<&Draft> = drafts.iter().collect();
    by_first_row.sort_by_key(|draft| (layer[&draft.id], draft.folder.clone()));
    for draft in by_first_row {
        if !zones.contains(&draft.zone) {
            zones.push(draft.zone.clone());
        }
    }
    let mut frames: Vec<(String, [i64; 2], [i64; 2])> = Vec::new();
    let mut top = 0;
    for zone in if zoned { zones.clone() } else { vec![String::new()] } {
        let mut rows: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (i, draft) in drafts.iter().enumerate().filter(|(_, draft)| !zoned || draft.zone == zone) {
            rows.entry(layer[&draft.id]).or_default().push(i);
        }
        let (left, first_row) = if zoned { (2, top + 4) } else { (0, top) };
        let mut row = 0;
        let mut widest = 0;
        for members in rows.values() {
            for line in members.chunks(MOST_IN_A_ROW) {
                for (column, i) in line.iter().enumerate() {
                    drafts[*i].at = [left + column as i64 * (width + GAP), first_row + row * ROW_PITCH];
                }
                widest = widest.max(line.len() as i64);
                row += 1;
            }
        }
        let size = [widest * (width + GAP) - GAP + 2 * left, 4 + row * ROW_PITCH - (ROW_PITCH - HEIGHT) + 2];
        frames.push((zone, [0, top], size));
        top += size[1] + 4;
    }

    let mut out = format!(
        "# The architecture of {name}, drafted by `tomography init` from the code as it is.\n\
         #\n\
         # Every folder of sources is a module, and every use between two modules that exists today is\n\
         # permitted under `rules.imports`. So this map describes the code and forbids nothing yet.\n\
         # To make it say what the architecture should be: take out the uses you don't want, give modules\n\
         # the name patterns their files should have (`components`), and move modules on the board (`at`,\n\
         # `size`) until it reads the way you think about the system. `tomography explain` lists the rules.\n\
         name: {}\n\n\
         # What the map leaves out.\n\
         ignore:\n",
        quoted(name)
    );
    for glob in IGNORED {
        out += &format!("  - {}\n", quoted(glob));
    }
    if !loose.is_empty() {
        out += "  # Files beside the modules, in no folder of their own. A module is a folder, so the map can't place them:\n  # move one into a folder that is a module, then take its line out.\n";
        for path in &loose {
            out += &format!("  - {}\n", quoted(path));
        }
    }
    if !roots.is_empty() {
        out += &format!("\n# The folders Python imports start from: `from x import y` is looked for under each.\n{roots_line}\n");
    }
    if zoned {
        out += "\n# Each zone is a frame on the board around its modules. Zones can't overlap.\nzones:\n";
        for (zone, at, size) in &frames {
            out += &format!("  {zone}: {{at: [{}, {}], size: [{}, {}]}}\n", at[0], at[1], size[0], size[1]);
        }
    }
    out += "\n# A module is one folder, with everything in it. `at` and `size` place it on the board, in grid units.\n\
            # The rows run in the direction imports flow, so a wire going up is worth a look.\nmodules:\n";
    out += &modules_text(&drafts, width, zoned);
    out += "\nrules:\n  # What each module may use. A module may always import itself, and anything not listed is a divergence.\n  imports:\n";
    for draft in &drafts {
        let targets: Vec<&str> = uses.iter().filter(|(source, _)| *source == draft.id).map(|(_, target)| target.as_str()).collect();
        out += &format!("    {}: [{}]\n", draft.id, targets.join(", "));
    }
    out += "\n  # Size and complexity a reviewer may want to look at. `tomography complexity` lists what goes over; nothing fails on it.\n  limits:\n    file_lines: 400\n    function_lines: 60\n    complexity: 15\n";
    Ok((out, loose.len()))
}

/// Places the drafts in one line, far enough apart never to overlap, for the map that only finds out what uses what.
fn placed_in_a_line(drafts: &mut [Draft]) -> &[Draft] {
    for (i, draft) in drafts.iter_mut().enumerate() {
        draft.at = [i as i64 * 8, 0];
    }
    drafts
}

pub fn run(map: Option<&Path>, root: Option<&Path>, force: bool) -> i32 {
    let root = root.map(Path::to_path_buf).unwrap_or_else(|| std::path::PathBuf::from("."));
    let root = std::path::absolute(&root).unwrap_or(root);
    let target = map.map(Path::to_path_buf).unwrap_or_else(|| root.join(MAP_NAME));
    if target.exists() && !force {
        eprintln!("init: {} is there already. Use --force to write over it", target.display());
        return 2;
    }
    let facts = match scan(&root) {
        Ok(facts) => facts,
        Err(error) => {
            eprintln!("scan: {error}");
            return 2;
        }
    };
    let name = root.components().filter_map(|part| part.as_os_str().to_str()).filter(|part| !matches!(*part, "." | "..")).last().unwrap_or("codebase").to_string();
    let (text, loose) = match draft(&name, &facts, &root) {
        Ok(drafted) => drafted,
        Err(problem) => {
            eprintln!("{problem}");
            return 2;
        }
    };
    let arch = match parse_map(&text) {
        Ok(arch) => arch,
        Err(error) => {
            eprintln!("init: the draft is not a valid map, which is a fault in Tomography: {}", error.problems.join("; "));
            return 2;
        }
    };
    if let Err(error) = std::fs::write(&target, &text) {
        eprintln!("init: can't write {}: {error}", target.display());
        return 2;
    }
    let found = reflect(&arch, &facts, Some(&root));
    let count = |key: &str| found.document["summary"][key].as_u64().unwrap_or(0) as usize;
    println!("Wrote {} with {}.", target.display(), plural(arch.modules.len(), "module"));
    println!("It maps {}; {}, {}.", plural(count("files"), "file"), plural(count("errors"), "error"), plural(count("warnings"), "warning"));
    if loose > 0 {
        let files = if loose == 1 { "1 file is".to_string() } else { format!("{loose} files are") };
        println!("{files} beside the modules, in no folder of their own. The map lists them under `ignore`, with a note on how to place them.");
    }
    println!("\nNext:");
    println!("  tomography serve                    look at the board");
    println!("  tomography check                    list what it finds");
    if count("errors") > 0 {
        println!("  tomography check --update-baseline  let today's errors pass, so that only new ones fail");
    }
    println!("Then edit {MAP_NAME} until it says what the architecture should be.");
    0
}
