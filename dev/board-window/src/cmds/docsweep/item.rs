use crate::queue::text::title_of_text;
use serde::Deserialize;

#[derive(Deserialize, Clone, Default)]
#[serde(default)]
pub struct Drift {
    pub page: String,
    pub old: String,
    pub new: String,
    pub version: String,
}

pub type PageLines = (String, Vec<String>);

pub const CONFIRMED: &str = "Confirmed: the maintainer, 2026-10-13: \"dont forget a docs sweep periodically to keep everything up to date, images docs etc\" (the daily docs sweep queues each page that drifted).";
const OURS: [&str; 3] = [
    " still says ",
    " no longer matches the app",
    " shows an old look",
];
const NEW: &str = "Docs sweep: ";
const MANY: usize = 4;

pub const DEV_PAGES: [&str; 4] = [
    "docs/development/dev-tools.md",
    "dev/specs/devboard.md",
    "dev/specs/model-effort-tree.md",
    "dev/runner/charter.md",
];

pub fn swept(page: &str) -> bool {
    !page.starts_with("dev/") || DEV_PAGES.contains(&page)
}

pub fn lane_of(page: &str) -> &'static str {
    if page.starts_with("dev/") || DEV_PAGES.contains(&page) {
        "tools"
    } else {
        "app"
    }
}

fn clean(words: &str) -> String {
    words
        .replace('*', "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn bullets(page: &str, drifts: &[&Drift]) -> Vec<String> {
    let mut lines = vec![format!("- {page}")];
    lines.extend(drifts.iter().map(|d| {
        format!(
            "  - It still says {}; it is {} since {}.",
            clean(&d.old),
            clean(&d.new),
            d.version
        )
    }));
    lines
}

pub fn item(pages: &[PageLines], day: &str, extra: &[String]) -> String {
    let names: Vec<&str> = pages.iter().map(|(page, _)| page.as_str()).collect();
    let mut lines = vec![
        format!(
            "**{NEW}{}.** *({} · docs)*",
            names.join(", "),
            if names.len() > MANY { "M" } else { "S" }
        ),
        format!(
            "The docs sweep of {day} found {} no longer matching the app.",
            if names.len() == 1 {
                "this page"
            } else {
                "these pages"
            }
        ),
    ];
    lines.extend(pages.iter().flat_map(|(_, lines)| lines.iter().cloned()));
    lines.push("Change only what drifted; keep user docs under 250 visible lines (tables and collapsible <details> blocks), and leave accurate words alone.".to_string());
    lines.push(CONFIRMED.to_string());
    lines.extend(extra.iter().cloned());
    lines.join("\n") + "\n"
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

pub fn sweep_pages(text: &str) -> (Vec<PageLines>, Vec<String>) {
    let lines: Vec<String> = text
        .trim()
        .lines()
        .enumerate()
        .map(|(i, l)| {
            let l = l.trim_end();
            if i == 0 || l.trim_start().starts_with('-') {
                l.to_string()
            } else {
                l.trim().to_string()
            }
        })
        .collect();
    let extra = lines
        .iter()
        .filter(|l| l.starts_with("Confirmed:") && !l.starts_with(&CONFIRMED[..60]))
        .cloned()
        .collect();
    let title = title_of_text(lines.first().map_or("", String::as_str));
    let marks: Vec<&String> = lines
        .iter()
        .skip(1)
        .filter(|l| l.trim_start().starts_with("- "))
        .collect();
    let said = |l: &str| l.trim()[2..].to_string();
    if !title.starts_with(NEW) {
        let page = title.split(' ').next().unwrap_or("").to_string();
        let own = std::iter::once(format!("- {page}"))
            .chain(marks.iter().map(|l| format!("  - {}", said(l))))
            .collect();
        return (vec![(page, own)], extra);
    }
    let base = marks.iter().map(|l| indent(l)).min().unwrap_or(0);
    let mut pages: Vec<PageLines> = vec![];
    for l in marks {
        if indent(l) == base {
            pages.push((said(l), vec![format!("- {}", said(l))]));
        } else if let Some((_, own)) = pages.last_mut() {
            own.push(format!("  - {}", said(l)));
        }
    }
    (pages, extra)
}

pub fn is_sweep(title: &str) -> bool {
    title.starts_with(NEW) || OURS.iter().any(|o| title.contains(o))
}

pub fn pages_of(title: &str) -> Vec<&str> {
    match title.strip_prefix(NEW) {
        Some(named) => named
            .trim_end_matches('.')
            .split(", ")
            .map(str::trim)
            .collect(),
        None => vec![title.split(' ').next().unwrap_or("")],
    }
}

pub fn still_queued(page: &str, titles: &[&str]) -> bool {
    titles.iter().any(|t| {
        (is_sweep(t) && pages_of(t).contains(&page))
            || (t.starts_with("Rewrite ") && t.contains(page))
    })
}

pub fn summary(queued: &[String], waiting: &[String], failed: &[(String, String)]) -> String {
    if queued.is_empty() && waiting.is_empty() && failed.is_empty() {
        return "nothing drifted".to_string();
    }
    let mut parts = vec![format!(
        "{} queued{}{}",
        queued.len(),
        if queued.is_empty() { "" } else { ": " },
        queued.join(", ")
    )];
    if !waiting.is_empty() {
        parts.push(format!(
            "{} already queued: {}",
            waiting.len(),
            waiting.join(", ")
        ));
    }
    if !failed.is_empty() {
        let each: Vec<String> = failed
            .iter()
            .map(|(page, why)| format!("{page} ({why})"))
            .collect();
        parts.push(format!("{} not queued: {}", failed.len(), each.join("; ")));
    }
    parts.join(" · ")
}
