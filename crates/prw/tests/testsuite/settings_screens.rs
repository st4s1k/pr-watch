//! The controls the old Settings dialog had and /settings lacked (the switch, part 7), end to end: `prw serve` runs as a
//! program in the sandbox. Team presets get their editor (New, New from your config, Edit, Duplicate, Delete or Hide,
//! Restore built-ins), Reference repos show when they were fetched and have Fetch now, Usage shows your plan's numbers
//! and what PR Watch used, and Jira moves list the project's statuses with Read again. Each is a part htmx swaps in.
use crate::common;

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, SystemTime};

use common::chatworld::jira_with_create;
use common::ghworld::{answer, node, world_for};
use common::server::Server;
use common::ticketworld::{check, world_of, T0};
use common::{tag_env, World, PRW};
use serde_json::{json, Value};
use testkit::{FakeJira, Sandbox};

const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "github_host": "github.com", "jira_team": "ORD",
 "repos": [{"repo": "acme/api", "name": "api"}, {"repo": "acme/web", "name": "web", "auto_review": false}],
 "working_hours": {"on": true, "from": "08:30", "to": "16:00"}}"#;
const PRESETS: &str = "/settings/repos/presets";

fn git(folder: &Path, args: &[&str]) {
    let run = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.test"])
        .args(args)
        .current_dir(folder)
        .output()
        .expect("git runs");
    assert!(
        run.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&run.stderr)
    );
}

fn saved(s: &Sandbox) -> Value {
    serde_json::from_str(&fs::read_to_string(s.state().join("presets.json")).unwrap()).unwrap()
}

