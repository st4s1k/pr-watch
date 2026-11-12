//! Settings in prw, part 1, end to end: `prw` run as a program in the sandbox with the fake gh. GET /api/config gives
//! the saved values with their defaults and rules; a save with an unreadable repo is refused with the field's error and
//! writes nothing; a good save writes config.json and config.json.bak; Undo shows what changes back and Rollback
//! restores it; a preset preview writes nothing; the switch words change config.json; `prw config` prints its values;
//! `prw rules` prints the permission rules and "Add them for me" keeps a backup; a reference repo is fetched and read at
//! origin's main; and a save of a risky key from the phone is refused.
use crate::common;

use std::fs;
use std::path::Path;
use std::process::Command;

use common::server::{request, Server};
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

const CONFIG: &str =
    r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 90}"#;

fn world(s: &Sandbox) {
    s.world(
        &json!({"answers": [
            {"args": ["api", "user"], "stdout": "me\n"},
            {"args": ["api", "repos/acme/orders"], "stdout": "{\"n\": \"acme/orders\"}"},
            {"args": ["api", "repos/acme/billing"], "stdout": "{\"n\": \"acme/billing\"}"},
            {"args": ["pr", "view", "167"], "stdout": "{\"state\": \"OPEN\", \"author\": {\"login\": \"me\"}}"},
        ]})
        .to_string(),
    );
}

fn config_file(s: &Sandbox) -> String {
    fs::read_to_string(s.state().join("config.json")).unwrap()
}

fn saved(s: &Sandbox) -> Value {
    serde_json::from_str(&config_file(s)).unwrap()
}

