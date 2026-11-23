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
        .any(|p| p["title"] == "Billing"));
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

mod settings_keep {
    //! Settings keep what you set (the parity gap of 2026-10-31): a config with groups, rules, reference repos and a repo
    //! with every switch, its short name, folder and host, saved from a form that leaves them out, comes back equal; the
    //! switch leaves it as it is, and so does the first run's start for a repo it ticks again.
    use crate::common;

    use std::fs;

    use common::server::Server;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    /// A config as Save writes it, everything the form may leave out set.
    fn full(s: &Sandbox) -> Value {
        let reference = s.home().join("arch");
        let folder = s.home().join("orders-work");
        fs::create_dir_all(&reference).unwrap();
        fs::create_dir_all(folder.join(".git")).unwrap();
        json!({
            "me": "me",
            "groups": {"mobile": ["bo", "bea"]},
            "rules": [{"repo": "web", "review_level": "none"}, {"group": "mobile", "review_level": "full", "auto_approve": true}],
            "reference_repos": [reference.to_string_lossy()],
            "repos": [{
                "repo": "acme/orders", "name": "ord",
                "auto_review": false, "review_level": "comments",
                "auto_approve": true, "suggest_conflicts": false, "investigate_checks": true,
                "auto_rebase": {"check": "make test"},
                "folder": folder.to_string_lossy(),
            }],
        })
    }

    fn world(s: &Sandbox) {
        s.world(
            &json!({"answers": [
                {"args": ["api", "user"], "stdout": "me\n"},
                {"args": ["api", "repos/acme/orders"], "stdout": "{\"n\": \"acme/orders\"}"},
            ]})
            .to_string(),
        );
    }

    fn on_disk(s: &Sandbox) -> Value {
        serde_json::from_str(&fs::read_to_string(s.state().join("config.json")).unwrap()).unwrap()
    }

    #[test]
    fn a_save_from_a_form_that_leaves_them_out_keeps_them() {
        let s = Sandbox::new(PRW);
        let before = full(&s);
        s.config(&before.to_string());
        world(&s);
        let server = Server::start(&s, &[]);
        let form = json!({"me": "me", "check_interval": 120, "repos": [{"repo": "acme/orders"}]});
        let done = server
            .api(
                "POST",
                "/api/config",
                &json!({"config": form, "check": false}),
            )
            .json();
        assert_eq!(done["ok"], true, "{done}");
        let after = on_disk(&s);
        assert_eq!(after["check_interval"], 120);
        for key in ["groups", "rules", "reference_repos", "repos"] {
            assert_eq!(after[key], before[key], "{key} after the save");
        }

        // a key the form names empty is cleared: only a key left out is kept
        let cleared = json!({"me": "me", "groups": {}, "rules": [], "reference_repos": [],
        "repos": [{"repo": "acme/orders", "name": "orders"}]});
        let done = server
            .api(
                "POST",
                "/api/config",
                &json!({"config": cleared, "check": false}),
            )
            .json();
        assert_eq!(done["ok"], true, "{done}");
        let after = on_disk(&s);
        assert_eq!(after["groups"], json!({}));
        assert_eq!(after["rules"], json!([]));
        assert_eq!(after["repos"][0]["name"], "orders");
        assert_eq!(after["repos"][0]["review_level"], "comments");
    }

    #[test]
    fn the_switch_leaves_config_json_as_it_is() {
        let s = Sandbox::new(PRW);
        let before = full(&s);
        s.config(&before.to_string());
        world(&s);
        fs::write(s.state().join("actions.log"), "old app ran\n").unwrap();
        let text = fs::read_to_string(s.state().join("config.json")).unwrap();
        let run = s.prw(&["install", "--switch"]);
        assert_eq!(run.code, 0, "{}{}", run.out, run.err);
        assert_eq!(
            fs::read_to_string(s.state().join("config.json")).unwrap(),
            text
        );
    }
}