fn unescaped(text: &str) -> String {
    [
        ("&quot;", "\""),
        ("&#34;", "\""),
        ("&#x27;", "'"),
        ("&#x2f;", "/"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&amp;", "&"),
    ]
    .iter()
    .fold(text.to_string(), |text, (from, to)| text.replace(from, to))
}

/// What the editor holds in the field called `name`: an input's value or a textarea's text.
fn field(html: &str, name: &str) -> String {
    unescaped(&raw_field(html, name))
}

fn raw_field(html: &str, name: &str) -> String {
    let at = html
        .find(&format!("name=\"{name}\""))
        .unwrap_or_else(|| panic!("no field {name}: {html}"));
    let tag = html[at..].split('>').next().unwrap();
    match tag.split("value=\"").nth(1) {
        Some(value) => value.split('"').next().unwrap().to_string(),
        None => html[at..]
            .split_once('>')
            .unwrap()
            .1
            .split("</textarea>")
            .next()
            .unwrap()
            .to_string(),
    }
}

#[test]
fn team_presets_are_made_edited_copied_hidden_and_restored_on_settings() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let install = s.root().join("install");
    fs::create_dir_all(install.join("presets")).unwrap();
    fs::create_dir_all(install.join("dashboard")).unwrap();
    fs::write(install.join("dashboard/index.html"), "<html></html>").unwrap();
    fs::write(
        install.join("presets/default-presets.json"),
        json!({"org": "acme", "host": "github.com", "presets": [{"title": "Core", "jira_team": "CORE", "check_interval": 120,
            "repos": [{"repo": "acme/extra", "name": "extra", "auto_review": true, "evidence": "the team owns it"}]}]})
        .to_string(),
    )
    .unwrap();
    let dir = install.join("dashboard").to_string_lossy().into_owned();
    let server = Server::start(&s, &[("PRW_PAGE_DIR", &dir)]);

    // the section lists the built-in one with the buttons of the editor
    let repos = server.page("/settings/repos").body;
    for needed in ["Core", "New preset", "New from your config", "Duplicate"] {
        assert!(repos.contains(needed), "{needed}: {repos}");
    }
    assert!(
        !repos.contains("/settings/repos/presets/restore"),
        "nothing hidden yet: {repos}"
    );

    // New: a blank editor; saved, it is a preset of yours on disk and in the list
    let blank = server.page(&format!("{PRESETS}?new=blank")).body;
    assert_eq!(field(&blank, "p_title"), "");
    let save = |fields: &[(&str, &str)]| server.form(&format!("{PRESETS}/save"), fields);
    let made = save(&[
        ("p_was", ""),
        ("p_title", "Mine"),
        ("p_host", ""),
        ("p_jira_team", "MINE"),
        ("p_hours_from", "9:00"),
        ("p_hours_to", "17:00"),
        ("p_check_interval", "300"),
        (
            "p_repos",
            "acme/api | api | | | the team owns it\nacme/web | | | off",
        ),
    ]);
    assert_eq!(made.code, 200, "{}", made.body);
    assert!(made.body.contains("Saved Mine"), "{}", made.body);
    let mine = saved(&s)["presets"][0].clone();
    assert_eq!(mine["title"], "Mine");
    assert_eq!(mine["jira_team"], "MINE");
    assert_eq!(mine["hours"], json!({"from": "09:00", "to": "17:00"}));
    assert_eq!(mine["check_interval"], 300);
    assert_eq!(mine["repos"][0]["evidence"], "the team owns it");
    assert_eq!(
        mine["repos"][1]["name"], "web",
        "an empty short name is the repo's own"
    );
    assert_eq!(mine["repos"][1]["auto_review"], false);

    // a wrong one says so under its field, and the editor stays open with what was typed
    let wrong = save(&[
        ("p_was", ""),
        ("p_title", "Odd"),
        ("p_jira_team", ""),
        ("p_check_interval", "5"),
        ("p_repos", "nope"),
    ]);
    assert_eq!(wrong.code, 200, "{}", wrong.body);
    assert_eq!(field(&wrong.body, "p_title"), "Odd");
    assert!(wrong.body.contains("class=\"err\""), "{}", wrong.body);
    assert_eq!(
        saved(&s)["presets"].as_array().unwrap().len(),
        1,
        "nothing saved"
    );

    // Edit: the editor holds what is saved; a change keeps the rest
    let edit = server.page(&format!("{PRESETS}?edit=Mine")).body;
    assert_eq!(field(&edit, "p_jira_team"), "MINE");
    assert_eq!(field(&edit, "p_hours_from"), "09:00");
    assert_eq!(
        field(&edit, "p_repos"),
        "acme/api | api | | | the team owns it\nacme/web | web | | off"
    );
    let base = field(&edit, "p_base");
    let changed = save(&[
        ("p_was", "Mine"),
        ("p_base", &base),
        ("p_title", "Mine"),
        ("p_jira_team", "NEW"),
        ("p_hours_from", "09:00"),
        ("p_hours_to", "17:00"),
        ("p_check_interval", "300"),
        ("p_repos", &field(&edit, "p_repos")),
    ]);
    assert!(changed.body.contains("Saved Mine"), "{}", changed.body);
    assert_eq!(saved(&s)["presets"][0]["jira_team"], "NEW");
    assert_eq!(
        saved(&s)["presets"][0]["repos"].as_array().unwrap().len(),
        2
    );

    // another tab changed it meanwhile: the old base is refused, then Save goes over it
    let stale = save(&[
        ("p_was", "Mine"),
        ("p_base", &base),
        ("p_title", "Mine"),
        ("p_jira_team", "LATE"),
        ("p_check_interval", "300"),
        ("p_repos", "acme/api"),
    ]);
    assert!(
        stale.body.contains("changed in another tab"),
        "{}",
        stale.body
    );
    assert_eq!(
        saved(&s)["presets"][0]["jira_team"],
        "NEW",
        "refused: nothing written"
    );
    let over = save(&[
        ("p_was", "Mine"),
        ("p_base", &field(&stale.body, "p_base")),
        ("p_title", "Mine"),
        ("p_jira_team", "LATE"),
        ("p_check_interval", "300"),
        ("p_repos", "acme/api"),
    ]);
    assert!(over.body.contains("Saved Mine"), "{}", over.body);
    assert_eq!(saved(&s)["presets"][0]["jira_team"], "LATE");

    // Duplicate a built-in one: a new editor titled as a copy; New from your config: your repos, hours and team
    let copy = server.page(&format!("{PRESETS}?copy=Core")).body;
    assert_eq!(field(&copy, "p_title"), "Core copy");
    assert_eq!(field(&copy, "p_was"), "");
    assert!(
        field(&copy, "p_repos").starts_with("acme/extra | extra"),
        "{copy}"
    );
    let config = server.page(&format!("{PRESETS}?new=config")).body;
    assert_eq!(field(&config, "p_jira_team"), "ORD");
    assert_eq!(field(&config, "p_hours_from"), "08:30");
    assert_eq!(
        field(&config, "p_repos"),
        "acme/api | api\nacme/web | web | | off"
    );

    // Delete one of yours; Hide a built-in one, then Restore built-ins
    let gone = server.form(&format!("{PRESETS}/delete"), &[("title", "Mine")]);
    assert!(gone.body.contains("Deleted Mine"), "{}", gone.body);
    assert_eq!(saved(&s)["presets"], json!([]));
    let hidden = server.form(&format!("{PRESETS}/delete"), &[("title", "Core")]);
    assert!(
        hidden.body.contains("Restore built-ins (1)"),
        "{}",
        hidden.body
    );
    assert!(!server
        .page("/settings/repos")
        .body
        .contains("preset\" value=\"Core\""));
    let back = server.form(&format!("{PRESETS}/restore"), &[]);
    assert!(
        back.body.contains("Core") && !back.body.contains("Restore built-ins"),
        "{}",
        back.body
    );
    server.stop();
}

