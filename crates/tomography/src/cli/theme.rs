//! `theme`: writes the theme file a project starts from, beside its map.

use tomography::project::Project;

use super::assets::THEME;

pub fn run(project: &Project, force: bool) -> i32 {
    let target = project.theme();
    if THEME.is_empty() {
        eprintln!("theme: this build has no board in it: build the board, then the program again");
        return 2;
    }
    if target.exists() && !force {
        eprintln!("theme: {} is there already. Use --force to write over it", target.display());
        return 2;
    }
    if let Err(error) = std::fs::write(&target, THEME) {
        eprintln!("theme: can't write {}: {error}", target.display());
        return 2;
    }
    println!("Wrote {}. Take a line out of its comment to change that colour or font.", target.display());
    0
}
