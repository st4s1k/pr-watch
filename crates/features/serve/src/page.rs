//! The pages put together as `dashboard/pages.py` does: the tokens, the shared style and script, the start guard, the
//! vendored code, every ui file in its order, inlined; the saved theme, the switch words and the title. The page's
//! files are read from the install's `dashboard/` folder at each request, so a changed file shows at the next load.
use std::path::{Path, PathBuf};

use prw_core::html;

use crate::files::*;
use crate::sheet::{Sheet, Slot};

const SWITCH_HELP: &str = include_str!("../data/switch_help.json");
const RULE_SWITCH_WORDS: &str = include_str!("../data/rule_switch_words.json");

/// The `dashboard/` folder: the flag's, else `PRW_PAGE_DIR`, else the first one beside prw or in a folder above it.
pub fn find_dir(flag: Option<&str>) -> Result<PathBuf, String> {
    let given = flag
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("PRW_PAGE_DIR").map(PathBuf::from));
    if let Some(dir) = given {
        return Ok(dir);
    }
    let exe =
        std::env::current_exe().map_err(|why| format!("prw's own place is not known: {why}"))?;
    exe.ancestors()
        .map(|folder| folder.join("dashboard"))
        .find(|dir| dir.join("index.html").is_file())
        .ok_or_else(|| "the page's files are not found: pass --page-dir or set PRW_PAGE_DIR".into())
}

/// A plugin's parts as the page adds them: `{"css", "js"}`; None for no such plugin.
pub fn later(dir: &Path, name: &str) -> Option<serde_json::Value> {
    let (_, names) = LATER.iter().find(|(plugin, _)| *plugin == name)?;
    Some(serde_json::json!({
        "css": Sheet::new(dir).joined(&Sheet::ending(names, ".css")),
        "js": Sheet::new(dir).joined(&Sheet::ending(names, ".js")),
    }))
}

/// The page `name` (index.html, gallery.html) as served. `ui`: the saved look as JSON.
pub fn page(dir: &Path, name: &str, ui: &str, title: &str) -> String {
    let sheet = Sheet::new(dir);
    let with = |names: &[&str], more: &[&str]| sheet.joined(&[more, names].concat());
    let mut slots: Vec<Slot> = vec![
        (
            "/*{{START_GUARD}}*/",
            Box::new(|| sheet.read("startguard.js")),
        ),
        ("/*{{COMMON_JS}}*/", Box::new(|| sheet.joined(COMMON_JS))),
        ("/*{{UI_JS}}*/", Box::new(|| with(UI_JS, VENDORED))),
        (
            "/*{{LATER_JS}}*/",
            Box::new(|| sheet.joined(&Sheet::all_later(".js"))),
        ),
    ];
    slots.extend(sheet.style_slots());
    let mut html = Sheet::own(&sheet.read(name));
    for (mark, text) in &slots {
        if html.contains(mark) {
            html = html.replace(mark, &text());
        }
    }
    html.replace("/*{{UI}}*/null", ui)
        .replace("/*{{SWITCH_HELP}}*/{}", SWITCH_HELP)
        .replace("/*{{RULE_SWITCH_WORDS}}*/{}", RULE_SWITCH_WORDS)
        .replace("{{TITLE}}", &html::escape(title))
}
