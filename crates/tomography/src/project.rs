//! Where a project keeps its map, and the files Tomography looks for beside it.

use std::path::{Component, Path, PathBuf};

use crate::map::{parse_map, ArchMap};

/// The map a project keeps at its root.
pub const MAP_NAME: &str = "tomography.yaml";
/// The errors a project has agreed to let pass for now, written by `check --update-baseline`.
pub const BASELINE_NAME: &str = "tomography.baseline.json";
/// The project's own colours and fonts for the board.
pub const THEME_NAME: &str = "tomography.css";

#[derive(Debug, Clone)]
pub struct Project {
    pub map: PathBuf,
    pub root: PathBuf,
    /// Facts documents other tools wrote, for files in languages Tomography doesn't read.
    pub facts: Vec<PathBuf>,
}

/// A path with its `.` and `..` parts worked out, without asking the disk.
pub fn tidy(path: &Path) -> PathBuf {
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

fn absolute(path: &Path) -> PathBuf {
    tidy(&std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()))
}

impl Project {
    /// The project a command is about: the map named, or the nearest `tomography.yaml` at or above the current folder.
    pub fn find(map: Option<&Path>, root: Option<&Path>) -> Result<Project, String> {
        let map = match map {
            Some(map) if map.is_file() => absolute(map),
            Some(map) => return Err(format!("map: can't find {}", map.display())),
            None => {
                let here = absolute(Path::new("."));
                here.ancestors()
                    .map(|folder| folder.join(MAP_NAME))
                    .find(|candidate| candidate.is_file())
                    .ok_or_else(|| format!("map: no {MAP_NAME} here or in any folder above. Name one with --map, or draft one with `tomography init`"))?
            }
        };
        let root = match root {
            Some(root) if root.is_dir() => absolute(root),
            Some(root) => return Err(format!("scan: not a directory: {}", root.display())),
            None => map.parent().map(Path::to_path_buf).unwrap_or_default(),
        };
        Ok(Project { map, root, facts: Vec::new() })
    }

    /// The map, or every problem with it, each as a line to print.
    pub fn load(&self) -> Result<ArchMap, Vec<String>> {
        let text = std::fs::read_to_string(&self.map).map_err(|error| vec![format!("map: can't read {}: {error}", self.map.display())])?;
        parse_map(&text).map_err(|error| error.problems.iter().map(|problem| format!("map: {problem}")).collect())
    }

    fn beside_map(&self, name: &str) -> PathBuf {
        self.map.parent().unwrap_or(Path::new("")).join(name)
    }

    pub fn baseline(&self) -> PathBuf {
        self.beside_map(BASELINE_NAME)
    }

    pub fn theme(&self) -> PathBuf {
        self.beside_map(THEME_NAME)
    }

    /// The map as a finding about no file in particular names it: its path from the root, or its name.
    pub fn map_label(&self) -> String {
        match self.map.strip_prefix(&self.root) {
            Ok(inside) => inside.to_string_lossy().replace('\\', "/"),
            Err(_) => self.map.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(),
        }
    }

    /// A path someone typed, as the result names files: from the root, with forward slashes. None if it is outside the root.
    ///
    /// It is read from the current folder, as a shell would, and failing that from the root, which
    /// is how the report itself writes paths.
    pub fn from_root(&self, typed: &Path) -> Option<String> {
        let here = absolute(typed);
        let inside = match here.strip_prefix(&self.root) {
            Ok(inside) => inside.to_path_buf(),
            Err(_) if typed.is_relative() => {
                // A path that climbs above where it starts can't be one from the root.
                let mut depth = 0i32;
                for part in typed.components() {
                    depth += match part {
                        Component::ParentDir => -1,
                        Component::Normal(_) => 1,
                        _ => 0,
                    };
                    if depth < 0 {
                        return None;
                    }
                }
                tidy(typed)
            }
            Err(_) => return None,
        };
        Some(inside.to_string_lossy().replace('\\', "/").trim_matches('/').to_string())
    }
}
