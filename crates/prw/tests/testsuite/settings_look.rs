//! Settings and the first run wear the old page's look (the maintainer, 2026-11-05: "port the layout, don't reinvent"):
//! the dashboard's own files are linked and no look is defined twice, every class the markup uses has a rule, fields sit
//! beside their names, Model per review is one row per kind, the sidebar and the Save bar are back, and a phone keeps
//! its list of sections. `prw` runs as a program in the sandbox with the fake gh.
use crate::common;

use std::collections::BTreeSet;
use std::path::Path;

use common::server::{Reply, Server};
use common::PRW;
use testkit::Sandbox;

const FORM: (&str, &str) = ("Content-Type", "application/x-www-form-urlencoded");
const SECTIONS: [&str; 14] = [
    "general",
    "github",
    "checking",
    "automation",
    "reviews",
    "usage",
    "mine",
    "tickets",
    "repos",
    "jira",
    "updates",
    "claude",
    "phone",
    "advanced",
];

fn started() -> (Sandbox, Server) {
    let s = Sandbox::new(PRW);
    s.config(
        r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}], "review_level": "full"}"#,
    );
    let server = Server::start(&s, &[]);
    (s, server)
}

fn page(server: &Server, path: &str) -> Reply {
    server.get(&format!(
        "{path}{}t={}",
        common::server::join(path),
        server.token
    ))
}

fn post(server: &Server, path: &str, body: &str) -> Reply {
    let origin = format!("http://127.0.0.1:{}", server.port);
    let headers = [("Origin", origin.as_str()), ("HX-Request", "true"), FORM];
    server.ask(
        "POST",
        &format!("{path}?t={}", server.token),
        &headers,
        body,
    )
}

/// The page's own `<style>` parts.
fn inline(html: &str) -> String {
    html.split("<style>")
        .skip(1)
        .filter_map(|part| part.split("</style>").next())
        .collect()
}

fn dashboard(name: &str) -> String {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../dashboard")
        .join(name);
    std::fs::read_to_string(file).unwrap_or_else(|why| panic!("{name}: {why}"))
}

/// The classes a page's markup uses.
fn classes(html: &str) -> BTreeSet<String> {
    let mut all = BTreeSet::new();
    for part in html.split("class=\"").skip(1) {
        let list = part.split('"').next().unwrap_or("");
        all.extend(
            list.split_whitespace()
                .filter(|name| {
                    name.chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                })
                .map(String::from),
        );
    }
    all
}

/// How many times `rule` starts a line of `css`, once the layer's indent is gone.
fn defined(css: &str, rule: &str) -> usize {
    css.lines()
        .filter(|line| line.trim_start().starts_with(rule))
        .count()
}

#[test]
fn the_pages_link_the_live_dashboard_files_and_define_no_look_twice() {
    let (_s, server) = started();
    let look = page(&server, "/look.css").body;
    for file in [
        "ui/tokens.css",
        "fonts.css",
        "common.css",
        "ui/button/button.css",
        "ui/switchhelp/switchhelp.css",
        "ui/settingsframe/settingsframe.css",
        "ui/rules/rules.css",
        "ui/rulegrid/rulegrid.css",
        "ui/reviewmodels/reviewmodels.css",
    ] {
        let first = dashboard(file)
            .lines()
            .find(|l| {
                l.starts_with(':')
                    || l.starts_with('.')
                    || l.starts_with('@')
                    || l.starts_with("button")
            })
            .unwrap()
            .to_string();
        assert!(
            look.contains(first.trim()),
            "{file} is in the look: {first}"
        );
    }
    let general = page(&server, "/settings/general").body;
    let setup = page(&server, "/setup").body;
    for html in [&general, &setup] {
        let own = inline(html);
        let all = format!("{look}\n{own}");
        for rule in [
            ".switch {",
            ".track {",
            "button {",
            "button, a.button {",
            "header {",
            ".icon {",
            ".meta {",
            ".hint {",
            ".steps {",
            ".swhelp {",
        ] {
            assert!(defined(&all, rule) <= 1, "{rule} is defined twice");
            assert_eq!(
                defined(&own, rule),
                0,
                "{rule} is the dashboard's, not the page's own"
            );
        }
        assert!(
            !own.contains("--space-m:") && !own.contains("@font-face"),
            "no tokens or fonts of its own"
        );
    }
}

