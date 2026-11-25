// The daily docs sweep's queue item (mod.rs queues it; the session: sweep.rs). One docs item for every page that drifted
// ("Docs sweep: <pages>.", S, M over 4 pages), a bullet per page with its drifts and its pictures in it. A page with a drift
// lists every picture it shows, each at its size now, and says none is retaken yet (no picture tool runs). A page under dev/
// is the tools': swept only when DEV_PAGES names it (the maintainer, 2026-10-27: "A named list"), its item in the tools lane. A page a
// waiting sweep item names is left; a sweep item that waits in the queue folds into the new one, every Confirmed line kept. Pure: the
// pages, the pictures and their sizes come in. The twin of what runner/ts/docsitem.ts was.
use crate::queue::text::title_of_text;
use regex::Regex;
use serde::Deserialize;
use std::sync::LazyLock;

/// A page still says `old`; it is `new` since `version`
#[derive(Deserialize, Clone, Default)]
#[serde(default)]
pub struct Drift {
    pub page: String,
    pub old: String,
    pub new: String,
    pub version: String,
}

/// A picture on `page` that shows an old look since `version` ("": its page drifted)
#[derive(Deserialize, Clone, Default)]
#[serde(default)]
pub struct Picture {
    pub page: String,
    pub picture: String,
    pub version: String,
}

/// A page and its bullet lines
pub type PageLines = (String, Vec<String>);

pub const CONFIRMED: &str = "Confirmed: the maintainer, 2026-10-13: \"dont forget a docs sweep periodically to keep everything up to date, images docs etc\" (the daily docs sweep queues each page that drifted).";
const OURS: [&str; 3] = [
    " still says ",
    " no longer matches the app",
    " shows an old look",
]; // the sweep's own old titles, after the page
const WAITS: &str = "is not retaken: no picture tool runs since the Python app went (ee1e77342), and none is drawn by hand. It waits for a Rust-app picture shooter."; // no picture shooter in the Rust app yet
const NEW: &str = "Docs sweep: ";
const MANY: usize = 4; // pages: more is an M

/// The dev pages the sweep also checks (the maintainer, 2026-10-27); every other page under dev/ stays out. The session's task names
/// them too (sweep.rs)
pub const DEV_PAGES: [&str; 4] = [
    "docs/development/dev-tools.md",
    "dev/specs/devboard.md",
    "dev/specs/model-effort-tree.md",
    "dev/runner/charter.md",
];

/// A page the sweep queues a fix for: one outside dev/, or a dev page on the list (the tools' guide sits in docs/development/)
pub fn swept(page: &str) -> bool {
    !page.starts_with("dev/") || DEV_PAGES.contains(&page)
}

/// The queue lane of a page's fix: a dev page is the tools', the rest the app's
pub fn lane_of(page: &str) -> &'static str {
    if page.starts_with("dev/") || DEV_PAGES.contains(&page) {
        "tools"
    } else {
        "app"
    }
}

/// Words for a bold title: one line, no star (a "**" would end the bold)
fn clean(words: &str) -> String {
    words
        .replace('*', "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The picture links a page's text shows, as written (no web link, no anchor or query), in the order it shows them
pub fn picture_links(text: &str) -> Vec<String> {
    static IMAGE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"!\[[^\]]*\]\(\s*<?([^)\s>]+)|<img[^>]*\ssrc=["']([^"']+)"#)
            .expect("a fixed pattern")
    });
    static PICTURE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)\.(png|jpe?g|gif|svg|webp)$").expect("a fixed pattern"));
    static WEB: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[a-z]+:").expect("a fixed pattern"));
    let links = IMAGE
        .captures_iter(text)
        .filter_map(|m| m.get(1).or(m.get(2)))
        .map(|m| m.as_str());
    let bare = links.map(|l| l.split(['#', '?']).next().unwrap_or(""));
    bare.filter(|l| PICTURE.is_match(l) && !WEB.is_match(l))
        .map(String::from)
        .collect()
}

/// One page's bullet: the page, then each drift and each picture to re-shoot, one level in; `size_of`: a picture's size, "" unknown
pub fn bullets(
    page: &str,
    drifts: &[&Drift],
    pictures: &[Picture],
    size_of: impl Fn(&str) -> String,
) -> Vec<String> {
    let mut lines = vec![format!("- {page}")];
    lines.extend(drifts.iter().map(|d| {
        format!(
            "  - It still says {}; it is {} since {}.",
            clean(&d.old),
            clean(&d.new),
            d.version
        )
    }));
    for p in pictures {
        let size = Some(size_of(&p.picture)).filter(|s| !s.is_empty());
        let since = Some(p.version.as_str())
            .filter(|v| !v.is_empty())
            .map(|v| format!("its look changed in {v}"));
        let notes: Vec<String> = size.into_iter().chain(since).collect();
        let notes = if notes.is_empty() {
            String::new()
        } else {
            format!(" ({})", notes.join(", "))
        };
        lines.push(format!("  - The picture {}{notes} {WAITS}", p.picture));
    }
    lines
}

/// The docs item of the sweep: S · docs, M over 4 pages. `extra`: the Confirmed lines of a waiting item it replaces that are not ours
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
    lines.push("Change only what drifted; the page's other words stay.".to_string());
    lines.push(CONFIRMED.to_string());
    lines.extend(extra.iter().cloned());
    lines.join("\n") + "\n"
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// (each page with its bullet lines, the Confirmed lines that are not ours) of a waiting docs-sweep item's text, in the new form (a
/// bullet per page, its lines one level in) or the old (one page: its title's first word, every bullet the page's)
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
    let base = marks.iter().map(|l| indent(l)).min().unwrap_or(0); // a Queue item's lines sat 3 in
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

/// Whether a waiting item's title is a sweep's
pub fn is_sweep(title: &str) -> bool {
    title.starts_with(NEW) || OURS.iter().any(|o| title.contains(o))
}

/// The pages a waiting sweep item's title names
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

/// Whether one of the waiting `titles` is a sweep item that names `page`
pub fn still_queued(page: &str, titles: &[&str]) -> bool {
    titles
        .iter()
        .any(|t| is_sweep(t) && pages_of(t).contains(&page))
}

/// What the sweep did, in one line for queue.log; `failed`: each page with why it was not queued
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