fn orders(extra: Value) -> Value {
    let mut form = json!({"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]});
    for (key, value) in extra.as_object().unwrap() {
        form[key] = value.clone();
    }
    form
}

fn save(server: &Server, config: &Value, check: bool) -> Value {
    server
        .api(
            "POST",
            "/api/config",
            &json!({"config": config, "check": check}),
        )
        .json()
}

fn git(dir: &Path, args: &[&str]) {
    let run = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.test"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&run.stderr)
    );
}

/// The output of a git call in `dir`, without its last newline.
fn git_out(dir: &Path, args: &[&str]) -> String {
    let run = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(run.status.success(), "git {args:?}");
    String::from_utf8_lossy(&run.stdout).trim().to_string()
}

#[test]
fn settings_are_read_checked_saved_undone_and_switched() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    world(&s);
    let server = Server::start(&s, &[]);

    // GET /api/config: as saved, the defaults it leaves out, the rules, what is wrong now
    let read = server.api("GET", "/api/config", &json!({})).json();
    assert_eq!(read["config"]["me"], "me");
    assert_eq!(read["config"]["check_interval"], 90);
    assert_eq!(read["defaults"]["check_interval"], 60);
    assert_eq!(read["defaults"]["title"], "PR watch");
    assert_eq!(read["rules"]["check_interval"]["least"], 30);
    assert_eq!(
        read["rules"]["github_host"]["rule"],
        "a host name, e.g. github.com"
    );
    assert!(read["rowRules"]["repo"]["match"].is_string());
    assert_eq!(read["errors"], json!({}));
    assert_eq!(read["hasBackup"], false);
    assert!(read["path"].as_str().unwrap().ends_with("config.json"));
    assert!(read["permissionRules"][0]
        .as_str()
        .unwrap()
        .contains("Bash("));

    // a field that breaks its rule, and a repo gh cannot read: refused, nothing written
    let before = config_file(&s);
    let bad = save(&server, &orders(json!({"check_interval": 5})), false);
    assert_eq!(bad["ok"], false);
    assert_eq!(
        bad["errors"]["check_interval"],
        "at least half a minute, or Manual"
    );
    let missing = json!({"me": "me", "repos": [{"repo": "acme/missing", "name": "missing"}]});
    let refused = save(&server, &missing, false);
    assert_eq!(refused["ok"], false);
    assert!(
        refused["errors"]["repos.0"]
            .as_str()
            .unwrap()
            .starts_with("not readable with gh"),
        "{refused}"
    );
    assert_eq!(config_file(&s), before, "a refused save writes nothing");
    assert!(!s.state().join("config.json.bak").exists());

    // check=true stops after the checks
    let checked = save(&server, &orders(json!({"check_interval": 200})), true);
    assert_eq!(checked["ok"], true);
    assert_eq!(config_file(&s), before);

    // a good save: the file and its backup; a field left out takes its default
    let good = save(
        &server,
        &orders(json!({"check_interval": 120, "title": ""})),
        false,
    );
    assert_eq!(good["ok"], true, "{good}");
    assert_eq!(saved(&s)["check_interval"], 120);
    assert_eq!(saved(&s)["title"], "PR watch");
    let backup: Value =
        serde_json::from_str(&fs::read_to_string(s.state().join("config.json.bak")).unwrap())
            .unwrap();
    assert_eq!(backup["check_interval"], 90);

    // Undo shows what changes back, and Rollback restores it
    let undo = server.api("GET", "/api/config/undo", &json!({})).json();
    let rows = undo["changes"].as_array().unwrap();
    let row = rows
        .iter()
        .find(|row| row["key"] == "check_interval")
        .expect("check_interval");
    assert_eq!(
        (row["now"].clone(), row["back"].clone()),
        (json!(120), json!(90))
    );
    let stale = server.api("POST", "/api/config/rollback", &json!({"mark": "stale"}));
    assert_eq!(
        stale.json()["ok"],
        false,
        "a changed file refuses the rollback"
    );
    let back = server.api(
        "POST",
        "/api/config/rollback",
        &json!({"mark": undo["mark"]}),
    );
    assert_eq!(back.json()["ok"], true, "{}", back.body);
    assert_eq!(saved(&s)["check_interval"], 90);

    // presets: yours are kept in presets.json, a preview writes nothing
    let preset = json!({"title": "Billing", "host": "github.com", "jira_team": "",
        "repos": [{"repo": "acme/billing", "name": "billing", "auto_review": true, "evidence": ""}]});
    let made = server
        .api(
            "POST",
            "/api/presets/save",
            &json!({"title": "", "preset": preset}),
        )
        .json();
    assert_eq!(made["ok"], true, "{made}");
    assert!(s.state().join("presets.json").is_file());
    let listed = server.api("GET", "/api/presets", &json!({})).json();
    assert!(listed["presets"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["title"] == "Billing" && p["builtIn"] == false));
    let (file, kept) = (
        config_file(&s),
        fs::read_to_string(s.state().join("presets.json")).unwrap(),
    );
    let shown = server
        .api("POST", "/api/presets/preview", &json!({"title": "Billing"}))
        .json();
    assert_eq!(shown["ok"], true, "{shown}");
    assert_eq!(shown["changes"]["added"][0]["name"], "billing");
    assert_eq!(config_file(&s), file, "a preview writes nothing");
    assert_eq!(
        fs::read_to_string(s.state().join("presets.json")).unwrap(),
        kept
    );
    let hid = server
        .api("POST", "/api/presets/delete", &json!({"title": "Billing"}))
        .json();
    assert_eq!(hid["ok"], true);
    assert!(hid["presets"]
        .as_array()
        .unwrap()
        .iter()
        .all(|p| p["title"] != "Billing"));

    // the switch words change config.json and /api/config shows it
    assert_eq!(s.prw(&["auto-fix-off"]).code, 0);
    assert_eq!(saved(&s)["auto_fix"]["on"], false);
    let shown = server.api("GET", "/api/config", &json!({})).json();
    assert_eq!(shown["config"]["auto_fix"]["on"], false);
    assert!(s.prw(&["auto-review-off", "orders"]).out.contains("orders"));
    assert_eq!(saved(&s)["repos"][0]["auto_review"], false);
    assert_eq!(s.prw(&["auto-review-on", "orders"]).code, 0);
    assert!(saved(&s)["repos"][0].get("auto_review").is_none());
    assert_eq!(s.prw(&["auto-review-on", "nowhere"]).code, 1);
    assert_eq!(s.prw(&["ticket-plan-on"]).code, 0);
    assert_eq!(saved(&s)["tickets"]["auto_plan"], true);
    assert_eq!(s.prw(&["auto-review-hours", "08:30", "17:00"]).code, 0);
    assert_eq!(
        saved(&s)["working_hours"],
        json!({"on": true, "from": "08:30", "to": "17:00"})
    );
    let page = server
        .api(
            "POST",
            "/api/action",
            &json!({"action": "interval", "seconds": 300}),
        )
        .json();
    assert_eq!(page["ok"], true, "{page}");
    assert_eq!(saved(&s)["check_interval"], 300);
    let page = server
        .api(
            "POST",
            "/api/action",
            &json!({"action": "repo-auto-review-off", "repo": "orders"}),
        )
        .json();
    assert_eq!(page["ok"], true, "{page}");
    assert_eq!(saved(&s)["repos"][0]["auto_review"], false);
    let page = server
        .api(
            "POST",
            "/api/action",
            &json!({"action": "whats-new", "on": false}),
        )
        .json();
    assert_eq!(page["ok"], true);
    assert_eq!(saved(&s)["update_show_whats_new"], false);
    let one = s.prw(&["switches", "orders", "167", "--json"]).json();
    assert_eq!(one["auto_fix"]["on"], false);
    assert_eq!(one["auto_merge"]["on"], false);

    // `prw config`
    assert_eq!(s.prw(&["config", "me"]).out, "me\n");
    assert_eq!(s.prw(&["config", "services"]).out, "orders\n");
    assert_eq!(
        s.prw(&["config", "state_dir"]).out.trim(),
        s.state().to_string_lossy()
    );
    assert_eq!(s.prw(&["config", "nonsense"]).code, 1);

    // the permission rules, and "Add them for me" with a backup first
    let rules = s.prw(&["rules"]);
    assert!(
        rules.out.contains("Bash(") && rules.out.contains(":*)"),
        "{}",
        rules.out
    );
    let claude = s.home().join(".claude");
    fs::create_dir_all(&claude).unwrap();
    fs::write(
        claude.join("settings.json"),
        r#"{"permissions": {"allow": ["Bash(ls:*)"]}, "model": "x"}"#,
    )
    .unwrap();
    let added = server.api("POST", "/api/setup/rules", &json!({})).json();
    assert_eq!(added["ok"], true, "{added}");
    let now: Value =
        serde_json::from_str(&fs::read_to_string(claude.join("settings.json")).unwrap()).unwrap();
    assert_eq!(now["model"], "x");
    assert!(now["permissions"]["allow"].as_array().unwrap().len() > 1);
    let backups: Vec<_> = fs::read_dir(s.state().join("backups")).unwrap().collect();
    assert_eq!(backups.len(), 1, "the old file is kept first");
    let again = server.api("POST", "/api/setup/rules", &json!({})).json();
    assert_eq!(again["status"], "present");

    // reference repos: fetched into a cache, read at origin's main
    let bare = s.home().join("ref.git");
    let work = s.home().join("arch");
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
    fs::create_dir_all(work.join("docs")).unwrap();
    fs::write(work.join("docs/adr.md"), "use the queue\n").unwrap();
    git(&work, &["add", "."]);
    git(&work, &["commit", "--quiet", "-m", "adr"]);
    git(&work, &["push", "--quiet", "origin", "HEAD:main"]);
    // a second file in a second commit: a path after `--` keeps `grep` and `diff` to it
    let first = git_out(&work, &["rev-parse", "HEAD"]);
    fs::create_dir_all(work.join("src")).unwrap();
    fs::write(work.join("src/other.md"), "the queue in src\n").unwrap();
    git(&work, &["add", "."]);
    git(&work, &["commit", "--quiet", "-m", "other"]);
    git(&work, &["push", "--quiet", "origin", "HEAD:main"]);
    let mut config = saved(&s);
    config["reference_repos"] = json!([work.to_string_lossy()]);
    fs::write(s.state().join("config.json"), config.to_string()).unwrap();
    assert!(s
        .prw(&["read", "refs", "status"])
        .out
        .contains("not fetched yet"));
    let listed = server.api("GET", "/api/refs", &json!({})).json();
    assert_eq!(listed["repos"][0]["name"], "arch");
    let fetched = server.api("POST", "/api/refs/fetch", &json!({})).json();
    assert_eq!(fetched["ok"], true, "{fetched}");
    assert!(s
        .prw(&["read", "refs", "sync"])
        .out
        .starts_with("arch: main at "));
    assert_eq!(
        s.prw(&["read", "refs", "ls", "arch", "docs"]).out,
        "adr.md\n"
    );
    assert_eq!(
        s.prw(&["read", "refs", "show", "arch", "docs/adr.md"]).out,
        "use the queue\n"
    );
    let everywhere = s.prw(&["read", "refs", "grep", "queue", "arch"]).out;
    assert!(
        everywhere.contains("arch:docs/adr.md:1:use the queue"),
        "{everywhere}"
    );
    assert!(everywhere.contains("src/other.md"), "{everywhere}");
    let docs = s
        .prw(&["read", "refs", "grep", "queue", "arch", "--", "docs"])
        .out;
    assert!(
        docs.contains("docs/adr.md") && !docs.contains("src/other.md"),
        "{docs}"
    );
    let src = s
        .prw(&["read", "refs", "grep", "queue", "arch", "--", "src"])
        .out;
    assert!(
        src.contains("src/other.md") && !src.contains("docs/adr.md"),
        "{src}"
    );
    let changed = s.prw(&["read", "refs", "diff", "arch", &first]).out;
    assert!(changed.contains("src/other.md"), "{changed}");
    let nothing = s.prw(&["read", "refs", "diff", "arch", &first, "--", "docs"]);
    assert_eq!(
        (nothing.code, nothing.out.trim()),
        (0, ""),
        "{}",
        nothing.out
    );
    let only = s
        .prw(&["read", "refs", "diff", "arch", &first, "--", "src"])
        .out;
    assert!(only.contains("the queue in src"), "{only}");
    assert!(
        s.prw(&["read", "refs", "permalink", "arch", "docs/adr.md", "1"])
            .code
            <= 1
    );
    server.stop();

    // a save of a risky key from the phone is refused; another key goes through
    let network = s.state().join("network.json");
    fs::write(
        &network,
        r#"{"ip": "::1", "cidr": "::1/128", "kind": "Wi-Fi", "local_name": ""}"#,
    )
    .unwrap();
    let net = network.to_string_lossy().into_owned();
    let env = [
        ("PRW_NETWORK", net.as_str()),
        ("PRW_PHONE_CLIENTS", "::1/128"),
        ("PRW_PHONE_EVERY", "0.2"),
    ];
    let server = Server::start(&s, &env);
    assert_eq!(
        server.api("POST", "/api/phone", &json!({"on": true})).code,
        200
    );
    let to = format!("[::1]:{}", server.port);
    let origin = format!("http://{to}");
    let phone = |config: &Value| {
        let body = json!({"config": config, "check": true}).to_string();
        let path = format!("/api/config?t={}", server.token);
        request(&to, &to, "POST", &path, &[("Origin", &origin)], &body).json()
    };
    let mut risky = saved(&s);
    risky["label"] = json!("local.other");
    let refused = phone(&risky);
    assert_eq!(refused["ok"], false, "{refused}");
    assert_eq!(refused["errors"]["label"], "change this on the Mac itself");
    let mut fine = saved(&s);
    fine["check_interval"] = json!(600);
    assert_eq!(phone(&fine)["ok"], true);
    server.stop();
}