mod act_rules_write {
    //! The one write of Settings outside prw's state folder: "Add them for me" puts prw's permission rules into
    //! `permissions.allow` of `~/.claude/settings.json`. A file that is not JSON is left as it is and nothing else is
    //! written; a good one is copied to the state folder's `backups/` first and keeps everything else in it; a second press
    //! adds nothing and copies nothing; with no file there is nothing to copy.
    use crate::common;

    use std::fs;

    use common::server::Server;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    fn press(server: &Server) -> Value {
        server.api("POST", "/api/setup/rules", &json!({})).json()
    }

    fn backups(s: &Sandbox) -> usize {
        fs::read_dir(s.state().join("backups")).map_or(0, |dir| dir.count())
    }

    #[test]
    fn the_rules_write_keeps_a_backup_and_never_breaks_the_file() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#);
        let server = Server::start(&s, &[]);
        let file = s.home().join(".claude").join("settings.json");

        // no file yet: made, with nothing to copy
        let made = press(&server);
        assert_eq!(made["ok"], true, "{made}");
        assert_eq!(made["status"], "added");
        assert_eq!(backups(&s), 0);
        fs::remove_file(&file).unwrap();

        // a file that is not JSON: refused, left as it is, no backup
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "{ not json").unwrap();
        let refused = press(&server);
        assert_eq!(refused["ok"], false, "{refused}");
        assert!(refused["message"]
            .as_str()
            .unwrap()
            .starts_with("Not added:"));
        assert_eq!(fs::read_to_string(&file).unwrap(), "{ not json");
        assert_eq!(backups(&s), 0);

        // a file that is not Claude Code's shape: refused too
        fs::write(&file, r#"{"permissions": {"allow": "all"}}"#).unwrap();
        assert_eq!(press(&server)["ok"], false);
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            r#"{"permissions": {"allow": "all"}}"#
        );

        // a good file: copied first, everything else kept
        let old = r#"{"permissions": {"allow": ["Bash(ls:*)"]}, "model": "x"}"#;
        fs::write(&file, old).unwrap();
        let added = press(&server);
        assert_eq!(added["ok"], true, "{added}");
        assert_eq!(backups(&s), 1);
        let kept = fs::read_dir(s.state().join("backups"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        assert_eq!(
            fs::read_to_string(kept).unwrap(),
            old,
            "the old file, as it was"
        );
        let now: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(now["model"], "x");
        assert_eq!(now["permissions"]["allow"][0], "Bash(ls:*)");
        assert_eq!(now["permissions"]["allow"].as_array().unwrap().len(), 2);

        // pressed again: nothing added, nothing copied
        let again = press(&server);
        assert_eq!(again["status"], "present");
        assert_eq!(backups(&s), 1);
        assert_eq!(
            now,
            serde_json::from_str::<Value>(&fs::read_to_string(&file).unwrap()).unwrap()
        );
        server.stop();
    }
}

