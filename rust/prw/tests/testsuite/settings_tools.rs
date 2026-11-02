//! Settings' tools (part 5 of the first run, Settings and install), end to end: `prw` runs as a program in the sandbox
//! with the fake gh. Rules as rows (saved as config.json keeps them, checked as you type), the Effective settings grid,
//! Team presets, Start in my session, the Uninstall button, and the fold a link or the tour opens.
use crate::common;

use std::fs;

use common::server::{Reply, Server};
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

const FORM: (&str, &str) = ("Content-Type", "application/x-www-form-urlencoded");
const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}, {"repo": "acme/web", "name": "web"}],
 "groups": {"mobile": ["bo", "bea"]},
 "rules": [{"repo": "web", "review_level": "none"}, {"group": "mobile", "review_level": "full", "auto_approve": true}, {"author": "bo", "review_level": "comments"}]}"#;

/// gh reads the watched repos and the one a preset adds.
fn world(s: &Sandbox) {
    let repo = |name: &str| json!({"args": ["api", format!("repos/acme/{name}")], "stdout": "{\"n\": \"x\"}"});
    s.world(
        &json!({"answers": [
            {"args": ["api", "user"], "stdout": "me\n"},
            repo("api"), repo("web"), repo("extra"),
        ]})
        .to_string(),
    );
}