#[test]
fn reference_repos_say_when_they_were_fetched_and_fetch_now_fetches_them() {
    let s = Sandbox::new(PRW);
    let (bare, work) = (s.home().join("ref.git"), s.home().join("arch"));
    git(
        &s.home(),
        &[
            "init",
            "--quiet",
            "--bare",
            "-b",
            "main",
            bare.to_str().unwrap(),
        ],
    );
    git(
        &s.home(),
        &[
            "clone",
            "--quiet",
            bare.to_str().unwrap(),
            work.to_str().unwrap(),
        ],
    );
    fs::write(work.join("adr.md"), "use the queue\n").unwrap();
    git(&work, &["add", "."]);
    git(&work, &["commit", "--quiet", "-m", "adr"]);
    git(&work, &["push", "--quiet", "origin", "HEAD:main"]);
    s.config(
        &json!({"me": "me", "check_interval": 0, "repos": [{"repo": "acme/api", "name": "api"}],
            "reference_repos": [work.to_string_lossy()]})
        .to_string(),
    );
    let server = Server::start(&s, &[]);

    let before = server.page("/settings/repos").body;
    assert!(
        before.contains("arch") && before.contains("not fetched yet"),
        "{before}"
    );
    assert!(before.contains("Fetch now"), "{before}");
    let fetched = server.form("/settings/repos/refs/fetch", &[]);
    assert_eq!(fetched.code, 200, "{}", fetched.body);
    assert!(
        fetched.body.contains("arch") && fetched.body.contains("main at "),
        "{}",
        fetched.body
    );
    assert!(
        !fetched.body.contains("not fetched yet"),
        "{}",
        fetched.body
    );
    assert!(
        server.page("/settings/repos").body.contains("fetched "),
        "kept for the next look"
    );
    server.stop();
}

const USAGE_CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"on": true, "max_lines": 1000, "at_once": {"prs": 1, "mine": 1}}}"#;
/// 37 % of the week (resets Sunday 00:00, so now is half-way), 52 % of the 5-hour window (since 09:00).
const PLAN: &str = r#"{"five_hour": {"utilization": 52, "resets_at": "2026-11-04T14:00:00.000000+00:00"},
    "seven_day": {"utilization": 37, "resets_at": "2026-11-08T00:00:00+00:00"}}"#;
/// 2026-11-04T11:00:00Z, when the logs were last written.
const WRITTEN: u64 = 1_793_790_000;