#[test]
fn a_set_saves_one_key_and_keeps_the_rest() {
    let s = Sandbox::new(PRW);
    s.config(
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 90, "reference_repos": []}"#,
    );
    s.world(
        &json!({"answers": [
            {"args": ["api", "user"], "stdout": "octocat\n"},
            {"args": ["api", "repos/acme/orders"], "stdout": "{\"n\": \"acme/orders\"}"},
        ]})
        .to_string(),
    );
    let server = Server::start(&s, &[]);
    let reply = server.api(
        "POST",
        "/api/settings/set",
        &json!({"key": "me", "value": "octocat"}),
    );
    assert_eq!(reply.code, 200, "{}", reply.body);
    assert_eq!(reply.json()["ok"], true, "{}", reply.body);
    let now = saved(&s);
    assert_eq!(now["me"], "octocat");
    assert_eq!(now["check_interval"], 90);
    assert_eq!(now["repos"][0]["repo"], "acme/orders");
    assert!(
        now.get("github_host").is_none(),
        "saving me does not fill in github_host: {now}"
    );
    server.stop();

    // setting github_host and clearing it back to "" on a config without me or repos
    let empty = Sandbox::new(PRW);
    empty.config("{}");
    world(&empty);
    let server = Server::start(&empty, &[]);
    let set_host = server.api(
        "POST",
        "/api/settings/set",
        &json!({"key": "github_host", "value": "github.acme.test"}),
    );
    assert_eq!(set_host.code, 200, "{}", set_host.body);
    assert_eq!(saved(&empty)["github_host"], "github.acme.test");
    assert!(saved(&empty).get("me").is_none());
    assert!(saved(&empty).get("repos").is_none());
    assert_eq!(
        server.api("GET", "/api/settings", &json!({})).json()["github"]["host"],
        "github.acme.test"
    );

    let cleared = server.api(
        "POST",
        "/api/settings/set",
        &json!({"key": "github_host", "value": ""}),
    );
    assert_eq!(cleared.code, 200, "{}", cleared.body);
    assert!(
        saved(&empty).get("github_host").is_none(),
        "clearing github_host removes the key: {}",
        saved(&empty)
    );
    assert!(empty.state().join("config.json.bak").is_file());
    assert_eq!(
        server.api("GET", "/api/settings", &json!({})).json()["github"]["host"],
        ""
    );
}

#[test]
fn a_set_with_a_bad_host_is_refused_with_its_rule() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    world(&s);
    let before = config_file(&s);
    let server = Server::start(&s, &[]);
    let reply = server.api(
        "POST",
        "/api/settings/set",
        &json!({"key": "github_host", "value": "not a host!"}),
    );
    assert_eq!(reply.code, 400, "{}", reply.body);
    let body = reply.json();
    assert_eq!(body["ok"], false, "{body}");
    assert_eq!(body["message"], "a host name, e.g. github.com");
    assert_eq!(config_file(&s), before);
}

#[test]
fn a_set_of_a_key_that_is_no_setting_is_refused() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    world(&s);
    let before = config_file(&s);
    let server = Server::start(&s, &[]);
    let reply = server.api(
        "POST",
        "/api/settings/set",
        &json!({"key": "not_a_setting", "value": "x"}),
    );
    assert_eq!(reply.code, 400, "{}", reply.body);
    let body = reply.json();
    assert_eq!(body["ok"], false, "{body}");
    assert_eq!(body["message"], "not a setting");
    assert_eq!(config_file(&s), before);
}

#[test]
fn the_settings_answer_names_the_gh_login_and_claude_code_s() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    world(&s);
    let server = Server::start(&s, &[]);
    let answer = server.api("GET", "/api/settings", &json!({})).json();
    assert_eq!(answer["github"]["hostDefault"], "github.com");
    assert_eq!(answer["github"]["me"], "me");
    assert_eq!(answer["github"]["signedIn"], "me");
    assert_eq!(answer["github"]["answered"], true);
    assert_eq!(
        answer["credentials"]["claude"]["signedIn"], true,
        "{answer}"
    );
    server.stop();

    let server = Server::start(&s, &[("FAKE_CLAUDE_LOGGED_OUT", "1")]);
    let answer = server.api("GET", "/api/settings", &json!({})).json();
    assert_eq!(
        answer["credentials"]["claude"]["signedIn"], false,
        "{answer}"
    );
    assert_eq!(
        answer["credentials"]["claude"]["why"],
        "claude is not logged in"
    );
}

#[test]
fn check_access_names_the_repo_gh_cannot_read() {
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/missing", "name": "missing"}]}"#);
    s.world(
        &json!({"answers": [
            {"args": ["api", "user"], "stdout": "me\n"},
            {"args": ["api", "repos/acme/missing"], "stderr": "HTTP 404: Not Found", "code": 1},
        ]})
        .to_string(),
    );
    let server = Server::start(&s, &[]);
    let answer = server
        .api("POST", "/api/settings/github/access", &json!({}))
        .json();
    assert_eq!(answer["ok"], false, "{answer}");
    let lines = answer["lines"].as_array().expect("lines array");
    assert!(
        lines.iter().any(|line| line
            .as_str()
            .is_some_and(|l| l.starts_with("acme/missing: "))),
        "{answer}"
    );
}

