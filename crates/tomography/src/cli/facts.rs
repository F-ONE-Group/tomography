//! `facts`: what the analyzers found in each file, with every import followed, as the document `--facts` reads.

use tomography::facts_document::write;
use tomography::project::Project;

use super::scan_project;

pub fn run(project: &Project) -> i32 {
    let (arch, facts) = match scan_project(project) {
        Ok(scanned) => scanned,
        Err(code) => return code,
    };
    println!("{}", serde_json::to_string_pretty(&write(&arch, &facts, Some(&project.root))).unwrap_or_default());
    0
}
