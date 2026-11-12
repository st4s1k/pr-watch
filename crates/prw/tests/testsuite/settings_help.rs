//! The help of Settings: a section's grey line sits behind a "?" after its name, with its More link at the tooltip's
//! end; a field's help is one dim line under it, with a More that opens the rest of its docs in place (the maintainer,
//! 2026-11-08). The page loads the one script that places a tooltip. Looks: `settingsframe.css`. `prw serve` runs as a
//! program in a sandbox with the fake gh.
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

/// The part of the page from the field named `name` to the next field.
fn field_of<'a>(html: &'a str, name: &str) -> &'a str {
    let from = html
        .find(&format!("data-name=\"{name}\""))
        .unwrap_or_else(|| panic!("no field {name}: {html}"));
    let rest = &html[from..];
    rest.split("<div class=\"field").next().unwrap()
}

#[test]
fn every_field_shows_its_help_as_a_line_under_it_and_no_question_mark() {
    let (_s, server) = started(Some("github.example/acme/pr-watch"));
    for (key, _) in SECTIONS {
        let html = server.page(&format!("/settings/{key}")).body;
        let form = html.split("<form id=\"form-").nth(1).unwrap_or("");
        let form = form.split("</form>").next().unwrap();
        // the "?" stays only on the heading, and on the instructions' "What these may never do"
        let left = usize::from(key == "claude");
        assert!(
            form.contains("class=\"fhelp\"") && form.matches("class=\"swhelp\"").count() == left,
            "{key}: a field's help is a line, never a ?: {form}"
        );
    }
    let checking = server.page("/settings/checking").body;
    let every = field_of(&checking, "Check PRs every");
    assert!(
        every.contains("<div class=\"fhelp\">How often PR Watch looks at GitHub for new PR events. Manual: only when you press Check now. <button"),
        "{every}"
    );
    assert!(
        every
            .split("class=\"fhelp-rest\"")
            .nth(1)
            .is_some_and(|rest| rest.contains("checks never overlap")),
        "{every}"
    );
    let hours = field_of(&checking, "Working hours");
    assert!(
        hours
            .split("class=\"fhelp-rest\"")
            .nth(1)
            .is_some_and(|rest| rest.contains("across midnight")),
        "{hours}"
    );
    // the docs' markdown reads as HTML: a heading that ends in (…) names its field, and *italics* are not stars
    let reviews = server.page("/settings/reviews").body;
    assert!(
        field_of(&reviews, "Auto review up to (lines)").contains("class=\"linkbtn more\""),
        "{reviews}"
    );
    // a switch says what Off does, on its line and behind More
    let background = field_of(&reviews, "Review in the background");
    assert!(
        background.contains("Off: only Review now starts one.")
            && background
                .split("class=\"fhelp-rest\"")
                .nth(1)
                .is_some_and(|rest| rest.contains("Review now still starts one")),
        "{background}"
    );
    let automation = server.page("/settings/automation").body;
    let reply = field_of(&automation, "Post every reply");
    assert!(
        reply.contains("<i>&quot;waits for lena to read your reply&quot;</i>")
            && !reply.contains("*&quot;"),
        "{reply}"
    );
    // a field the docs do not name has its line and no More
    let repos = server.page("/settings/repos").body;
    let effective = field_of(&repos, "Effective settings");
    assert!(
        effective.contains("class=\"fhelp\"") && !effective.contains("class=\"linkbtn more\""),
        "{effective}"
    );
}

#[test]
fn more_opens_the_rest_of_a_fields_help_in_place() {
    let (_s, server) = started(Some("github.example/acme/pr-watch"));
    let script = r#"
  const field = document.querySelector('.field[data-name="Check PRs every"]');
  const more = field.querySelector('.fhelp .more'), rest = document.getElementById(more.getAttribute('aria-controls'));
  const out = {before: [rest.hidden, more.getAttribute('aria-expanded')]};
  more.click();
  out.open = [rest.hidden, more.getAttribute('aria-expanded'), rest.textContent];
  more.click();
  out.closed = [rest.hidden, more.getAttribute('aria-expanded')];
  return out;"#;
    let Some(got) = common::browser::run(&server, "/settings/checking", script) else {
        return;
    };
    assert_eq!(got["before"], json!([true, "false"]), "{got}");
    assert_eq!(
        (&got["open"][0], &got["open"][1]),
        (&json!(false), &json!("true")),
        "{got}"
    );
    assert!(
        got["open"][2].as_str().unwrap().contains("never overlap"),
        "{got}"
    );
    assert_eq!(got["closed"], json!([true, "false"]), "{got}");
}

#[test]
fn without_a_known_place_the_tooltip_has_its_words_and_no_dead_more_link() {
    let (_s, server) = started(None);
    let html = server.page("/settings/general").body;
    assert!(
        tips(&html).contains(
            &"Your dashboard's name, how PR Watch looks, and how long merged PRs and logs stay."
        ),
        "{html}"
    );
    assert!(!html.contains("<a class=\"more\""), "{html}");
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
