//! `export`: the result of a scan as a document for an app to embed, or as one page that shows the board by itself.

use std::path::Path;

use tomography::project::Project;
use tomography::reflect::reflect;

use super::assets::STANDALONE;
use super::scan_project;

const DATA_PLACE: &str = r#"<script id="tomography-data" type="application/json">null</script>"#;
const THEME_PLACE: &str = r#"<style id="tomography-theme"></style>"#;

/// The page with the data and the theme written into their places.
pub fn page(template: &str, document: &str, theme: &str) -> Option<String> {
    if !template.contains(DATA_PLACE) || !template.contains(THEME_PLACE) {
        return None;
    }
    // Inside a script or style element, only its own closing tag can end it.
    let data = document.replace('<', "\\u003c").replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029");
    let theme = theme.replace("</", "<\\/");
    let with_data = template.replacen(DATA_PLACE, &format!(r#"<script id="tomography-data" type="application/json">{data}</script>"#), 1);
    Some(with_data.replacen(THEME_PLACE, &format!(r#"<style id="tomography-theme">{theme}</style>"#), 1))
}

pub fn run(project: &Project, output: Option<&Path>, html: bool, css: Option<&Path>) -> i32 {
    let (arch, facts) = match scan_project(project) {
        Ok(scanned) => scanned,
        Err(code) => return code,
    };
    let document = reflect(&arch, &facts, Some(&project.root)).document;
    let written = if html {
        let theme_file = css.map(Path::to_path_buf).unwrap_or_else(|| project.theme());
        let theme = match std::fs::read_to_string(&theme_file) {
            Ok(theme) => theme,
            Err(error) if css.is_some() => {
                eprintln!("export: can't read {}: {error}", theme_file.display());
                return 2;
            }
            Err(_) => String::new(),
        };
        match page(STANDALONE, &document.to_string(), &theme) {
            Some(page) => page,
            None => {
                eprintln!("export: this build has no board in it: build the board, then the program again");
                return 2;
            }
        }
    } else {
        serde_json::to_string_pretty(&document).unwrap_or_default() + "\n"
    };
    match output {
        None => print!("{written}"),
        Some(file) => {
            if let Err(error) = std::fs::write(file, written) {
                eprintln!("export: can't write {}: {error}", file.display());
                return 2;
            }
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_data_and_the_theme_go_into_their_places_and_cannot_close_them() {
        let template = format!("<html>{THEME_PLACE}{DATA_PLACE}</html>");
        let written = page(&template, r#"{"map":"</script><b>"}"#, "a::after { content: '</style>' }").expect("the template has both places");
        assert!(written.contains(r#"{"map":"\u003c/script>\u003cb>"}"#));
        assert!(written.contains(r"content: '<\/style>'"));
        assert_eq!(written.matches("</script>").count(), 1);
        assert_eq!(written.matches("</style>").count(), 1);
    }

    #[test]
    fn a_page_with_no_place_for_the_data_is_not_written() {
        assert!(page("<html></html>", "{}", "").is_none());
    }
}