#[test]
fn jira_settings_test_and_save_work_and_keep_saved_token() {
    let jira = testkit::FakeJira::start(&[(
        "GET /rest/api/3/myself",
        r#"{"displayName": "Octo Reviewer"}"#,
    )]);
    let refusing = testkit::FakeJira::start(&[(
        "GET /rest/api/3/myself",
        r#"401 {"errorMessages": ["Unauthorized"]}"#,
    )]);
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    world(&s);
    let server = Server::start(&s, &[]);

    let initial = server.api("GET", "/api/settings", &json!({})).json();
    assert_eq!(initial["jira"]["site"], "", "{initial}");
    assert_eq!(initial["jira"]["team"], "", "{initial}");
    assert_eq!(initial["jira"]["email"], "", "{initial}");
    assert_eq!(initial["jira"]["tokenSaved"], false, "{initial}");
    assert_eq!(initial["jira"]["signedIn"], false, "{initial}");
    assert!(initial["jira"].get("token").is_none(), "{initial}");
    let prs = server.api("GET", "/api/my-prs", &json!({})).json();
    assert_eq!(prs["jiraSignedIn"], false, "{prs}");

    let bad_site = server.api(
        "POST",
        "/api/settings/set",
        &json!({"key": "jira_site", "value": "http://acme.atlassian.net"}),
    );
    assert_eq!(bad_site.code, 400, "{}", bad_site.body);
    assert_eq!(bad_site.json()["message"], "starts with https://");

    let good_site = server.api(
        "POST",
        "/api/settings/set",
        &json!({"key": "jira_site", "value": format!("{}/", jira.url.replace("http://", "https://"))}),
    );
    assert_eq!(good_site.code, 200, "{}", good_site.body);
    let expected_https = jira.url.replace("http://", "https://");
    assert_eq!(saved(&s)["jira_site"], expected_https);

    // Note: FakeJira listens over http://, so test `jira/test` against `jira.url` directly, and
    // verify `jira_site` validation / trailing slash trimming via `jira_site` above and setting `jira_site` to `https://acme.atlassian.net/` below.
    let set_acme = server.api(
        "POST",
        "/api/settings/set",
        &json!({"key": "jira_site", "value": "https://acme.atlassian.net/"}),
    );
    assert_eq!(set_acme.code, 200, "{}", set_acme.body);
    assert_eq!(saved(&s)["jira_site"], "https://acme.atlassian.net");

    let set_team = server.api(
        "POST",
        "/api/settings/set",
        &json!({"key": "jira_team", "value": "  Platform  "}),
    );
    assert_eq!(set_team.code, 200, "{}", set_team.body);
    assert_eq!(saved(&s)["jira_team"], "Platform");

    let after_set = server.api("GET", "/api/settings", &json!({})).json();
    assert_eq!(after_set["jira"]["site"], "https://acme.atlassian.net");
    assert_eq!(after_set["jira"]["team"], "Platform");
    assert_eq!(after_set["jira"]["signedIn"], false);

    let creds = s.home().join(".config/jira/credentials");
    let tested = server.api(
        "POST",
        "/api/settings/jira/test",
        &json!({"site": jira.url, "email": "octo@work.test", "token": "tok-1"}),
    );
    assert_eq!(tested.code, 200, "{}", tested.body);
    assert_eq!(tested.json()["ok"], true);
    assert_eq!(tested.json()["message"], "Connected as Octo Reviewer");
    assert!(!creds.exists(), "Test saves nothing");

    let refused = server.api(
        "POST",
        "/api/settings/jira/test",
        &json!({"site": refusing.url, "email": "me@mail.test", "token": "tok-1"}),
    );
    assert_eq!(refused.code, 400, "{}", refused.body);
    assert_eq!(refused.json()["ok"], false);
    assert!(
        refused.json()["message"]
            .as_str()
            .unwrap_or("")
            .contains("HTTP 401: Jira refused this email and token"),
        "{}",
        refused.body
    );

    let no_email = server.api(
        "POST",
        "/api/settings/jira/login",
        &json!({"email": "", "token": "tok-1"}),
    );
    assert_eq!(no_email.code, 400, "{}", no_email.body);
    assert_eq!(no_email.json()["message"], "Write your work email.");

    let no_token = server.api(
        "POST",
        "/api/settings/jira/login",
        &json!({"email": "octo@work.test", "token": ""}),
    );
    assert_eq!(no_token.code, 400, "{}", no_token.body);
    assert_eq!(
        no_token.json()["message"],
        "Paste the token: none is saved yet."
    );

    let saved_login = server.api(
        "POST",
        "/api/settings/jira/login",
        &json!({"email": "octo@work.test", "token": "tok-1"}),
    );
    assert_eq!(saved_login.code, 200, "{}", saved_login.body);
    assert_eq!(saved_login.json()["ok"], true);
    let file = fs::read_to_string(&creds).unwrap();
    assert!(file.contains("JIRA_EMAIL=octo@work.test"), "{file}");
    assert!(file.contains("JIRA_TOKEN=tok-1"), "{file}");

    let signed = server.api("GET", "/api/settings", &json!({}));
    assert!(!signed.body.contains("tok-1"), "token never sent on wire");
    let signed_json = signed.json();
    assert_eq!(signed_json["jira"]["email"], "octo@work.test");
    assert_eq!(signed_json["jira"]["tokenSaved"], true);
    assert_eq!(signed_json["jira"]["signedIn"], true);

    let prs_signed = server.api("GET", "/api/my-prs", &json!({})).json();
    assert_eq!(prs_signed["jiraSignedIn"], true, "{prs_signed}");

    let keep_tok = server.api(
        "POST",
        "/api/settings/jira/login",
        &json!({"email": "new@work.test", "token": ""}),
    );
    assert_eq!(keep_tok.code, 200, "{}", keep_tok.body);
    let file = fs::read_to_string(&creds).unwrap();
    assert!(file.contains("JIRA_EMAIL=new@work.test"), "{file}");
    assert!(file.contains("JIRA_TOKEN=tok-1"), "{file}");

    let test_saved = server.api(
        "POST",
        "/api/settings/jira/test",
        &json!({"site": jira.url, "email": "", "token": ""}),
    );
    assert_eq!(test_saved.code, 200, "{}", test_saved.body);
    assert_eq!(test_saved.json()["message"], "Connected as Octo Reviewer");

    let clear_site = server.api(
        "POST",
        "/api/settings/set",
        &json!({"key": "jira_site", "value": ""}),
    );
    assert_eq!(clear_site.code, 200, "{}", clear_site.body);
    let after_clear = server.api("GET", "/api/settings", &json!({})).json();
    assert_eq!(after_clear["jira"]["signedIn"], false, "{after_clear}");
    let prs_cleared = server.api("GET", "/api/my-prs", &json!({})).json();
    assert_eq!(prs_cleared["jiraSignedIn"], false, "{prs_cleared}");

    let clear_team = server.api(
        "POST",
        "/api/settings/set",
        &json!({"key": "jira_team", "value": ""}),
    );
    assert_eq!(clear_team.code, 200, "{}", clear_team.body);
    assert!(saved(&s).get("jira_team").is_none(), "{}", saved(&s));
}