#[test]
fn usage_shows_your_plans_numbers_and_what_pr_watch_used() {
    let w = World::new(USAGE_CONFIG);
    let pr = node(
        201,
        "ann",
        "Fix a thing",
        json!({"additions": 12, "deletions": 0}),
    );
    w.s.world(
        &json!({"answers": [
            answer(&["api", "user"], &[], "me\n".into()),
            answer(&["api", "repos/acme/orders"], &[], "{\"n\": \"acme/orders\"}".into()),
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "201\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&[(201, pr)]).to_string()),
        ]})
        .to_string(),
    );
    let folder = w.folder("orders-201");
    let started = w.start(
        "a",
        "review",
        &[
            "--repo",
            "orders",
            "--pr",
            "201",
            "--folder",
            folder.to_str().unwrap(),
        ],
    );
    let claude = w.session(started["id"].as_str().unwrap()).unwrap()["claude"]
        .as_str()
        .unwrap()
        .to_string();
    let logs = w.s.home().join(".claude/projects/-work");
    fs::create_dir_all(&logs).unwrap();
    let line = json!({"type": "assistant", "timestamp": "2026-11-04T10:00:00.000Z", "requestId": "r1",
        "message": {"id": "m1", "model": "claude-opus-4", "usage": {"output_tokens": 740}}});
    let log = logs.join(format!("{claude}.jsonl"));
    fs::write(&log, format!("{line}\n{line}\n")).unwrap();
    fs::File::options()
        .write(true)
        .open(&log)
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(WRITTEN))
        .unwrap();

    let fake = FakeJira::start(&[("GET /api/oauth/usage", PLAN)]);
    let address = format!("{}/api/oauth/usage", fake.url);
    let (args, tag_log) = (w.log("yours-args"), w.log("yours"));
    let mut env = tag_env(&args, &tag_log).to_vec();
    env.extend([
        ("PRW_NOW", "2026-11-04T12:00:00Z"),
        ("PRW_PLAN_ADDRESS", address.as_str()),
        ("PRW_PLAN_TOKEN", "token"),
        ("PRW_ZONE_OFFSET_MINUTES", "0"),
    ]);
    let server = Server::start(&w.s, &env);

    // the read is off: two plain lines, and how to turn it on; nothing asks the address
    let page = server.page("/settings/usage").body;
    assert!(
        page.contains("hx-get=\"/settings/usage/numbers?t="),
        "the numbers load by themselves: {page}"
    );
    let off = server.page("/settings/usage/numbers").body;
    assert!(
        off.contains("PR Watch this week on this Mac: 1 pass"),
        "{off}"
    );
    assert!(
        off.contains("Turn on the read to see your plan and this in %."),
        "{off}"
    );
    assert!(fake.seen().is_empty(), "the read is off");

    // on: the share, the plan's own numbers and a row per kind of session
    let cfg = json!({"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
        "auto_review": {"on": true, "max_lines": 1000}, "usage": {"read": true}});
    let saved = server
        .api("POST", "/api/config", &json!({"config": cfg}))
        .json();
    assert_eq!(saved["ok"], true, "{saved}");
    let on = server.page("/settings/usage/numbers").body;
    for needed in [
        "PR Watch: about 37 % of your week on this Mac, 52 % of the window",
        "Your whole week: 37 % used",
        "Reviews",
        "1 pass · Opus",
    ] {
        assert!(on.contains(needed), "{needed}: {on}");
    }
    assert!(!on.contains("Turn on the read"), "{on}");
    // the "Spend less" line leads to the models, as the old app's did (specs/usage-tab.md item 3)
    let link = on
        .split("Model per review ›")
        .next()
        .and_then(|before| before.rsplit("href=\"").next())
        .map(|href| href.trim_end_matches("\">").replace("&amp;", "&"))
        .filter(|href| href.starts_with("/settings/reviews?t="))
        .unwrap_or_else(|| panic!("a link Model per review ›: {on}"));
    let models = server.page(&link).body;
    assert!(
        models.contains("Full review of others&#x27; PRs")
            || models.contains("Full review of others' PRs"),
        "the link lands on the model rows: {models}"
    );
    assert!(
        models.contains("<details class=\"advanced\" id=\"advanced-reviews\" open"),
        "opened: {models}"
    );
    server.stop();
}

#[test]
fn jira_moves_list_the_projects_statuses_and_read_again_asks_jira() {
    let jira: FakeJira =
        jira_with_create(&[common::chatworld::story("API-5121", "Add the void flag")]);
    let w = world_of(&jira, &[("acme/orders", "orders")]);
    check(&w, T0);
    let server = Server::start(&w.s, &[]);

    let tickets = server.page("/settings/tickets").body;
    assert!(
        tickets.contains("hx-get=\"/settings/tickets/statuses?t="),
        "the statuses load by themselves: {tickets}"
    );
    let kept = server.page("/settings/tickets/statuses");
    assert_eq!(kept.code, 200, "{}", kept.body);
    assert!(kept.body.contains("Read again"), "{}", kept.body);
    let again = server.form("/settings/tickets/statuses/read", &[]);
    assert_eq!(again.code, 200, "{}", again.body);
    for status in ["To Do", "In Progress", "Pending", "Closed"] {
        assert!(again.body.contains(status), "{status}: {}", again.body);
    }
    assert!(again.body.contains("project"), "{}", again.body);
    server.stop();
}

#[test]
fn a_read_again_that_fails_says_so_and_the_time_is_the_macs() {
    let mut routes =
        common::jiraworld::base(&[common::chatworld::story("API-5121", "Add the void flag")]);
    // the first read (the check's) gets the list, each later one is refused
    routes.push((
        "GET /rest/api/3/project/api/statuses".into(),
        "500 {}".into(),
    ));
    let jira = common::jiraworld::start(&routes);
    let w = world_of(&jira, &[("acme/orders", "orders")]);
    check(&w, T0);
    let server = Server::start(&w.s, &[("PRW_NOW", T0), ("PRW_ZONE_OFFSET_MINUTES", "120")]);

    let kept = server.page("/settings/tickets/statuses").body;
    assert!(
        kept.contains("at 11:00"),
        "09:00 UTC is 11:00 on this Mac: {kept}"
    );
    assert!(!kept.contains("The read from Jira failed"), "{kept}");
    let again = server.form("/settings/tickets/statuses/read", &[]).body;
    assert!(
        again.contains("The read from Jira failed: HTTP 500. The lists keep the last read."),
        "the failed read is said: {again}"
    );
    assert!(
        again.contains("Pending") && again.contains("at 11:00"),
        "the last list and its time stay: {again}"
    );
    server.stop();
}