#[test]
fn save_refuses_a_folder_inside_a_repo_and_takes_a_plain_folder() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    world(&s);
    let server = Server::start(&s, &[]);
    let repo = s.home().join("handbook");
    fs::create_dir_all(repo.join("guides")).unwrap();
    git(&repo, &["init", "--quiet", "-b", "main"]);
    let inside = repo.join("guides");
    let refused = save(
        &server,
        &orders(json!({"reference_repos": [inside.to_string_lossy()]})),
        true,
    );
    let said = refused["errors"]["reference_repos"]
        .as_str()
        .unwrap_or_default();
    assert!(
        said.contains("not the top of a git repository (it is guides inside one)"),
        "{refused}"
    );

    // a folder with no git saves, and syncs as a docs folder
    let plain = s.home().join("team-notes");
    fs::create_dir_all(&plain).unwrap();
    fs::write(plain.join("onboarding.md"), "start here\n").unwrap();
    let taken = save(
        &server,
        &orders(json!({"reference_repos": [plain.to_string_lossy()]})),
        false,
    );
    assert_eq!(taken["errors"]["reference_repos"], Value::Null, "{taken}");
    assert_eq!(s.prw(&["read", "refs", "sync"]).code, 0);
    let record: Value =
        serde_json::from_str(&fs::read_to_string(s.state().join("refs.json")).unwrap()).unwrap();
    let one = record.as_object().unwrap().values().next().unwrap();
    assert_eq!(one["kind"], "docs", "{record}");
    assert_eq!(one["error"], Value::Null, "{record}");
    server.stop();
}