#[test]
fn every_class_the_markup_uses_has_a_rule_in_the_shipped_stylesheet() {
    let (_s, server) = started();
    let look = page(&server, "/look.css").body;
    let mut bare = BTreeSet::new();
    let mut pages: Vec<String> = SECTIONS
        .iter()
        .map(|key| format!("/settings/{key}"))
        .collect();
    pages.push("/setup".into());
    // a hook only the page's script or a test reads is no style
    let hooks = [
        "advanced",
        "on",
        "here",
        "none",
        "picked",
        "searching",
        "bad",
        "open",
        "up",
        "full",
        "com",
        "off",
        "k",
        "c",
        "tpick",
        "tunit",
        "rstopname",
    ];
    for path in pages {
        let html = page(&server, &path).body;
        let css = format!("{look}\n{}", inline(&html));
        for name in classes(&html) {
            let dotted = format!(".{name}");
            let found = css.match_indices(&dotted).any(|(at, _)| {
                !css[at + dotted.len()..]
                    .starts_with(|c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            });
            if !found && !hooks.contains(&name.as_str()) {
                bare.insert(format!("{path}: {name}"));
            }
        }
    }
    assert!(bare.is_empty(), "classes with no rule: {bare:#?}");
}

#[test]
fn a_field_sits_beside_its_name_and_the_frame_has_its_sidebar_line_description_and_bar() {
    let (_s, server) = started();
    let look = page(&server, "/look.css").body;
    assert!(
        look.contains("grid-template-columns: 180px 1fr"),
        "the label column, then the field"
    );
    let reviews = page(&server, "/settings/reviews").body;
    let (before, advanced) = reviews
        .split_once("<details class=\"advanced\"")
        .expect("the fold");
    assert!(
        before.contains("<div class=\"apart\" role=\"separator\"></div><a data-sec=\"advanced\""),
        "the line above Advanced"
    );
    assert!(
        before.contains("<div class=\"secsub\">What a review may do"),
        "the one-line description under the title"
    );
    assert!(
        advanced.contains("<div class=\"actions\" id=\"foot-reviews\">"),
        "the bar"
    );
    assert!(
        advanced.contains("Undo last save") && advanced.contains("<span class=\"spacer\">"),
        "Undo at the left, the rest after"
    );
    // Model per review: the captions once, then a row per kind with Model and Effort side by side
    assert_eq!(
        advanced.matches("class=\"mhead\"").count(),
        1,
        "the column headers, once"
    );
    let rows: Vec<&str> = advanced.split("class=\"field mrow").skip(1).collect();
    assert_eq!(rows.len(), 10, "a row per kind");
    for row in &rows {
        let row = row.split("data-name=").next().map(|_| *row).unwrap();
        let row = &row[..row.find("<div class=\"field").unwrap_or(row.len())];
        assert_eq!(
            row.matches("<select").count(),
            2,
            "Model and Effort in one row: {row}"
        );
    }
}

#[test]
fn the_bar_counts_the_changes_and_discard_leaves_them() {
    let (_s, server) = started();
    let none = post(
        &server,
        "/settings/reviews/check",
        "find=&review_level=full",
    );
    assert!(
        !none.body.contains("class=\"count\""),
        "nothing changed, no count: {}",
        none.body
    );
    let one = post(
        &server,
        "/settings/reviews/check",
        "find=&review_level=comments",
    );
    assert!(one.body.contains("1 change · Reviews"), "{}", one.body);
    assert!(one.body.contains("id=\"discard-reviews\""), "{}", one.body);
    let two = post(
        &server,
        "/settings/reviews/check",
        "find=&review_level=comments&auto_review.max_lines=120",
    );
    assert!(two.body.contains("2 changes · Reviews"), "{}", two.body);
}

#[test]
fn a_phone_keeps_its_list_of_sections_then_one_section_under_back() {
    let (_s, server) = started();
    let look = page(&server, "/look.css").body;
    for part in [
        "@media (max-width: 700px)",
        ".cfgsheet:not(.picked) .cfgmain",
        ".cfgsheet.picked .cfgside",
    ] {
        assert!(look.contains(part), "the phone rule {part}");
    }
    let section = page(&server, "/settings/general").body;
    assert!(
        section.contains("class=\"cfgsheet picked\""),
        "one section picked: {section}"
    );
    assert!(
        section.contains("href=\"/settings/general?list=1&amp;t="),
        "‹ Settings leads to the list"
    );
    let list = page(&server, "/settings/general?list=1").body;
    assert!(
        list.contains("class=\"cfgsheet\""),
        "the list: nothing picked: {list}"
    );
    let start = page(&server, "/settings");
    assert_eq!(start.code, 303);
    assert!(
        start.head.contains("list=1"),
        "Settings opens at the list: {}",
        start.head
    );
}

#[test]
fn the_look_holds_the_settings_files_of_the_dashboard() {
    let (_s, server) = started();
    let look = page(&server, "/look.css").body;
    let names = [
        "ui/settingsframe/settingsframe.css",
        "ui/settingsfoot/settingsfoot.css",
        "ui/settingstools/settingstools.css",
        "ui/automation/automation.css",
        "ui/reviewmodels/reviewmodels.css",
        "ui/rules/rules.css",
        "ui/rulegrid/rulegrid.css",
        "ui/instructions/instructions.css",
    ];
    for name in names {
        let first = dashboard(name)
            .lines()
            .find(|l| l.trim_start().starts_with('.'))
            .unwrap()
            .trim()
            .to_string();
        assert!(look.contains(&first), "{name} is in the look: {first}");
    }
}