fn started() -> (Sandbox, Server) {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    world(&s);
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

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'_' | b'-' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// A post as htmx sends a form: from the page's own origin, with the fields as pairs.
fn post(server: &Server, path: &str, fields: &[(&str, &str)]) -> Reply {
    let origin = format!("http://127.0.0.1:{}", server.port);
    let path = format!("{path}?t={}", server.token);
    let body: Vec<String> = fields
        .iter()
        .map(|(k, v)| format!("{}={}", encode(k), encode(v)))
        .collect();
    let headers = [("Origin", origin.as_str()), ("HX-Request", "true"), FORM];
    server.ask("POST", &path, &headers, &body.join("&"))
}

fn config(s: &Sandbox) -> Value {
    serde_json::from_str(&fs::read_to_string(s.state().join("config.json")).unwrap()).unwrap()
}

/// What each element called `name` holds, in page order: an input's value or a select's chosen option.
fn held(html: &str, name: &str) -> Vec<String> {
    let mark = format!("name=\"{name}\"");
    html.split(&mark)
        .skip(1)
        .map(|after| {
            let tag = after.split('>').next().unwrap();
            if let Some(value) = tag.split("value=\"").nth(1) {
                return value.split('"').next().unwrap().to_string();
            }
            let options = after.split("</select>").next().unwrap();
            options
                .split("<option value=\"")
                .skip(1)
                .find(|option| option.split('>').next().unwrap().contains(" selected"))
                .map_or(String::new(), |option| {
                    option.split('"').next().unwrap().to_string()
                })
        })
        .collect()
}

/// The rows of a rules form as the page posts them, one row's fields after another.
fn rows(rows: &[[&'static str; 6]]) -> Vec<(&'static str, &'static str)> {
    let names = [
        "rules.repo",
        "rules.who",
        "rules.review_level",
        "rules.auto_approve",
        "rules.suggest_conflicts",
        "rules.investigate_checks",
    ];
    rows.iter()
        .flat_map(|row| {
            std::iter::once(("rules.new", "0"))
                .chain(names.iter().copied().zip(row.iter().copied()))
        })
        .collect()
}

/// The cells of the grid, one row per repo: {repo: [cell texts across]}.
fn grid(html: &str) -> Vec<(String, Vec<String>)> {
    let table = html.split("<table class=\"eg\"").nth(1).expect("the grid");
    table
        .split("<tr>")
        .skip(2)
        .map(|row| {
            let mut cells = row.split("</th>");
            let repo = cells
                .next()
                .unwrap()
                .rsplit('>')
                .next()
                .unwrap()
                .to_string();
            let texts = row
                .split("<td")
                .skip(1)
                .map(|cell| {
                    let text = cell.split("</td>").next().unwrap();
                    text.rsplit('>').next().unwrap().trim().to_string()
                })
                .collect();
            (repo, texts)
        })
        .collect()
}

#[test]
fn rules_are_rows_saved_as_config_json_keeps_them_and_the_grid_says_what_each_pr_gets() {
    let (s, server) = started();
    let reply = page(&server, "/settings/repos");
    assert_eq!(reply.code, 200, "{}", reply.body);
    let html = &reply.body;

    // the most specific on top: a login's rule, a group's, then the repo's
    assert_eq!(held(html, "rules.who"), vec!["bo", "mobile", "", ""]);
    assert_eq!(held(html, "rules.repo"), vec!["", "", "web", ""]);
    assert_eq!(
        held(html, "rules.review_level"),
        vec!["comments", "full", "none", ""]
    );
    assert_eq!(
        held(html, "rules.auto_approve"),
        vec!["", "on", "", ""],
        "the blank row to add is last"
    );
    assert!(
        html.contains("Repo + author") && html.contains("Authors") && html.contains("Each repo")
    );
    assert!(
        !html.contains("id=\"save-repos\""),
        "no Save before a change"
    );

    // the grid: repos down, authors across, each cell the answer that won
    let cells = grid(html);
    assert_eq!(
        cells,
        vec![
            (
                "api".to_string(),
                vec![
                    "Full review".into(),
                    "Comments only".into(),
                    "Comments only".into()
                ]
            ),
            (
                "web".to_string(),
                vec![
                    "Full review".into(),
                    "Comments only".into(),
                    "Not reviewed".into()
                ]
            ),
        ],
        "{html}"
    );
    assert!(
        html.contains("decided by: PRs by bo get Comments only"),
        "a cell names the rule that decided it"
    );
    for column in ["mobile", "bo", "anyone else"] {
        assert!(html.contains(&format!("<th>{column}")), "{column}");
    }

    // as listed in the page, nothing changed: the same rows are no change
    let mut same = rows(&[
        ["", "bo", "comments", "", "", ""],
        ["", "mobile", "full", "on", "", ""],
        ["web", "", "none", "", "", ""],
    ]);
    same.push(("find", ""));
    let unchanged = post(&server, "/settings/repos/check", &same);
    assert_eq!(unchanged.code, 200, "{}", unchanged.body);
    assert!(
        !unchanged.body.contains("id=\"save-repos\""),
        "{}",
        unchanged.body
    );

    // a rule on a repo nobody watches never applies, and the check says so under its row
    let mut edited = rows(&[
        ["", "bo", "comments", "", "", ""],
        ["", "mobile", "full", "on", "", ""],
        ["web", "", "none", "", "", ""],
        ["ghost", "", "full", "", "", ""],
    ]);
    edited.push(("find", ""));
    let checked = post(&server, "/settings/repos/check", &edited);
    assert!(
        checked.body.contains("id=\"save-repos\""),
        "{}",
        checked.body
    );
    assert!(
        checked
            .body
            .contains("Never applies: ghost is not watched."),
        "{}",
        checked.body
    );
    assert!(
        checked.body.contains("id=\"effective-grid\""),
        "{}",
        checked.body
    );

    // Save writes them as config.json keeps them: lowest first, a group as group, a login as author
    let saved = post(&server, "/settings/repos/save", &edited);
    assert_eq!(saved.code, 200, "{}", saved.body);
    let rules = config(&s)["rules"].clone();
    assert_eq!(
        rules,
        json!([
            {"repo": "ghost", "review_level": "full"},
            {"repo": "web", "review_level": "none"},
            {"group": "mobile", "review_level": "full", "auto_approve": true},
            {"author": "bo", "review_level": "comments"},
        ])
    );

    // a row with no repo, no author and no group is refused, and nothing is written
    let mut blank = rows(&[["", "", "full", "", "", ""]]);
    blank.push(("find", ""));
    let refused = post(&server, "/settings/repos/save", &blank);
    assert!(
        refused.body.contains("pick a repo, a login or a group"),
        "{}",
        refused.body
    );
    assert_eq!(config(&s)["rules"], rules);
    server.stop();
}

#[test]
fn a_team_preset_adds_its_repos_and_start_in_my_session_picks_a_skill() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    world(&s);
    let install = s.root().join("install");
    fs::create_dir_all(install.join("presets")).unwrap();
    fs::create_dir_all(install.join("dashboard")).unwrap();
    fs::write(install.join("dashboard/index.html"), "<html></html>").unwrap();
    fs::write(
        install.join("presets/default-presets.json"),
        json!({"org": "acme", "host": "github.com", "presets": [{"title": "Core", "jira_team": "CORE", "repos": [{"repo": "acme/extra", "name": "extra", "blocker": true, "auto_review": true, "evidence": "the team owns it"}], "check_interval": 120}]}).to_string(),
    )
    .unwrap();
    let skills = s.home().join(".claude/skills/my-style");
    fs::create_dir_all(&skills).unwrap();
    fs::write(skills.join("SKILL.md"), "---\nname: my-style\n---\n").unwrap();
    let dir = install.join("dashboard").to_string_lossy().into_owned();
    let server = Server::start(&s, &[("PRW_PAGE_DIR", &dir)]);

    let repos = page(&server, "/settings/repos").body;
    assert!(repos.contains("Core"), "the preset is listed: {repos}");
    assert!(
        repos.contains("hx-post=\"/settings/repos/preset?t="),
        "{repos}"
    );
    let used = post(&server, "/settings/repos/preset", &[("preset", "Core")]);
    assert_eq!(used.code, 200, "{}", used.body);
    let saved = config(&s);
    let names: Vec<&str> = saved["repos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["repo"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        vec!["acme/api", "acme/web", "acme/extra"],
        "it adds, never removes: {}",
        used.body
    );
    assert_eq!(saved["check_interval"], 120, "its interval too");
    assert!(used.body.contains("Core"), "{}", used.body);

    // with an unsaved change in the form a preset waits: nothing is written
    let held = post(
        &server,
        "/settings/repos/preset",
        &[("preset", "Core"), ("repos", "acme/api\nacme/other")],
    );
    assert!(
        held.body.contains("Save your changes first"),
        "{}",
        held.body
    );

    // Start in my session: the skills installed, None, and a pick kept at once
    let tickets = page(&server, "/settings/tickets").body;
    assert!(tickets.contains("Start in my session"), "{tickets}");
    assert!(tickets.contains("<option value=\"my-style\""), "{tickets}");
    let picked = post(&server, "/settings/tickets/mine", &[("skill", "my-style")]);
    assert_eq!(picked.code, 200, "{}", picked.body);
    let kept: Value = serde_json::from_str(
        &fs::read_to_string(s.state().join("instructions/mine.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(kept["skill"], "my-style");
    assert!(page(&server, "/settings/tickets")
        .body
        .contains("<option value=\"my-style\" selected>"));
    let refused = post(
        &server,
        "/settings/tickets/mine",
        &[("skill", "no-such-skill")],
    );
    assert!(
        refused
            .body
            .contains("No installed skill named no-such-skill"),
        "{}",
        refused.body
    );
    server.stop();
}

#[test]
fn the_uninstall_button_keeps_your_settings_and_a_link_or_the_tour_opens_a_fold() {
    let (s, server) = started();
    let general = page(&server, "/settings/general").body;
    assert!(
        general.contains("hx-post=\"/settings/uninstall?t="),
        "{general}"
    );
    assert!(general.contains("Keep my settings"), "{general}");
    assert!(
        general.contains("/settings/page.js"),
        "the island is linked: {general}"
    );
    let script = page(&server, "/settings/page.js");
    assert_eq!(script.code, 200);
    for word in ["prwatchReveal", "hashchange", "rr-grip"] {
        assert!(script.body.contains(word), "{word}");
    }
    assert!(!script.body.contains("localStorage"));
    // a setting under Advanced has the id a link names
    let reviews = page(&server, "/settings/reviews").body;
    assert!(
        reviews.contains("id=\"goes-first-after-waiting\""),
        "{reviews}"
    );

    let done = post(
        &server,
        "/settings/uninstall",
        &[("keep", "0"), ("keep", "1")],
    );
    assert_eq!(done.code, 200, "{}", done.body);
    assert!(done.body.contains("waiting-PRs hook"), "{}", done.body);
    assert!(
        done.body.contains("Nothing of PR Watch is left running."),
        "{}",
        done.body
    );
    assert!(
        s.state().join("config.json").exists(),
        "Keep my settings keeps config.json"
    );
    let mut server = server;
    server
        .child
        .wait()
        .expect("prw serve quits after an uninstall");
}