/// What a repo's row says when its read got no answer.
const UNCHECKED: &str = "not checked, GitHub does not answer";

#[test]
fn a_save_goes_through_while_github_does_not_answer() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    s.world(
        &json!({"answers": [
            {"args": [], "stderr": "error connecting to github.example.com", "code": 1},
        ]})
        .to_string(),
    );
    let server = Server::start(&s, &[]);

    let done = save(&server, &orders(json!({"check_interval": 200})), false);
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(done["errors"], json!({}));
    assert_eq!(done["notes"]["repos.0"], UNCHECKED);
    assert_eq!(done["notes"]["github.com"], "GitHub does not answer");
    assert_eq!(saved(&s)["check_interval"], 200);
}

#[test]
fn a_save_is_refused_when_gh_is_not_logged_in() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    s.world(
        &json!({"answers": [
            {"args": ["api", "user"], "stderr": "gh: Bad credentials (HTTP 401)", "code": 1},
            {"args": ["api", "repos/acme/orders"], "stdout": "{\"n\": \"acme/orders\"}"},
        ]})
        .to_string(),
    );
    let server = Server::start(&s, &[]);
    let before = config_file(&s);

    let refused = save(&server, &orders(json!({"check_interval": 200})), false);
    assert_eq!(refused["ok"], false, "{refused}");
    assert!(
        refused["errors"]["me"]
            .as_str()
            .unwrap()
            .starts_with("gh is not logged in to github.com"),
        "{refused}"
    );
    assert_eq!(config_file(&s), before, "a refused save writes nothing");
}

