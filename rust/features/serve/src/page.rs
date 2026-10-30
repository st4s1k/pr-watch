//! The pages put together as `dashboard/pages.py` does: the tokens, the shared style and script, the start guard, the
//! vendored code, every ui file in its order, inlined; the saved theme, the switch words and the title. The page's
//! files are read from the install's `dashboard/` folder at each request, so a changed file shows at the next load.
use std::fs;
use std::path::{Path, PathBuf};

use crate::files::*;

const SWITCH_HELP: &str = include_str!("../data/switch_help.json");
const RULE_SWITCH_WORDS: &str = include_str!("../data/rule_switch_words.json");
const RULE_PAGE: &str = include_str!("../data/rule_page.json");

/// A slot of the page and the text that fills it.
type Slot<'a> = (&'static str, Box<dyn Fn() -> String + 'a>);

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

fn read(dir: &Path, name: &str) -> String {
    fs::read_to_string(dir.join(name)).unwrap_or_default()
}

/// CSS without its comments (but a `{{SLOT}}` mark) and its line indents.
fn css_served(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("/*") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 2..];
        if after.starts_with("{{") {
            out.push_str("/*");
            rest = after;
        } else if let Some(end) = after.find("*/") {
            rest = &after[end + 2..];
        } else {
            return unindented(&out);
        }
    }
    out.push_str(rest);
    unindented(&out)
}

fn unindented(text: &str) -> String {
    text.split_inclusive('\n')
        .map(|line| line.trim_start_matches([' ', '\t']))
        .collect()
}

/// JS without its comment lines.
fn js_served(text: &str) -> String {
    text.split_inclusive('\n')
        .filter(|line| {
            !(line.ends_with('\n') && line.trim_start_matches([' ', '\t']).starts_with("//"))
        })
        .collect()
}

/// A file as the page gets it: CSS and JS lighter, `vendor/` as it is.
fn served(dir: &Path, name: &str) -> String {
    let text = read(dir, name);
    if name.ends_with(".css") {
        css_served(&text)
    } else if name.ends_with(".js") && !name.starts_with("vendor/") {
        js_served(&text)
    } else {
        text
    }
}

fn joined(dir: &Path, names: &[&str]) -> String {
    names
        .iter()
        .map(|name| format!("/* {name} */\n{}", served(dir, name)))
        .collect::<Vec<_>>()
        .join("\n")
}

fn ending(names: &[&'static str], end: &str) -> Vec<&'static str> {
    names
        .iter()
        .copied()
        .filter(|name| name.ends_with(end))
        .collect()
}

/// A page's own `<style>` and `<script>` bodies follow the same rules.
fn own(html: &str) -> String {
    let html = body_of(html, "<style>", "</style>", css_served);
    body_of(&html, "<script>", "</script>", js_served)
}

fn body_of(html: &str, open: &str, close: &str, serve: fn(&str) -> String) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(at) = rest.find(open) {
        let Some(end) = rest[at + open.len()..].find(close) else {
            break;
        };
        let from = at + open.len();
        out.push_str(&rest[..from]);
        out.push_str(&serve(&rest[from..from + end]));
        rest = &rest[from + end..];
    }
    out.push_str(rest);
    out
}

/// A plugin's parts as the page adds them: `{"css", "js"}`; None for no such plugin.
pub fn later(dir: &Path, name: &str) -> Option<serde_json::Value> {
    let (_, names) = LATER.iter().find(|(plugin, _)| *plugin == name)?;
    Some(serde_json::json!({
        "css": joined(dir, &ending(names, ".css")),
        "js": joined(dir, &ending(names, ".js")),
    }))
}

fn all_later(end: &str) -> Vec<&'static str> {
    LATER
        .iter()
        .flat_map(|(_, names)| ending(names, end))
        .collect()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}

/// The page `name` (index.html, setup.html, gallery.html) as served. `ui`: the saved look as JSON.
pub fn page(dir: &Path, name: &str, ui: &str, title: &str) -> String {
    let with = |names: &[&str], more: &[&str]| joined(dir, &[more, names].concat());
    let slots: [Slot; 10] = [
        (
            "/*{{TOKENS_CSS}}*/",
            Box::new(|| format!("{}\n{}", read(dir, "ui/tokens.css"), read(dir, BUTTON_CSS))),
        ),
        (
            "/*{{START_GUARD}}*/",
            Box::new(|| read(dir, "startguard.js")),
        ),
        ("/*{{COMMON_CSS}}*/", Box::new(|| joined(dir, COMMON_CSS))),
        ("/*{{COMMON_JS}}*/", Box::new(|| joined(dir, COMMON_JS))),
        ("/*{{UI_CSS}}*/", Box::new(|| joined(dir, UI_CSS))),
        ("/*{{UI_JS}}*/", Box::new(|| with(UI_JS, VENDORED))),
        (
            "/*{{SETUP_UI_CSS}}*/",
            Box::new(|| joined(dir, SETUP_UI_CSS)),
        ),
        ("/*{{SETUP_UI_JS}}*/", Box::new(|| joined(dir, SETUP_UI_JS))),
        (
            "/*{{LATER_CSS}}*/",
            Box::new(|| joined(dir, &all_later(".css"))),
        ),
        (
            "/*{{LATER_JS}}*/",
            Box::new(|| joined(dir, &all_later(".js"))),
        ),
    ];
    let mut html = own(&read(dir, name));
    for (mark, text) in &slots {
        if html.contains(mark) {
            html = html.replace(mark, &text());
        }
    }
    html.replace("/*{{UI}}*/null", ui)
        .replace("/*{{SWITCH_HELP}}*/{}", SWITCH_HELP)
        .replace("/*{{RULE_SWITCH_WORDS}}*/{}", RULE_SWITCH_WORDS)
        .replace("/*{{RULE_PAGE}}*/{}", RULE_PAGE)
        .replace("{{TITLE}}", &escape(title))
}
