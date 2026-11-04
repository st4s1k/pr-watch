//! The "?" of Settings (part 3 of the rows): every grey explaining line sits behind a "?" after its name, the words
//! unchanged, its More link at the tooltip's end; the page loads the one script that places the tooltip. `prw serve`
//! runs as a program in a sandbox with the fake gh.
use crate::common;

use std::fs;

use common::server::Server;
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

const SECTIONS: [(&str, &str); 14] = [
    ("general", "general"),
    ("github", "github"),
    ("checking", "checking"),
    ("automation", "automation"),
    ("reviews", "reviews"),
    ("usage", "usage"),
    ("mine", "my-prs"),
    ("tickets", "tickets"),
    ("repos", "repos-and-rules"),
    ("jira", "jira"),
    ("updates", "updates"),
    ("claude", "claude-code"),
    ("phone", "phone"),
    ("advanced", "advanced"),
];

/// A server whose copy of PR Watch is an app of the repo `acme/pr-watch` on `github.example`, or one that is
/// nowhere (an empty release folder).
fn started(place: Option<&str>) -> (Sandbox, Server) {
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "repos": []}"#);
    s.world(&json!({"answers": [{"args": ["api", "user"], "stdout": "me\n"}]}).to_string());
    let release = s.root().join("Help.app/Contents/Resources/pr-watch");
    fs::create_dir_all(&release).unwrap();
    if let Some(place) = place {
        fs::write(release.join("VERSION"), "1.0.0\n").unwrap();
        fs::write(release.join("UPSTREAM"), format!("{place}\n")).unwrap();
    }
    let release = release.to_string_lossy().into_owned();
    let server = Server::start(&s, &[("PRW_RELEASE_DIR", release.as_str())]);
    (s, server)
}

/// The words of each tooltip on a page, with the More link they end in kept as it is written.
fn tips(html: &str) -> Vec<&str> {
    html.split("<span class=\"tip\">")
        .skip(1)
        .map(|rest| rest.split("</span>").next().unwrap())
        .collect()
}

#[test]
fn every_section_names_what_it_is_for_behind_a_question_mark_with_more_at_its_end() {
    let (_s, server) = started(Some("github.example/acme/pr-watch"));
    for (key, docs) in SECTIONS {
        let html = server.page(&format!("/settings/{key}")).body;
        assert!(
            !html.contains("class=\"about\"") && !html.contains("<details class=\"why\""),
            "{key}: a grey line is still on the page: {html}"
        );
        let first = tips(&html)
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("{key}: no tooltip: {html}"));
        let more = format!(
            "<a class=\"more\" href=\"https://github.example/acme/pr-watch/blob/main/docs/configuration/{docs}/README.md\" target=\"_blank\" rel=\"noopener\">More</a>"
        );
        assert!(
            first.ends_with(&more),
            "{key}: More ends the tooltip: {first}"
        );
        assert!(
            html.contains("<h1>")
                && html.split("<h1>").nth(1).is_some_and(|h| h
                    .split("</h1>")
                    .next()
                    .unwrap()
                    .contains("class=\"swhelp\"")),
            "{key}: the ? sits in the heading: {html}"
        );
    }
}

#[test]
fn a_fields_help_keeps_its_words_behind_the_same_question_mark() {
    let (_s, server) = started(Some("github.example/acme/pr-watch"));
    let html = server.page("/settings/general").body;
    assert!(
        tips(&html).iter().any(|tip| tip.starts_with(
            "How this page looks. Kept on this Mac and on your phone. <a class=\"more\""
        )),
        "{html}"
    );
    assert!(
        html.contains("class=\"swhelp\" tabindex=\"0\" role=\"button\""),
        "the ? takes the keyboard and a tap: {html}"
    );
}

#[test]
fn without_a_known_place_the_tooltip_has_its_words_and_no_dead_more_link() {
    let (_s, server) = started(None);
    let html = server.page("/settings/general").body;
    assert!(
        tips(&html).contains(&"Your name on this page, and how it looks."),
        "{html}"
    );
    assert!(!html.contains("class=\"more\""), "{html}");
}

#[test]
fn the_pages_load_the_script_that_places_a_tooltip_and_opens_it_on_a_tap() {
    let (_s, server) = started(None);
    let html = server.page("/settings/general").body;
    assert!(
        html.contains(&format!("<script src=\"/tip.js?t={}\"", server.token)),
        "{html}"
    );
    let script = server.page("/tip.js");
    assert_eq!(script.code, 200, "{}", script.body);
    // placed inside the window (above where it has no room), opened by a tap, closed by Escape or a tap elsewhere
    for part in ["getBoundingClientRect", "innerHeight", "click", "Escape"] {
        assert!(script.body.contains(part), "no {part}: {}", script.body);
    }
    let style = server.page("/look.css").body + &html;
    assert!(
        style.contains(".swhelp:hover .tip"),
        "the tooltip stays open while the pointer is on it"
    );
    assert!(!html.contains("<summary title=\"What this does\">"));
}