#[test]
fn a_repo_that_answers_no_refuses_while_another_gets_no_answer() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    s.world(
        &json!({"answers": [
            {"args": ["api", "user"], "stdout": "me\n"},
            {"args": ["api", "repos/acme/orders"], "stderr": "error connecting to github.example.com", "code": 1},
            {"args": ["api", "repos/acme/ghost"], "stderr": "gh: Not Found (HTTP 404)", "code": 1},
        ]})
        .to_string(),
    );
    let server = Server::start(&s, &[]);
    let before = config_file(&s);

    let both = json!({"me": "me", "repos": [
        {"repo": "acme/orders", "name": "orders"},
        {"repo": "acme/ghost", "name": "ghost"},
    ]});
    let refused = save(&server, &both, false);
    assert_eq!(refused["ok"], false, "{refused}");
    assert!(
        refused["errors"]["repos.1"]
            .as_str()
            .unwrap()
            .starts_with("not readable with gh"),
        "{refused}"
    );
    assert!(refused["errors"].get("repos.0").is_none(), "{refused}");
    assert_eq!(refused["notes"]["repos.0"], UNCHECKED);
    assert_eq!(config_file(&s), before, "a refused save writes nothing");
}

#[test]
fn the_working_hours_are_switched_off_and_on_by_their_word_and_keep_their_times() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    assert_eq!(s.prw(&["auto-review-hours", "08:30", "17:00"]).code, 0);
    let off = s.prw(&["auto-review-hours", "off"]);
    assert_eq!(
        (off.code, off.out.as_str()),
        (0, "Working hours off: it works at any hour\n"),
        "{}",
        off.err
    );
    assert_eq!(
        saved(&s)["working_hours"],
        json!({"on": false, "from": "08:30", "to": "17:00"})
    );
    let on = s.prw(&["auto-review-hours", "on"]);
    assert_eq!(
        (on.code, on.out.as_str()),
        (0, "Working hours: 08:30–17:00\n"),
        "{}",
        on.err
    );
    assert_eq!(
        saved(&s)["working_hours"],
        json!({"on": true, "from": "08:30", "to": "17:00"})
    );
}
