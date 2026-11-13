//! The page's files as it serves them: CSS without its comments and indents, JS without its comment lines, joined under their
//! names. Std only: the dev tools' mock command includes this file, so a mockup gets the page's own styles.
use std::fs;
use std::path::Path;

/// The page's `dashboard/` folder: reads, lights and joins its files.
pub struct Sheet<'a> {
    dir: &'a Path,
}

/// A slot of the page and the text that fills it.
pub type Slot<'a> = (&'static str, Box<dyn Fn() -> String + 'a>);

impl<'a> Sheet<'a> {
    pub fn new(dir: &'a Path) -> Self {
        Sheet { dir }
    }

    pub fn read(&self, name: &str) -> String {
        fs::read_to_string(self.dir.join(name)).unwrap_or_default()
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
                return Self::unindented(&out);
            }
        }
        out.push_str(rest);
        Self::unindented(&out)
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
    pub fn served(&self, name: &str) -> String {
        let text = self.read(name);
        if name.ends_with(".css") {
            Self::css_served(&text)
        } else if name.ends_with(".js") && !name.starts_with("vendor/") {
            Self::js_served(&text)
        } else {
            text
        }
    }

    pub fn joined(&self, names: &[&str]) -> String {
        names
            .iter()
            .map(|name| format!("/* {name} */\n{}", self.served(name)))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The three style slots of a page, filled the same for the page and the mockups.
    pub fn tokens_css(&self) -> String {
        format!(
            "{}\n{}",
            self.read("ui/tokens.css"),
            self.read(super::files::BUTTON_CSS)
        )
    }

    pub fn common_css(&self) -> String {
        self.joined(super::files::COMMON_CSS)
    }

    pub fn ui_css(&self) -> String {
        self.joined(super::files::UI_CSS)
    }

    /// The parts the plugins add later, of one file ending (`.css`, `.js`).
    pub fn all_later(end: &str) -> Vec<&'static str> {
        super::files::LATER
            .iter()
            .flat_map(|(_, names)| Self::ending(names, end))
            .collect()
    }

    /// The style slots of index.html: the one list the page and the mockups both fill.
    pub fn style_slots(&self) -> Vec<Slot<'_>> {
        vec![
            ("/*{{TOKENS_CSS}}*/", Box::new(move || self.tokens_css())),
            ("/*{{COMMON_CSS}}*/", Box::new(move || self.common_css())),
            ("/*{{UI_CSS}}*/", Box::new(move || self.ui_css())),
            (
                "/*{{LATER_CSS}}*/",
                Box::new(move || self.joined(&Self::all_later(".css"))),
            ),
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
        let html = Self::body_of(html, "<style>", "</style>", Self::css_served);
        Self::body_of(&html, "<script>", "</script>", Self::js_served)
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
}
