//! Puts the built board inside the program, so `serve` and `export --html` need nothing beside it.
//!
//! The board is built by `npm run build -w board`. Without it the program still builds, and says
//! so when asked for the board.

use std::fmt::Write;
use std::path::{Path, PathBuf};

fn files_under(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files_under(&path, found);
        } else {
            found.push(path);
        }
    }
}

fn main() {
    let dist = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../board/dist");
    println!("cargo:rerun-if-changed={}", dist.display());
    let app = dist.join("app");
    let mut files = Vec::new();
    files_under(&app, &mut files);
    files.sort();
    let mut source = String::from("/// The board's page, as (path, bytes).\npub static APP: &[(&str, &[u8])] = &[\n");
    for file in &files {
        let name = file.strip_prefix(&app).expect("a file under the app folder").to_string_lossy().replace('\\', "/");
        writeln!(source, "    ({name:?}, include_bytes!({:?})),", file.display().to_string()).expect("writing to a string");
    }
    source += "];\n\n/// The board as one self-contained page, with a place for the data and one for the theme.\n";
    let standalone = dist.join("standalone.html");
    if standalone.is_file() {
        writeln!(source, "pub static STANDALONE: &str = include_str!({:?});", standalone.display().to_string()).expect("writing to a string");
    } else {
        source += "pub static STANDALONE: &str = \"\";\n";
    }
    source += "\n/// The theme file a project starts from: every property with its built-in value, each in a comment.\n";
    let theme = dist.join("theme.css");
    if theme.is_file() {
        writeln!(source, "pub static THEME: &str = include_str!({:?});", theme.display().to_string()).expect("writing to a string");
    } else {
        source += "pub static THEME: &str = \"\";\n";
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("assets.rs");
    std::fs::write(out, source).expect("the assets list can be written");
}
