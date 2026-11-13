//! The page's files as it serves them: CSS without its comments and indents, JS without its comment lines, joined under their
//! names. Std only: the dev tools' mock command includes this file, so a mockup gets the page's own styles.
use std::fs;
use std::path::Path;

pub fn read(dir: &Path, name: &str) -> String {
    fs::read_to_string(dir.join(name)).unwrap_or_default()
}

/// CSS without its comments (but a `{{SLOT}}` mark) and its line indents.
pub fn css_served(text: &str) -> String {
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
pub fn js_served(text: &str) -> String {
    text.split_inclusive('\n')
        .filter(|line| {
            !(line.ends_with('\n') && line.trim_start_matches([' ', '\t']).starts_with("//"))
        })
        .collect()
}

/// A file as the page gets it: CSS and JS lighter, `vendor/` as it is.
pub fn served(dir: &Path, name: &str) -> String {
    let text = read(dir, name);
    if name.ends_with(".css") {
        css_served(&text)
    } else if name.ends_with(".js") && !name.starts_with("vendor/") {
        js_served(&text)
    } else {
        text
    }
}

pub fn joined(dir: &Path, names: &[&str]) -> String {
    names
        .iter()
        .map(|name| format!("/* {name} */\n{}", served(dir, name)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The three style slots of a page, filled the same for the page and the mockups.
pub fn tokens_css(dir: &Path) -> String {
    format!("{}\n{}", read(dir, "ui/tokens.css"), read(dir, super::files::BUTTON_CSS))
}

pub fn common_css(dir: &Path) -> String {
    joined(dir, super::files::COMMON_CSS)
}

pub fn ui_css(dir: &Path) -> String {
    joined(dir, super::files::UI_CSS)
}

/// The parts the plugins add later, of one file ending (`.css`, `.js`).
pub fn all_later(end: &str) -> Vec<&'static str> {
    super::files::LATER
        .iter()
        .flat_map(|(_, names)| ending(names, end))
        .collect()
}

/// A slot of the page and the text that fills it.
pub type Slot<'a> = (&'static str, Box<dyn Fn() -> String + 'a>);

/// The style slots of index.html: the one list the page and the mockups both fill.
pub fn style_slots(dir: &Path) -> Vec<Slot<'_>> {
    vec![
        ("/*{{TOKENS_CSS}}*/", Box::new(move || tokens_css(dir))),
        ("/*{{COMMON_CSS}}*/", Box::new(move || common_css(dir))),
        ("/*{{UI_CSS}}*/", Box::new(move || ui_css(dir))),
        ("/*{{LATER_CSS}}*/", Box::new(move || joined(dir, &all_later(".css")))),
    ]
}

pub fn ending(names: &[&'static str], end: &str) -> Vec<&'static str> {
    names
        .iter()
        .copied()
        .filter(|name| name.ends_with(end))
        .collect()
}

/// A page's own `<style>` and `<script>` bodies follow the same rules.
pub fn own(html: &str) -> String {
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