#[test]
fn the_settings_fields_answer_lists_the_plain_settings_and_a_switch_set_shows_in_it() {
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "title": "Our PRs"}"#);
    world(&s);
    let server = Server::start(&s, &[]);
    let answer = server.api("GET", "/api/settings/fields", &json!({})).json();
    let general = &answer["sections"]["general"];
    assert_eq!(general[0]["name"], "Title", "{answer}");
    assert_eq!(general[0]["parts"][0]["value"], "Our PRs");
    assert!(answer["sections"].get("github").is_none(), "{answer}");
    assert_eq!(answer["sections"]["repos"][0]["parts"][0]["kind"], "repos");

    let reply = server.api(
        "POST",
        "/api/settings/set",
        &json!({"key": "auto_rebase.on", "value": "true"}),
    );
    assert_eq!(reply.code, 200, "{}", reply.body);
    assert_eq!(saved(&s)["auto_rebase"]["on"], true);
    let answer = server.api("GET", "/api/settings/fields", &json!({})).json();
    let rebase = answer["sections"]["automation"]
        .as_array()
        .unwrap()
        .iter()
        .find(|setting| setting["name"] == "Auto-rebase")
        .cloned()
        .expect("Auto-rebase");
    assert_eq!(rebase["parts"][0]["value"], "true");
    let found = server
        .api(
            "GET",
            "/api/settings/fields?find=merge%20squash",
            &json!({}),
        )
        .json();
    assert!(found["sections"].get("general").is_none(), "{found}");
    assert_eq!(
        found["sections"]["mine"][0]["name"], "Merge my PRs with",
        "{found}"
    );
    server.stop();
}

#[test]
fn the_repos_and_rules_answer_lists_the_section_and_a_press_saves_a_rule_at_once() {
    let s = Sandbox::new(PRW);
    s.config(
        r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}], "groups": {"core": ["ann"]}}"#,
    );
    world(&s);
    let server = Server::start(&s, &[]);
    let view = server.api("GET", "/api/settings/repos", &json!({})).json();
    assert_eq!(view["repos"][0]["repo"], "acme/api", "{view}");
    assert_eq!(view["groups"][0]["name"], "core");

    let reply = server.api(
        "POST",
        "/api/settings/repos",
        &json!({"do": "rule.save", "who": "core", "level": "comments"}),
    );
    assert_eq!(reply.code, 200, "{}", reply.body);
    assert_eq!(
        saved(&s)["rules"],
        json!([{"group": "core", "review_level": "comments"}])
    );
    let reply = server.api(
        "POST",
        "/api/settings/repos",
        &json!({"do": "rule.save", "who": "nobody-here-1", "n": 0}),
    );
    assert_eq!(reply.code, 400, "{}", reply.body);
    assert!(reply.json()["errors"].is_object(), "{}", reply.body);
    server.stop();
}

#[test]
fn the_claude_code_answer_lists_the_switches_the_rules_and_your_instructions_and_undo_words_the_last_save(
) {
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}]}"#);
    world(&s);
    let server = Server::start(&s, &[]);
    let claude = server.api("GET", "/api/settings/claude", &json!({})).json();
    let which: Vec<&str> = claude["switches"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["which"].as_str().unwrap())
        .collect();
    assert_eq!(
        which,
        ["review_skills", "waiting_prs", "ticket_workflow"],
        "{claude}"
    );
    assert!(
        claude["rules"][0].as_str().unwrap().contains("Bash("),
        "{claude}"
    );
    assert_eq!(claude["instructions"]["items"], json!([]));

    let reply = server.api(
        "POST",
        "/api/settings/claude/switch",
        &json!({"which": "nope", "on": true}),
    );
    assert_eq!(reply.code, 400, "{}", reply.body);

    server.api(
        "POST",
        "/api/settings/set",
        &json!({"key": "title", "value": "One"}),
    );
    server.api(
        "POST",
        "/api/settings/set",
        &json!({"key": "title", "value": "Two"}),
    );
    let undo = server.api("GET", "/api/settings/undo", &json!({})).json();
    assert_eq!(undo["rows"][0]["label"], "Title", "{undo}");
    assert_eq!(undo["rows"][0]["what"], "Two → One", "{undo}");
    server.stop();
}
