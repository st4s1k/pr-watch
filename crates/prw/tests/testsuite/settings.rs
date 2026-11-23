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

mod settings_claude {
    //! Settings › Jira and Settings › Claude Code (part 6 of the first run, Settings and install), end to end: `prw` runs as
    //! a program in the sandbox with the fake gh, the fake Jira, a fake `claude` and a release folder of three small skills.
    //! Jira: Test asks who the token belongs to, Save keeps the pair where `prw jira login` keeps it, and Jira connected
    //! shows the rows that waited for it. Claude Code: each switch does what its `prw install` flag does and off undoes it,
    //! "How it works" reads the installed copy else the release's, and the rules and instructions act at once.
    use crate::common;

    use std::fs;
    use std::path::PathBuf;

    use common::pages::{is_open, names};
    use common::server::Server;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::{FakeJira, Sandbox};

    const SKILL: &str = "---\nname: prw-ticket-workflow\n---\n# prw-ticket-workflow\nHow a ticket gets delivered.\n\n\
## 1. Read the ticket\nRead the ticket and its parent first.\n\n## 2. Plan\nWrite the plan.\n\n## Rules\nKeep it small.\n";

    struct World {
        s: Sandbox,
        server: Server,
    }

    impl World {
        fn new(config: &str) -> World {
            World::with(config, &[])
        }

        /// A world whose `prw serve` has `env` besides the release folder.
        fn with(config: &str, env: &[(&str, &str)]) -> World {
            let s = Sandbox::new(PRW);
            s.config(config);
            s.install("fake-tty", "claude");
            let release = s.root().join("release");
            for name in [
                "prw-pr-review",
                "prw-pr-fix",
                "prw-write-ticket",
                "prw-ticket-workflow",
            ] {
                let folder = release.join("skills").join(name);
                fs::create_dir_all(&folder).unwrap();
                let text = if name == "prw-ticket-workflow" {
                    SKILL.to_string()
                } else {
                    format!("# {name} of the release\n")
                };
                fs::write(folder.join("SKILL.md"), text).unwrap();
            }
            fs::write(
                release.join("skills/prw-ticket-workflow/TEAM.example.md"),
                "the team\n",
            )
            .unwrap();
            let place = release.to_string_lossy().into_owned();
            let open_log = s.root().join("open.log").to_string_lossy().into_owned();
            let mut all = vec![
                ("PRW_RELEASE_DIR", place.as_str()),
                ("PRW_OPEN_LOG", open_log.as_str()),
            ];
            all.extend_from_slice(env);
            let server = Server::start(&s, &all);
            World { s, server }
        }

        fn page(&self, path: &str) -> String {
            let reply = self.server.page(path);
            assert_eq!(reply.code, 200, "{path}: {}", reply.body);
            plain(&reply.body)
        }

        fn post(&self, path: &str, fields: &[(&str, &str)]) -> String {
            let reply = self.server.form(path, fields);
            assert_eq!(reply.code, 200, "{path}: {}", reply.body);
            plain(&reply.body)
        }

        /// One Claude Code switch pressed: the section again, with what happened.
        fn switch(&self, which: &str, on: bool) -> String {
            let mut fields = vec![("which", which)];
            if on {
                fields.push(("on", "1"));
            }
            self.post("/settings/claude/switch", &fields)
        }

        fn claude(&self, file: &str) -> PathBuf {
            self.s.home().join(".claude").join(file)
        }

        fn settings(&self) -> Value {
            let text = fs::read_to_string(self.claude("settings.json")).unwrap_or("{}".into());
            serde_json::from_str(&text).unwrap()
        }

        fn config(&self) -> String {
            fs::read_to_string(self.s.state().join("config.json")).unwrap()
        }

        /// Every call to the system's opener, as `what path`.
        fn opened(&self) -> Vec<String> {
            let text = fs::read_to_string(self.s.root().join("open.log")).unwrap_or_default();
            text.lines()
                .map(|line| serde_json::from_str::<Value>(line).unwrap())
                .map(|call| {
                    format!(
                        "{} {}",
                        call["what"].as_str().unwrap(),
                        call["path"].as_str().unwrap()
                    )
                })
                .collect()
        }

        fn credentials(&self) -> PathBuf {
            self.s.home().join(".config/jira/credentials")
        }
    }

    /// The page's text as a reader sees it: the slash and the apostrophe the templates escape.
    fn plain(html: &str) -> String {
        html.replace("&#x2f;", "/").replace("&#x27;", "'")
    }

    /// Whether the switch of `which` shows on in the section's page.
    fn on(html: &str, which: &str) -> bool {
        let mark = format!("data-extra=\"{which}\" data-on=\"");
        let after = html
            .split(&mark)
            .nth(1)
            .unwrap_or_else(|| panic!("no switch {which}"));
        after.starts_with('1')
    }

    /// The part of the section's page that is the switch row of `which`.
    fn row_of<'a>(html: &'a str, which: &str) -> &'a str {
        let from = html.find(&format!("data-extra=\"{which}\"")).unwrap();
        let rest = &html[from + 1..];
        &html[from..from + 1 + rest.find("data-extra=").unwrap_or(rest.len())]
    }

    #[test]
    fn settings_jira_and_claude_code_do_what_their_install_flags_do() {
        jira_is_tested_saved_and_connects_the_rows_that_waited_for_it();
        each_claude_code_switch_does_its_install_flag_and_off_undoes_it();
        the_ticket_skill_row_is_prws_and_never_touches_your_own_folder();
        how_it_works_reads_your_copy_else_the_release();
        the_rules_and_your_instructions_act_at_once();
        the_phone_may_look_but_not_change();
    }

    #[test]
    fn a_switch_that_fails_says_why_under_it_and_keeps_nothing() {
        let w = World::new("{}");
        fs::create_dir_all(w.claude("")).unwrap();
        fs::write(w.claude("settings.json"), r#"{"hooks": 3}"#).unwrap();
        let why = "not shaped as Claude Code's settings";

        // A switch sends only its own state. htmx adds the page's form to its press: a box with a name would send
        // another switch's "on" with it, and no switch could be turned off while another is on.
        let html = w.page("/settings/claude");
        assert!(!html.contains(r#"name="on""#), "{html}");
        let sends = r#"hx-vals='{"which": "waiting_prs", "on": "1"}'"#;
        assert!(row_of(&html, "waiting_prs").contains(sends), "{html}");

        let html = w.switch("waiting_prs", true);
        assert!(!on(&html, "waiting_prs"), "the switch stays off");
        let row = row_of(&html, "waiting_prs");
        let said = row
            .split(r#"<div class="err" id="e-tools_waiting_prs">"#)
            .nth(1)
            .unwrap_or_else(|| panic!("no red line in the row: {row}"));
        let said = said.split("</div>").next().unwrap();
        assert!(said.contains(why), "{said}");
        assert_eq!(html.matches(why).count(), 1, "said once: {html}");
        assert!(!html.contains(r#"class="note""#), "{html}");
        let kept: Value = serde_json::from_str(&w.config()).unwrap();
        assert_ne!(kept["session_list"], json!(true), "{kept}");
        assert_eq!(w.settings(), json!({"hooks": 3}), "Claude's file as it was");
        // The form's check as you type knows nothing of a switch: its answer leaves the red line alone.
        let check = w.post("/settings/claude/check", &[]);
        assert!(!check.contains("e-tools_waiting_prs"), "{check}");
    }

    fn jira_is_tested_saved_and_connects_the_rows_that_waited_for_it() {
        let jira = FakeJira::start(&[(
            "GET /rest/api/3/myself",
            r#"{"displayName": "Octo Reviewer"}"#,
        )]);
        let refusing = FakeJira::start(&[(
            "GET /rest/api/3/myself",
            r#"401 {"errorMessages": ["Unauthorized"]}"#,
        )]);
        let w = World::new(&json!({"jira_site": jira.url}).to_string());

        let html = w.page("/settings/jira");
        let (outside, inside) = names(&html);
        assert_eq!(outside, ["Site", "Work email", "API token", "Jira team"]);
        assert!(inside.is_empty(), "{inside:?}");
        assert!(names(&w.page("/settings/tickets"))
            .1
            .contains(&"Tickets folder".into()));
        assert!(html.contains("Create a token"), "{html}");
        assert!(html.contains(r#"type="password""#), "{html}");
        assert!(html.contains("jira-test"), "the Test button");
        assert!(!html.contains("saved (leave empty to keep)"));
        // Until the login is saved, the rows that need Jira are one line with a Jira button.
        assert!(!names(&w.page("/settings/automation"))
            .0
            .contains(&"Plan by itself".into()));
        assert!(w
            .page("/settings/tickets")
            .contains(r#"class="field jira-line""#));

        // Test asks Jira who the token belongs to and saves nothing.
        let said = w.post(
            "/settings/jira/test",
            &[
                ("jira_site", &jira.url),
                ("jira_email", "octo@work.test"),
                ("jira_token", "tok-1"),
            ],
        );
        assert!(said.contains("Connected as Octo Reviewer"), "{said}");
        assert!(!w.credentials().exists());
        assert_eq!(jira.seen().len(), 1, "one question to Jira, nothing else");
        // A personal address Jira refuses: the page says to use the work email.
        let said = w.post(
            "/settings/jira/test",
            &[
                ("jira_site", &refusing.url),
                ("jira_email", "me@mail.test"),
                ("jira_token", "tok-1"),
            ],
        );
        assert!(
        said.contains(
            "HTTP 401: Jira refused this email and token. Use your work email. A personal address fails even with a good token."
        ),
        "{said}"
    );
        // A site left empty is the saved one.
        let said = w.post(
            "/settings/jira/test",
            &[
                ("jira_site", ""),
                ("jira_email", "a@b.test"),
                ("jira_token", "x"),
            ],
        );
        assert!(said.contains("Connected as Octo Reviewer"), "{said}");
        let said = w.post(
            "/settings/jira/test",
            &[
                ("jira_site", &jira.url),
                ("jira_email", ""),
                ("jira_token", ""),
            ],
        );
        assert!(
            said.contains("Write your work email and paste the token"),
            "{said}"
        );

        // Save keeps the pair where `prw jira login` keeps it, readable only by you, and never in config.json.
        let said = w.post(
            "/settings/jira/login",
            &[("jira_email", "octo@work.test"), ("jira_token", "tok-1")],
        );
        assert!(said.contains("Saved"), "{said}");
        let file = fs::read_to_string(w.credentials()).unwrap();
        assert_eq!(file, "JIRA_EMAIL=octo@work.test\nJIRA_TOKEN=tok-1\n");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(w.credentials()).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        assert!(!w.config().contains("tok-1") && !w.config().contains("octo@work.test"));
        // An empty token keeps the saved one; an empty email is refused and changes nothing.
        w.post(
            "/settings/jira/login",
            &[("jira_email", "octo@other.test"), ("jira_token", "")],
        );
        assert_eq!(
            fs::read_to_string(w.credentials()).unwrap(),
            "JIRA_EMAIL=octo@other.test\nJIRA_TOKEN=tok-1\n"
        );
        let said = w.post(
            "/settings/jira/login",
            &[("jira_email", ""), ("jira_token", "tok-2")],
        );
        assert!(said.contains("Write your work email"), "{said}");
        assert_eq!(
            fs::read_to_string(w.credentials())
                .unwrap()
                .matches("tok-1")
                .count(),
            1
        );

        // The page shows the saved pair without the token, and Jira is connected: the rows that waited show.
        let html = w.page("/settings/jira");
        assert!(html.contains("octo@other.test"), "{html}");
        assert!(html.contains("saved (leave empty to keep)"), "{html}");
        assert!(!html.contains("tok-1"));
        assert!(names(&w.page("/settings/automation"))
            .0
            .contains(&"Plan by itself".into()));
        let tickets = w.page("/settings/tickets");
        assert!(!tickets.contains(r#"class="field jira-line""#));
        assert!(names(&tickets).0.contains(&"Jira moves".into()));
    }

    fn each_claude_code_switch_does_its_install_flag_and_off_undoes_it() {
        let w = World::new("{}");
        fs::create_dir_all(w.claude("")).unwrap();
        fs::write(w.claude("settings.json"), r#"{"model": "x"}"#).unwrap();
        let skill_dir = w.claude("skills");
        let link = |name: &str| skill_dir.join(name);

        let html = w.page("/settings/claude");
        let (outside, inside) = names(&html);
        assert_eq!(
            outside,
            [
                "Review skills",
                "Show waiting PRs when you start Claude",
                "Ticket-workflow skill"
            ]
        );
        assert_eq!(inside, ["Your instructions", "Permission rules"]);
        assert!(!is_open(&html), "the fold is closed at first");
        assert!(html.contains("How it works"), "{html}");
        for which in ["review_skills", "waiting_prs", "ticket_workflow"] {
            assert!(!on(&html, which), "{which} is off at first");
        }
        assert!(!html.contains("data:image/png;base64,"), "no picture");
        assert!(
            html.contains(r#"<option value="prw-pr-review" selected>"#),
            "How it works opens on the review skill"
        );

        // Review skills: --skills. A folder of your own at a plain name is never touched.
        fs::create_dir_all(link("write-ticket")).unwrap();
        fs::write(link("write-ticket").join("SKILL.md"), "mine\n").unwrap();
        let html = w.switch("review_skills", true);
        assert!(on(&html, "review_skills"));
        assert!(link("prw-write-ticket").is_symlink(), "linked to its copy");
        assert_eq!(
            fs::read_to_string(link("write-ticket").join("SKILL.md")).unwrap(),
            "mine\n"
        );
        assert!(
            !link("prw-ticket-workflow").exists(),
            "an optional skill waits for its own switch"
        );
        assert!(w
            .s
            .state()
            .join("skills/prw-write-ticket/SKILL.md")
            .is_file());
        assert!(w
            .s
            .state()
            .join("skills-base/prw-write-ticket/SKILL.md")
            .is_file());
        let again = w.switch("review_skills", true);
        assert!(on(&again, "review_skills"));
        w.switch("review_skills", false);
        assert!(!link("prw-write-ticket").exists(), "off takes the link out");
        assert!(
            link("write-ticket").is_dir() && !link("write-ticket").is_symlink(),
            "your folder is never touched"
        );
        assert!(
            w.s.state()
                .join("skills/prw-write-ticket/SKILL.md")
                .is_file(),
            "the copy and its edits stay"
        );

        // Show waiting PRs: --session-list. The hook goes in after a backup of the file; off takes only it out.
        let html = w.switch("waiting_prs", true);
        assert!(on(&html, "waiting_prs"));
        let settings = w.settings();
        for event in ["SessionStart", "UserPromptSubmit"] {
            let line = settings["hooks"][event][0]["hooks"][0]["command"]
                .as_str()
                .unwrap();
            assert!(line.contains("session-start"), "{event}: {line}");
        }
        assert_eq!(settings["model"], "x");
        let backups = fs::read_dir(w.s.state().join("backups")).unwrap().count();
        assert_eq!(backups, 1);
        assert!(
            w.config().contains("\"session_list\": true"),
            "{}",
            w.config()
        );
        w.switch("waiting_prs", true);
        assert_eq!(
            fs::read_dir(w.s.state().join("backups")).unwrap().count(),
            1,
            "a second press changes nothing"
        );
        let html = w.switch("waiting_prs", false);
        assert!(!on(&html, "waiting_prs"));
        assert!(w.settings().get("hooks").is_none());
        assert_eq!(w.settings()["model"], "x");
        assert!(w.config().contains("\"session_list\": false"));

        // Ticket-workflow skill: --ticket-workflow installs PR Watch's prw-ticket-workflow.
        let html = w.switch("ticket_workflow", true);
        assert!(on(&html, "ticket_workflow"));
        assert!(link("prw-ticket-workflow").is_symlink());
        assert!(w
            .s
            .state()
            .join("skills/prw-ticket-workflow/TEAM.example.md")
            .is_file());
        let html = w.switch("ticket_workflow", false);
        assert!(!on(&html, "ticket_workflow"));
        assert!(!link("prw-ticket-workflow").exists());

        assert_eq!(w.server.page("/settings/claude/nowhere").code, 404);
        for which in ["nothing", "ticket_board"] {
            assert_eq!(
                w.server
                    .form("/settings/claude/switch", &[("which", which), ("on", "1")])
                    .code,
                400,
                "{which}"
            );
        }
    }

    /// Every file under `dir` with its bytes: what "byte for byte the same" compares.
    fn bytes_under(dir: &std::path::Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut found = Vec::new();
        for entry in fs::read_dir(dir).unwrap().flatten() {
            if entry.path().is_dir() {
                found.extend(bytes_under(&entry.path()));
            } else {
                found.push((entry.path(), fs::read(entry.path()).unwrap()));
            }
        }
        found.sort();
        found
    }

    fn the_ticket_skill_row_is_prws_and_never_touches_your_own_folder() {
        let w = World::new("{}");
        let skills = w.claude("skills");
        // Your own ticket-workflow: a real folder with the team's rules, a nested file and a file the release lacks.
        let mine = skills.join("ticket-workflow");
        fs::create_dir_all(mine.join("nested")).unwrap();
        fs::write(mine.join("SKILL.md"), "mine: load prw-ticket-workflow\n").unwrap();
        fs::write(mine.join("TEAM.md"), "the team's rules\n").unwrap();
        fs::write(mine.join("nested/DEV-ENVIRONMENT.md"), [0u8, 159, 146, 150]).unwrap();
        let before = bytes_under(&mine);

        // Your own folder alone is not PR Watch's skill: the row says not installed, and the words name your skill.
        let html = w.page("/settings/claude");
        assert!(!on(&html, "ticket_workflow"), "{html}");
        assert!(row_of(&html, "ticket_workflow").contains("Not installed."));
        assert!(
            html.contains("<summary>How it works</summary>"),
            "one arrow, the caret: {html}"
        );

        // prw-ticket-workflow linked to its copy: the row says installed and the switch is on.
        let copy = w.s.state().join("skills/prw-ticket-workflow");
        fs::create_dir_all(&copy).unwrap();
        fs::write(copy.join("SKILL.md"), SKILL).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&copy, skills.join("prw-ticket-workflow")).unwrap();
        let html = w.page("/settings/claude");
        assert!(on(&html, "ticket_workflow"), "{html}");
        let row = row_of(&html, "ticket_workflow");
        assert!(
            row.contains("Installed.")
                && row.contains("Your own ticket-workflow skill holds the team rules (TEAM.md)"),
            "{row}"
        );
        assert!(!row.contains("Not installed."), "{row}");

        // Off takes out only the prw- link; on puts it back. Your folder is the same bytes each time.
        let html = w.switch("ticket_workflow", false);
        assert!(!on(&html, "ticket_workflow"), "{html}");
        assert!(!skills.join("prw-ticket-workflow").exists());
        assert_eq!(bytes_under(&mine), before, "after off");
        assert!(mine.is_dir() && !mine.is_symlink());
        let html = w.switch("ticket_workflow", true);
        assert!(on(&html, "ticket_workflow"), "{html}");
        assert!(skills.join("prw-ticket-workflow").is_symlink());
        assert_eq!(bytes_under(&mine), before, "after off then on");
        assert!(mine.is_dir() && !mine.is_symlink());
        assert!(
            !w.claude("skill-backups").exists(),
            "nothing of yours was moved aside"
        );
    }

    fn how_it_works_reads_your_copy_else_the_release() {
        let w = World::new("{}");
        let html = w.page("/settings/claude/how?name=prw-ticket-workflow");
        assert!(
            html.contains(
                "2 steps and 2 rules that apply throughout · from SKILL.md of the release"
            ),
            "{html}"
        );
        assert!(
            html.contains("Read the ticket")
                && html.contains("Read the ticket and its parent first."),
            "{html}"
        );
        assert!(html.contains("Write the plan."), "{html}");
        assert!(
            html.contains("Rules") && html.contains("Keep it small."),
            "{html}"
        );
        assert!(
            html.contains("Before the steps") && html.contains("How a ticket gets delivered."),
            "{html}"
        );
        // Once it is installed, the panel reads your copy and says what you changed.
        w.switch("ticket_workflow", true);
        let mine = w.s.state().join("skills/prw-ticket-workflow/SKILL.md");
        let text = fs::read_to_string(&mine).unwrap();
        fs::write(
            &mine,
            format!("{text}\n## 3. Hand over\nSay what was done.\n"),
        )
        .unwrap();
        let html = w.page("/settings/claude/how?name=prw-ticket-workflow");
        assert!(
            html.contains(
                "3 steps and 2 rules that apply throughout · from SKILL.md of your installed copy"
            ),
            "{html}"
        );
        assert!(html.contains("Say what was done."));
        assert!(html.contains("differs from the release"), "{html}");
        // Open SKILL.md shows the file. There is no TEAM.md button: the team's rules are in your own ticket-workflow.
        assert!(html.contains("Open SKILL.md"), "{html}");
        assert!(!html.contains("TEAM.md"), "{html}");
        let said = w.post(
            "/settings/claude/reveal",
            &[("name", "prw-ticket-workflow"), ("file", "SKILL.md")],
        );
        assert!(said.contains("SKILL.md shown"), "{said}");
        let opened = w.opened();
        assert_eq!(opened.len(), 1, "{opened:?}");
        assert!(
            opened[0].starts_with("reveal ")
                && opened[0].ends_with("skills/prw-ticket-workflow/SKILL.md"),
            "{opened:?}"
        );
        let refused = w.post(
            "/settings/claude/reveal",
            &[("name", "prw-pr-fix"), ("file", "TEAM.md")],
        );
        assert!(
            refused.contains("class=\"err\""),
            "no skill of PR Watch's has a TEAM.md to show: {refused}"
        );
        assert_eq!(w.opened().len(), 1, "a refused one opens nothing");
        assert_eq!(
            w.server.page("/settings/claude/how?name=ticketboard").code,
            404,
            "the board has no How it works"
        );
        assert_eq!(w.server.page("/settings/claude/how?name=nothing").code, 404);
        assert_eq!(w.server.page("/settings/claude/how?name=..%2Fx").code, 404);
    }

    fn the_rules_and_your_instructions_act_at_once() {
        let w = World::new(r#"{"repos": [{"repo": "acme/api", "name": "api"}]}"#);
        fs::create_dir_all(w.claude("")).unwrap();
        fs::write(
            w.claude("settings.json"),
            r#"{"permissions": {"allow": ["Bash(ls:*)"]}}"#,
        )
        .unwrap();
        // Jira's Test with no site anywhere asks for the site first.
        let said = w.post(
            "/settings/jira/test",
            &[("jira_email", "a@b.test"), ("jira_token", "x")],
        );
        assert!(said.contains("Write the Jira site first"), "{said}");
        // Permission rules: "Add them for me" adds the rule once, after a backup, keeping the rest.
        let html = w.page("/settings/claude");
        assert!(html.contains("Add them for me"), "{html}");
        let said = w.post("/settings/claude/rules", &[]);
        assert!(said.contains("Added to ~/.claude/settings.json"), "{said}");
        let allow = w.settings()["permissions"]["allow"].clone();
        assert_eq!(allow.as_array().unwrap().len(), 2, "{allow}");
        assert_eq!(allow[0], "Bash(ls:*)");
        let said = w.post("/settings/claude/rules", &[]);
        assert!(said.contains("already there"), "{said}");
        assert_eq!(
            w.settings()["permissions"]["allow"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            fs::read_dir(w.s.state().join("backups")).unwrap().count(),
            1
        );

        // Your instructions: add a text, edit it, add a skill, refuse a bad one, remove.
        let box_ = w.page("/settings/claude/instructions");
        assert!(
            box_.contains("Add text")
                && box_.contains("Add a file")
                && box_.contains("Add a skill"),
            "{box_}"
        );
        assert!(box_.contains("A guard refuses those commands"), "{box_}");
        let editor = w.page("/settings/claude/instructions?add=text");
        assert!(editor.contains("<textarea"), "{editor}");
        let listed = w.post(
            "/settings/claude/instructions/save",
            &[
                ("i_id", ""),
                ("i_kind", "text"),
                ("i_where", "api"),
                ("i_value", "Use AssertJ, never Hamcrest."),
            ],
        );
        assert!(
            listed.contains("Use AssertJ, never Hamcrest.")
                && !listed.contains("not one of your repos"),
            "{listed}"
        );
        assert!(
            listed.contains(r#"<span class="iw">api</span>"#),
            "{listed}"
        );
        let items = fs::read_to_string(w.s.state().join("instructions/list.json")).unwrap();
        assert!(items.contains("\"kind\": \"text\""), "{items}");
        let edit = w.page("/settings/claude/instructions?edit=1");
        assert!(
            edit.contains("Use AssertJ, never Hamcrest."),
            "the editor holds the text: {edit}"
        );
        let listed = w.post(
            "/settings/claude/instructions/save",
            &[
                ("i_id", "1"),
                ("i_kind", "text"),
                ("i_where", ""),
                ("i_value", "Prefer records."),
            ],
        );
        assert!(
            listed.contains("Prefer records.") && !listed.contains("AssertJ"),
            "{listed}"
        );
        let refused = w.post(
            "/settings/claude/instructions/save",
            &[
                ("i_id", ""),
                ("i_kind", "skill"),
                ("i_where", ""),
                ("i_value", "no-such-skill"),
            ],
        );
        assert!(
            refused.contains("No installed skill named no-such-skill"),
            "{refused}"
        );
        assert!(
            refused.contains("<select"),
            "the editor stays open: {refused}"
        );
        let gone = w.post("/settings/claude/instructions/remove", &[("i_id", "1")]);
        assert!(!gone.contains("Prefer records."), "{gone}");
        let items: Value = serde_json::from_str(
            &fs::read_to_string(w.s.state().join("instructions/list.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(items["items"].as_array().unwrap().len(), 0);
    }

    /// The phone sees Settings, but what changes this computer outside config.json answers on the Mac only.
    fn the_phone_may_look_but_not_change() {
        let s = Sandbox::new(PRW);
        let network = s.state().join("network.json");
        fs::write(
            &network,
            r#"{"ip": "::1", "cidr": "::1/128", "kind": "Wi-Fi", "local_name": ""}"#,
        )
        .unwrap();
        let net = network.to_string_lossy().into_owned();
        let server = Server::start(
            &s,
            &[
                ("PRW_NETWORK", net.as_str()),
                ("PRW_PHONE_CLIENTS", "::1/128"),
            ],
        );
        assert_eq!(
            server.api("POST", "/api/phone", &json!({"on": true})).code,
            200
        );
        let to = format!("[::1]:{}", server.port);
        let origin = format!("http://{to}");
        let ask = |method: &str, path: &str| {
            let path = format!("{path}{}t={}", common::server::join(path), server.token);
            common::server::request(&to, &to, method, &path, &[("Origin", origin.as_str())], "")
        };
        for path in [
            "/settings/claude",
            "/settings/claude/instructions",
            "/settings/jira",
        ] {
            assert_eq!(ask("GET", path).code, 200, "{path}");
        }
        for path in [
            "/settings/claude/switch",
            "/settings/claude/rules",
            "/settings/claude/reveal",
            "/settings/claude/instructions/save",
            "/settings/claude/instructions/remove",
            "/settings/jira/login",
            "/settings/jira/test",
            "/settings/uninstall",
        ] {
            let reply = ask("POST", path);
            assert_eq!(reply.code, 403, "{path}: {}", reply.body);
            assert!(
                reply.body.contains("only on the computer itself"),
                "{path}: {}",
                reply.body
            );
        }
        for (method, path) in [
            ("GET", "/api/keys"),
            ("POST", "/api/keys"),
            ("GET", "/api/repos/seen"),
            ("POST", "/api/repos/add"),
            ("GET", "/api/settings"),
            ("GET", "/api/settings/fields"),
            ("POST", "/api/settings/set"),
            ("GET", "/api/settings/repos"),
            ("POST", "/api/settings/repos"),
            ("GET", "/api/settings/claude"),
            ("POST", "/api/settings/claude/switch"),
            ("GET", "/api/settings/claude/how"),
            ("POST", "/api/settings/claude/reveal"),
            ("POST", "/api/settings/claude/rules"),
            ("GET", "/api/settings/undo"),
            ("GET", "/api/welcome"),
        ] {
            let reply = ask(method, path);
            assert_eq!(reply.code, 403, "{path}: {}", reply.body);
            assert!(
                reply.body.contains("only on the computer itself"),
                "{path}: {}",
                reply.body
            );
        }
    }
}

mod settings_jira_ux {
    //! Settings › Jira after its ux-check (2026-11-12): the page's Save keeps a typed Work email and API token in their
    //! boxes and says they are not saved yet (`jiralogin::typed`), and Test names what to check: the Site at 404, the
    //! email and token at 401.
    use crate::common;

    use std::fs;

    use common::server::Server;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::{FakeJira, Sandbox};

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

    fn started(config: &str) -> (Sandbox, Server) {
        let s = Sandbox::new(PRW);
        s.config(config);
        // the page's Save asks gh for the login and each repo
        s.world(
            &json!({"answers": [
                {"args": ["api", "user"], "stdout": "me\n"},
                {"args": ["api", "repos/acme/orders"], "stdout": "{\"n\": \"acme/orders\"}"},
            ]})
            .to_string(),
        );
        let server = Server::start(&s, &[]);
        (s, server)
    }

    fn config(s: &Sandbox) -> Value {
        serde_json::from_str(&fs::read_to_string(s.state().join("config.json")).unwrap()).unwrap()
    }

    #[test]
    fn the_pages_save_keeps_a_typed_login_and_says_it_is_not_saved() {
        let (s, server) = started(CONFIG);
        let login = [("jira_email", "octo@work.test"), ("jira_token", "tok-1")];
        let reply = server.form(
            "/settings/jira/save",
            &[
                ("jira_site", "https://acme.atlassian.net"),
                login[0],
                login[1],
            ],
        );
        assert_eq!(reply.code, 200, "{}", reply.body);
        assert!(
            reply.body.contains(r#"value="octo@work.test""#),
            "{}",
            reply.body
        );
        assert!(reply.body.contains(r#"value="tok-1""#), "{}", reply.body);
        assert!(
            reply
                .body
                .contains("Saved. Work email and API token are not saved yet."),
            "{}",
            reply.body
        );
        // the Site is saved, so no change waits; the login is the token's own Save's
        assert!(!reply.body.contains(r#"id="save-jira""#), "{}", reply.body);
        assert_eq!(config(&s)["jira_site"], "https://acme.atlassian.net");
        assert!(!s.home().join(".config/jira/credentials").exists());

        // a refused save keeps them too
        let reply = server.form(
            "/settings/jira/save",
            &[("jira_site", "acme"), login[0], login[1]],
        );
        assert!(!reply.body.contains("Saved."), "{}", reply.body);
        assert!(reply.body.contains(r#"value="tok-1""#), "{}", reply.body);
        assert!(
            reply.body.contains(r#"value="octo@work.test""#),
            "{}",
            reply.body
        );
        assert_eq!(config(&s)["jira_site"], "https://acme.atlassian.net");
        server.stop();
    }

    #[test]
    fn a_save_with_the_saved_email_and_no_token_says_only_saved() {
        let (s, server) = started(CONFIG);
        let kept = s.home().join(".config/jira/credentials");
        fs::create_dir_all(kept.parent().unwrap()).unwrap();
        fs::write(&kept, "JIRA_EMAIL=octo@work.test\nJIRA_TOKEN=tok-1\n").unwrap();
        let reply = server.form(
            "/settings/jira/save",
            &[
                ("jira_site", "https://acme.atlassian.net"),
                ("jira_email", "octo@work.test"),
                ("jira_token", ""),
            ],
        );
        assert!(
            reply.body.contains(r#"role="status">Saved.</span>"#),
            "{}",
            reply.body
        );
        assert!(
            reply.body.contains(r#"name="jira_token" value="""#),
            "{}",
            reply.body
        );
        server.stop();
    }

    #[test]
    fn a_test_names_the_site_at_404_and_the_token_at_401() {
        let nowhere = FakeJira::start(&[]);
        let refusing = FakeJira::start(&[(
            "GET /rest/api/3/myself",
            r#"401 {"errorMessages": ["Unauthorized"]}"#,
        )]);
        let (_s, server) = started(CONFIG);
        let test = |site: &str| {
            server
                .form(
                    "/settings/jira/test",
                    &[
                        ("jira_site", site),
                        ("jira_email", "octo@work.test"),
                        ("jira_token", "tok-1"),
                    ],
                )
                .body
        };
        let said = test(&nowhere.url);
        assert!(
            said.contains("HTTP 404: no Jira answers at this Site"),
            "{said}"
        );
        let said = test(&refusing.url);
        assert!(
            said.contains("HTTP 401: Jira refused this email and token"),
            "{said}"
        );
        server.stop();
    }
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

mod settings_look {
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
            before
                .contains("<div class=\"apart\" role=\"separator\"></div><a data-sec=\"advanced\""),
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
}

mod settings_page {
    //! Settings' fields as htmx (part 4 of the first run, Settings and install), end to end: `prw` runs as a program in the
    //! sandbox with the fake gh. Each field shows what is saved, is checked as you type, and Save shows only after a
    //! change; a refused save opens its fold and writes nothing; Search keeps the matching fields; Jira waits behind one
    //! line; Undo puts the last save back; the look is kept in the page's memory, not in config.json.
    use crate::common;

    use std::fs;

    use common::server::{Reply, Server};
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const FORM: (&str, &str) = ("Content-Type", "application/x-www-form-urlencoded");
    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders", "auto_review": false}], "check_interval": 90}"#;

    fn world(s: &Sandbox) {
        s.world(
            &json!({"answers": [
                {"args": ["api", "user"], "stdout": "me\n"},
                {"args": ["api", "repos/acme/orders"], "stdout": "{\"n\": \"acme/orders\"}"},
                {"args": ["api", "repos/acme/billing"], "stdout": "{\"n\": \"acme/billing\"}"},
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

    fn is_open(html: &str) -> bool {
        html.split_once("<details class=\"advanced\"")
            .is_some_and(|(_, fold)| fold.split('>').next().unwrap().contains(" open"))
    }

    /// The names a page shows as fields.
    fn fields(html: &str) -> Vec<String> {
        html.split("<div class=\"field")
            .skip(1)
            .filter_map(|field| field.split("data-name=\"").nth(1))
            .map(|name| name.split('"').next().unwrap().to_string())
            .collect()
    }

    #[test]
    fn a_field_shows_what_is_saved_is_checked_as_you_type_and_save_shows_after_a_change() {
        let (_s, server) = started();
        let reply = page(&server, "/settings/checking");
        assert_eq!(reply.code, 200, "{}", reply.body);
        // What is saved is chosen; a value no preset has reads Other, with its number; help is a line under the field.
        assert!(
        reply
            .body
            .contains(r#"<option value="other" selected>Other</option>"#)
            && reply.body.contains(r#"<input type="hidden" name="check_interval" value="90">"#)
            && reply.body.contains(r#"class="tnum" placeholder="custom" min="0" step="any" aria-label="Check PRs every, a number" value="1.5""#),
        "{}",
        reply.body
    );
        assert!(reply.body.contains(
            r#"<div class="fhelp">How often PR Watch looks at GitHub for new PR events."#
        ));
        assert!(reply.body.contains(r#"name="notifications.on""#));
        assert!(
            !reply.body.contains("id=\"save-checking\""),
            "no Save before a change"
        );
        assert!(!reply.body.contains("localStorage"));

        let same = post(
            &server,
            "/settings/checking/check",
            &[
                ("check_interval", "90"),
                ("notifications.on", "0"),
                ("notifications.on", "1"),
            ],
        );
        assert_eq!(same.code, 200, "{}", same.body);
        assert!(same.body.contains("hx-swap-oob"), "{}", same.body);
        assert!(!same.body.contains("id=\"save-checking\""), "{}", same.body);

        let changed = post(
            &server,
            "/settings/checking/check",
            &[("check_interval", "300")],
        );
        assert!(
            changed.body.contains("id=\"save-checking\""),
            "{}",
            changed.body
        );
        assert!(
            changed
                .body
                .contains("hx-post=\"/settings/checking/save?t="),
            "{}",
            changed.body
        );

        let wrong = post(
            &server,
            "/settings/checking/check",
            &[("check_interval", "10")],
        );
        assert!(
        wrong.body.contains(
            r#"id="e-check_interval" hx-swap-oob="true">at least half a minute, or Manual</div>"#
        ),
        "{}",
        wrong.body
    );
        server.stop();
    }

    #[test]
    fn save_writes_config_json_and_undo_puts_the_last_save_back() {
        let (s, server) = started();
        let saved = post(
            &server,
            "/settings/checking/save",
            &[
                ("check_interval", "300"),
                ("notifications.on", "0"),
                ("working_hours.on", "0"),
                ("working_hours.from", "08:00"),
                ("working_hours.to", "19:00"),
            ],
        );
        assert_eq!(saved.code, 200, "{}", saved.body);
        assert!(saved.body.contains("Saved."), "{}", saved.body);
        let after = config(&s);
        assert_eq!(after["check_interval"], json!(300));
        assert_eq!(after["notifications"]["on"], json!(false));
        assert!(s.state().join("config.json.bak").exists());
        assert!(
            !saved.body.contains("id=\"save-checking\""),
            "saved: nothing left to save"
        );
        assert!(
            saved.body.contains("id=\"undo-checking\""),
            "{}",
            saved.body
        );

        let undone = post(&server, "/settings/checking/undo", &[]);
        assert_eq!(undone.code, 200, "{}", undone.body);
        assert!(undone.body.contains("Undone"), "{}", undone.body);
        assert_eq!(config(&s)["check_interval"], json!(90));
        // A save that changes nothing says so and writes nothing.
        let before = fs::read_to_string(s.state().join("config.json")).unwrap();
        let nothing = post(
            &server,
            "/settings/checking/save",
            &[("check_interval", "90")],
        );
        assert!(
            nothing.body.contains("Nothing changed."),
            "{}",
            nothing.body
        );
        assert_eq!(
            fs::read_to_string(s.state().join("config.json")).unwrap(),
            before
        );
        server.stop();
    }

    #[test]
    fn a_custom_interval_saved_once_stays_in_its_list_after_a_preset_is_picked() {
        let (_s, server) = started();
        for seconds in ["420", "300"] {
            let saved = post(
                &server,
                "/settings/checking/save",
                &[("check_interval", seconds)],
            );
            assert!(saved.body.contains("Saved."), "{}", saved.body);
        }
        let checking = page(&server, "/settings/checking").body;
        assert!(
            checking.contains(r#"<option value="420" title="">7 min</option>"#)
                && checking.contains(r#"<option value="other" hidden>Other</option>"#),
            "{checking}"
        );
        for seconds in ["7200", "3600"] {
            let saved = post(
                &server,
                "/settings/general/save",
                &[("merged_keep", seconds)],
            );
            assert!(saved.body.contains("Saved."), "{}", saved.body);
        }
        let general = page(&server, "/settings/general").body;
        assert!(
            general.contains(r#"<option value="7200" title="">2 h</option>"#),
            "{general}"
        );
        server.stop();
    }

    #[test]
    fn a_list_remembers_the_last_three_custom_values_and_never_the_after_hours_one() {
        let (_s, server) = started();
        for seconds in ["420", "450", "480", "510"] {
            post(
                &server,
                "/settings/checking/save",
                &[("check_interval", seconds), ("after_hours_interval", "540")],
            );
        }
        let checking = page(&server, "/settings/checking").body;
        let listed =
            |seconds: &str| checking.contains(&format!(r#"<option value="{seconds}" title="""#));
        assert!(
            !listed("420") && listed("450") && listed("480") && listed("510"),
            "{checking}"
        );
        // The after-hours list keeps the presets only.
        assert_eq!(
            checking.matches(r#"<option value="540""#).count(),
            0,
            "{checking}"
        );
        server.stop();
    }

    #[test]
    fn a_refused_save_from_under_advanced_opens_the_fold_and_writes_nothing() {
        let (s, server) = started();
        let before = fs::read_to_string(s.state().join("config.json")).unwrap();
        let refused = post(
            &server,
            "/settings/reviews/save",
            &[("auto_review.quiet_minutes", "abc")],
        );
        assert_eq!(refused.code, 200, "{}", refused.body);
        assert!(is_open(&refused.body), "{}", refused.body);
        assert!(
            refused
                .body
                .contains("a whole number of minutes, 0 or more"),
            "{}",
            refused.body
        );
        assert!(
            refused.body.contains(r#"value="abc""#),
            "what was typed stays"
        );
        assert_eq!(
            fs::read_to_string(s.state().join("config.json")).unwrap(),
            before
        );
        server.stop();
    }

    #[test]
    fn search_keeps_the_matching_fields_and_opens_the_fold_they_sit_in() {
        let (_s, server) = started();
        let found = page(&server, "/settings/reviews?find=Goes+first");
        assert_eq!(
            fields(&found.body),
            ["Goes first after waiting"],
            "{}",
            found.body
        );
        assert!(is_open(&found.body), "a match under Advanced opens it");
        assert!(
            found.body.contains("find=Goes%20first"),
            "the links keep the search"
        );
        assert!(found.body.contains(r#"<span class="hits">1</span>"#));

        let shown = page(&server, "/settings/general?find=theme");
        assert_eq!(fields(&shown.body), ["Theme"]);
        assert!(!is_open(&shown.body));
        let none = page(&server, "/settings/general?find=zzzz");
        assert!(
            none.body.contains("No setting here matches"),
            "{}",
            none.body
        );
        assert!(fields(&none.body).is_empty());
        server.stop();
    }

    #[test]
    fn a_search_for_auto_merge_or_squash_finds_the_merge_method() {
        let (_s, server) = started();
        for word in ["auto-merge", "squash"] {
            let found = page(&server, &format!("/settings/mine?find={word}"));
            assert_eq!(
                fields(&found.body),
                ["Merge my PRs with"],
                "{word}: {}",
                found.body
            );
        }
        let none = page(&server, "/settings/mine?find=zzzz");
        assert!(fields(&none.body).is_empty(), "{}", none.body);
        server.stop();
    }

    #[test]
    fn a_search_for_clone_finds_update_from_branch() {
        let (_s, server) = started();
        let found = page(&server, "/settings/advanced?find=clone");
        assert_eq!(
            fields(&found.body),
            ["Update from branch"],
            "{}",
            found.body
        );
        server.stop();
    }

    #[test]
    fn jira_waits_behind_one_line_until_it_is_connected() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "jira_site": "https://acme.example"}"#);
        world(&s);
        let server = Server::start(&s, &[]);
        for (section, line, gone) in [
            ("automation", "Your tickets", "Plan by itself"),
            ("tickets", "Jira moves", "tickets.jira_moves.start.status"),
        ] {
            let body = page(&server, &format!("/settings/{section}")).body;
            assert!(
                body.contains(&format!(
                    r#"class="field jira-line" id="{}""#,
                    line.to_lowercase().replace(' ', "-")
                )),
                "{section}: {body}"
            );
            assert!(body.contains("href=\"/settings/jira?t="), "{section}");
            assert!(!body.contains(gone), "{section}");
        }
        server.stop();

        s.jira_login();
        let server = Server::start(&s, &[]);
        let automation = page(&server, "/settings/automation").body;
        assert!(
            fields(&automation).contains(&"Plan by itself".to_string()),
            "{automation}"
        );
        assert!(fields(&automation).contains(&"Finish in Jira".to_string()));
        assert!(!automation.contains("field jira-line"));
        let tickets = page(&server, "/settings/tickets").body;
        assert!(
            tickets.contains(r#"name="tickets.jira_moves.start.status""#),
            "{tickets}"
        );
        server.stop();
    }

    #[test]
    fn jira_moves_has_the_hand_row() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "jira_site": "https://acme.example"}"#);
        world(&s);
        s.jira_login();
        let server = Server::start(&s, &[]);
        let tickets = page(&server, "/settings/tickets").body;
        assert!(
            tickets.contains(r#"name="tickets.jira_moves.hand.status""#),
            "{tickets}"
        );
        server.stop();
    }

    /// The headings and the field names of Automation under its fold, in the order drawn: a heading as `# Name`.
    fn fold_order(html: &str) -> Vec<String> {
        let fold = html
            .split_once("<details class=\"advanced\"")
            .expect("a fold")
            .1;
        let mut order = vec![];
        let mut rest = fold;
        while let Some(at) = rest.find(['a', 'd']) {
            rest = &rest[at..];
            if let Some(after) = rest.strip_prefix("agroup\">") {
                order.push(format!(
                    "# {}",
                    after.split('<').next().unwrap().replace("&#x27;", "'")
                ));
            } else if let Some(after) = rest.strip_prefix("data-name=\"") {
                order.push(after.split('"').next().unwrap().to_string());
            }
            rest = &rest[1..];
        }
        order
    }

    #[test]
    fn automation_under_the_fold_groups_its_switches_by_what_they_act_on() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "jira_site": "https://acme.example"}"#);
        world(&s);
        // Not connected: Finish in Jira waits behind the line, the rest keeps its heading.
        let server = Server::start(&s, &[]);
        let order = fold_order(&page(&server, "/settings/automation").body);
        assert_eq!(
            order,
            [
                "# Your tickets",
                "Ask for reviewers",
                "# Your PRs",
                "Post every reply",
                "Ask again after fixes",
                "Solve conflicts by itself",
                "# Teammates' PRs",
                "Suggest conflict fixes",
                "Look into failing checks",
            ],
            "not connected"
        );
        server.stop();

        s.jira_login();
        let server = Server::start(&s, &[]);
        let order = fold_order(&page(&server, "/settings/automation").body);
        assert_eq!(
            order,
            [
                "# Your tickets",
                "Finish in Jira",
                "Ask for reviewers",
                "# Your PRs",
                "Post every reply",
                "Ask again after fixes",
                "Solve conflicts by itself",
                "# Teammates' PRs",
                "Suggest conflict fixes",
                "Look into failing checks",
            ],
            "connected"
        );
        server.stop();
    }

    #[test]
    fn the_repos_and_groups_lists_keep_what_a_row_or_a_line_does_not_say() {
        let (s, server) = started();
        let saved = post(
            &server,
            "/settings/repos/save",
            &[
                ("repos.rows", "1"),
                ("repos.repo", "acme/orders"),
                ("repos.auto_review", "0"),
                ("repos.name", "orders"),
                ("repos.host", ""),
                ("repos.folder", ""),
                ("repos.rebase_check", ""),
                ("repos.repo", "acme/billing"),
                ("repos.auto_review", "0"),
                ("repos.auto_review", "1"),
                ("repos.name", ""),
                ("repos.host", ""),
                ("repos.folder", ""),
                ("repos.rebase_check", ""),
                ("groups", "team: @alice, bob"),
            ],
        );
        assert_eq!(saved.code, 200, "{}", saved.body);
        assert!(saved.body.contains("Saved."), "{}", saved.body);
        let after = config(&s);
        assert_eq!(
            after["repos"][0]["auto_review"],
            json!(false),
            "the repo's other keys stay"
        );
        assert_eq!(after["repos"][1]["repo"], json!("acme/billing"));
        assert_eq!(after["groups"], json!({"team": ["alice", "bob"]}));
        let again = page(&server, "/settings/repos").body;
        assert!(again.contains("team: alice, bob"), "{again}");
        server.stop();
    }

    #[test]
    fn a_config_that_does_not_read_shows_only_the_problem_and_undo() {
        let (s, server) = started();
        fs::write(s.state().join("config.json"), "{ not json").unwrap();
        let body = page(&server, "/settings/checking").body;
        assert!(body.contains("config.json does not parse"), "{body}");
        assert!(body.contains("id=\"undo-checking\""));
        assert!(!body.contains("id=\"form-checking\""), "no form to edit");
        assert!(fields(&body).is_empty());
        server.stop();
    }

    #[test]
    fn the_look_is_kept_in_the_pages_memory_and_not_in_config_json() {
        let (s, server) = started();
        let before = fs::read_to_string(s.state().join("config.json")).unwrap();
        // a pick of the tiles or the switch is kept at once with the app, as the page posts it; Save has no part in it
        let kept = server.api(
            "POST",
            "/api/ui",
            &json!({"theme": "cosmic", "motion": "reduce"}),
        );
        assert_eq!(kept.json()["ok"], true, "{}", kept.body);
        assert_eq!(
            fs::read_to_string(s.state().join("config.json")).unwrap(),
            before
        );
        let body = page(&server, "/settings/general").body;
        assert!(body.contains(r#"data-theme="cosmic""#), "{body}");
        assert!(body.contains(r#"data-current="cosmic""#), "{body}");
        assert!(
            body.contains(r#"data-look="motion" aria-label="Reduce animations" checked"#),
            "{body}"
        );
        // neither is a field of the form: a save sends neither
        assert!(
            !body.contains(r#"name="ui.theme""#) && !body.contains(r#"name="ui.motion""#),
            "{body}"
        );
        server.stop();
    }

    #[test]
    fn check_github_access_names_what_gh_cannot_read() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}, {"repo": "acme/gone", "name": "gone"}]}"#);
        world(&s);
        let server = Server::start(&s, &[]);
        assert!(page(&server, "/settings/github")
            .body
            .contains("Check GitHub access"));
        let reply = post(&server, "/settings/github/access", &[]);
        assert_eq!(reply.code, 200, "{}", reply.body);
        // the repo by its name (a slash is escaped), not by its key `repos.1`
        assert!(reply.body.contains("acme&#x2f;gone: "), "{}", reply.body);
        server.stop();

        s.config(CONFIG);
        let server = Server::start(&s, &[]);
        assert!(post(&server, "/settings/github/access", &[])
            .body
            .contains("GitHub access is fine"));
        server.stop();
    }

    /// Part 1 of "Settings in Rust": the page wears the dashboard's look and leads back to it.
    #[test]
    fn settings_wears_the_dashboards_look_and_leads_back_to_it() {
        let (_s, server) = started();
        let general = page(&server, "/settings/general");
        // the dashboard's stylesheet, as a link
        let link = format!(
            r#"<link rel="stylesheet" href="/look.css?t={}">"#,
            server.token
        );
        assert!(general.body.contains(&link), "{}", general.body);
        let look = page(&server, "/look.css");
        assert_eq!(look.code, 200, "{}", look.body);
        assert!(
            look.head.to_lowercase().contains("text/css"),
            "{}",
            look.head
        );
        for part in [
            "button.primary {",
            "button.linkbtn {",
            "summary::-webkit-details-marker",
            "header {",
        ] {
            assert!(look.body.contains(part), "the look has {part}");
        }
        assert!(
            look.body.contains("--space-m:"),
            "the look has the dashboard's tokens"
        );
        assert!(
            !general.body.contains("--space-m:"),
            "and the page does not copy them"
        );
        // the way back sits in the page's header
        let back = format!(r#"<a id="back-to-dashboard" href="/?t={}""#, server.token);
        assert!(general.body.contains(&back), "{}", general.body);
        assert!(general.body.contains("<header"), "{}", general.body);
        // a plain button is the look's own (button.css styles `button` itself), and no page draws a marker of its own
        assert!(
            look.body.contains("button, a.button { font: inherit;"),
            "the base button"
        );
        let sent = [("title", "Reviews of mine")];
        let saved = post(&server, "/settings/general/save", &sent);
        assert_eq!(saved.code, 200, "{}", saved.body);
        for html in [
            &general.body,
            &saved.body,
            &page(&server, "/settings/claude").body,
        ] {
            assert!(
                !html.contains('▸') && !html.contains('▶'),
                "a marker of its own"
            );
            assert!(html.contains("<button"), "the page has buttons to style");
        }
        server.stop();
    }

    #[test]
    fn generals_name_field_is_shown_first_and_instructions_are_in_claude_code() {
        let (s, server) = started();
        let general = page(&server, "/settings/general");
        let shown = general
            .body
            .split("<details class=\"advanced\"")
            .next()
            .unwrap();
        assert!(
            shown.contains("name=\"title\""),
            "the name is not under Advanced: {shown}"
        );
        let sent = [("title", "Reviews of mine")];
        assert_eq!(post(&server, "/settings/general/save", &sent).code, 200);
        assert_eq!(config(&s)["title"], "Reviews of mine");

        // Claude Code holds the instructions (its Advanced fold) and says so; Tickets does not
        let claude = page(&server, "/settings/claude");
        assert_eq!(
            fields(&claude.body).len(),
            fields(&claude.body)
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
        );
        assert!(fields(&claude.body).contains(&"Your instructions".to_string()));
        assert!(claude.body.contains(r#"id="your-instructions""#));
        assert!(claude.body.contains(
        "The skills Claude works with, what a session you open yourself gets, and your instructions for PR Watch's sessions on your tickets"
    ));
        let tickets = page(&server, "/settings/tickets");
        assert!(!fields(&tickets.body).contains(&"Your instructions".to_string()));
        assert!(
            !tickets.body.contains("Your instructions"),
            "{}",
            tickets.body
        );
        // the search lands in Claude Code with the row shown and its fold open
        let found = page(&server, "/settings/claude?find=instructions");
        assert_eq!(fields(&found.body), ["Your instructions"], "{}", found.body);
        assert!(is_open(&found.body));
        let elsewhere = page(&server, "/settings/tickets?find=instructions");
        assert!(
            elsewhere.body.contains("No setting here matches"),
            "{}",
            elsewhere.body
        );
        assert!(
            elsewhere.body.contains(&format!(
                r#"href="/settings/claude?t={}&amp;find=instructions""#,
                server.token
            )),
            "Claude Code is in the list with a hit: {}",
            elsewhere.body
        );
        server.stop();
    }

    #[test]
    fn open_groups_up_to_waits_for_jira_and_a_save_without_it_keeps_the_saved_status() {
        let s = Sandbox::new(PRW);
        s.config(
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "jira_site": "https://acme.example",
        "tickets": {"open_up_to": "Ready to Test"}}"#,
    );
        world(&s);
        let server = Server::start(&s, &[]);
        let tickets = page(&server, "/settings/tickets").body;
        assert!(
            !tickets.contains(r#"name="tickets.open_up_to""#),
            "not drawn until Jira is connected: {tickets}"
        );
        let saved = post(
            &server,
            "/settings/tickets/save",
            &[
                ("tickets.testing_statuses", ""),
                ("tickets.at_once", "2"),
                ("tickets.remind_hours", "4"),
                ("tickets_dir", "~/tickets"),
            ],
        );
        assert_eq!(saved.code, 200, "{}", saved.body);
        let kept = config(&s);
        assert_eq!(kept["tickets"]["at_once"], 2, "{kept}");
        assert_eq!(kept["tickets"]["open_up_to"], "Ready to Test", "{kept}");
        server.stop();
    }
}

mod settings_rows {
    //! Settings' rows (part 2 of "Settings in Rust"), end to end: `prw` runs as a program in the sandbox with the fake gh.
    //! Each repo is a row (Auto review, Short name, Host, Local folder, Auto-rebase check), each kind of session has a Model
    //! and an Effort row, a repo is found by search, and Phone shows its address, Copy, QR and what blocks it. What a row
    //! saves is what the old Save wrote for the same input (bin/settings/save.py and savecheck.py at v1.272.0).
    use crate::common;

    use std::fs;

    use common::pages::{page, post};
    use common::server::Server;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const LIST: &str =
        "user/repos?per_page=100&sort=pushed&affiliation=owner,collaborator,organization_member";
    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders", "auto_review": false, "review_level": "comments"}], "check_interval": 90}"#;
    /// What a list of repos answers: one `owner/name<TAB>private` line each.
    const SEEN: &str = "acme/orders\tfalse\nacme/billing\ttrue\nother/ledger\tfalse\n";
    /// Save asks gh for each host's login and each repo at once, each call within gh's 20 s. The fake answers at once, but
    /// in a loaded full run a start can take longer and the save is refused: here the limit is 50 s, within the client's 60.
    const GH_LIMIT: (&str, &str) = ("PRW_GH_LIMIT_MS", "50000");

    fn started() -> (Sandbox, Server) {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        s.world(
            &json!({"answers": [
                {"args": ["api", "user"], "stdout": "me\n"},
                {"args": ["api", LIST], "stdout": SEEN},
                {"args": ["api", "repos/acme/orders"], "stdout": "{\"n\": \"acme/orders\"}"},
                {"args": ["api", "repos/acme/billing"], "stdout": "{\"n\": \"acme/billing\"}"},
            ]})
            .to_string(),
        );
        let server = Server::start(&s, &[GH_LIMIT]);
        (s, server)
    }

    fn config(s: &Sandbox) -> Value {
        serde_json::from_str(&fs::read_to_string(s.state().join("config.json")).unwrap()).unwrap()
    }

    /// One repo's fields as the page posts them: the hidden repo, Auto review (off first, on when ticked) and the details.
    fn row<'a>(repo: &'a str, review: bool, details: [&'a str; 4]) -> Vec<(&'static str, &'a str)> {
        let mut sent = vec![("repos.repo", repo), ("repos.auto_review", "0")];
        if review {
            sent.push(("repos.auto_review", "1"));
        }
        sent.extend(
            [
                "repos.name",
                "repos.host",
                "repos.folder",
                "repos.rebase_check",
            ]
            .into_iter()
            .zip(details),
        );
        sent
    }

    fn rows<'a>(list: Vec<Vec<(&'static str, &'a str)>>) -> Vec<(&'static str, &'a str)> {
        let mut sent = vec![("repos.rows", "1")];
        sent.extend(list.into_iter().flatten());
        sent
    }

    #[test]
    fn each_repo_is_a_row_with_its_details_and_the_list_has_a_search() {
        let (_s, server) = started();
        let html = page(&server, "/settings/repos").body;
        assert!(
            !html.contains("<textarea id=\"f-repos\""),
            "no plain text area for repos"
        );
        for field in [
            "repos.repo",
            "repos.auto_review",
            "repos.name",
            "repos.host",
            "repos.folder",
            "repos.rebase_check",
        ] {
            assert!(
                html.contains(&format!("name=\"{field}\"")),
                "{field}: {html}"
            );
        }
        for label in [
            "Auto review",
            "Short name",
            "Host",
            "Local folder",
            "Auto-rebase check",
        ] {
            assert!(html.contains(label), "{label}");
        }
        // saved as off: the switch is not ticked
        assert!(
        !html.contains(
            "name=\"repos.auto_review\" value=\"1\" aria-label=\"Auto review acme/orders\" checked"
        ),
        "{html}"
    );
        assert!(html.contains("id=\"repo-find\"") && html.contains("id=\"repo-add\""));
        assert!(
            html.contains("id=\"repo-blank\""),
            "a blank row to add from"
        );
        server.stop();
    }

    #[test]
    fn a_repo_row_saves_the_keys_the_old_save_wrote() {
        let (s, server) = started();
        let work = s.home().join("orders-clone");
        fs::create_dir_all(work.join(".git")).unwrap();
        let work = work.to_string_lossy().into_owned();
        let sent = rows(vec![
            // Auto review on again (no key written), a short name, a host, a folder, a check
            row(
                "acme/orders",
                true,
                ["ord", "ghe.example", &work, "make test"],
            ),
            // a repo added: only its name is written
            row("acme/billing", true, ["", "", "", ""]),
        ]);
        let saved = post(&server, "/settings/repos/save", &sent);
        assert_eq!(saved.code, 200, "{}", saved.body);
        assert!(saved.body.contains("Saved."), "{}", saved.body);
        let after = config(&s);
        assert_eq!(
            after["repos"],
            json!([
                {"repo": "acme/orders", "name": "ord", "review_level": "comments", "auto_rebase": {"check": "make test"},
                 "folder": work, "host": "ghe.example"},
                {"repo": "acme/billing", "name": "billing"},
            ])
        );

        // Auto review off writes `false`; a host equal to the default is not written; a cleared check and folder go
        let sent = rows(vec![
            row("acme/orders", false, ["ord", "github.com", "", ""]),
            row("acme/billing", true, ["", "", "", ""]),
        ]);
        assert!(post(&server, "/settings/repos/save", &sent)
            .body
            .contains("Saved."));
        assert_eq!(
            config(&s)["repos"][0],
            json!({"repo": "acme/orders", "name": "ord", "review_level": "comments", "auto_review": false})
        );

        // Stop watching one: it is gone from the list, the other stays
        let sent = rows(vec![row("acme/billing", true, ["", "", "", ""])]);
        assert!(post(&server, "/settings/repos/save", &sent)
            .body
            .contains("Saved."));
        assert_eq!(
            config(&s)["repos"],
            json!([{"repo": "acme/billing", "name": "billing"}])
        );
        server.stop();
    }

    #[test]
    fn a_repo_row_that_breaks_a_rule_is_refused_under_its_row_and_nothing_is_written() {
        let (s, server) = started();
        let before = fs::read_to_string(s.state().join("config.json")).unwrap();
        let nowhere = s.home().join("not-a-clone");
        let nowhere = nowhere.to_string_lossy().into_owned();
        let cases = [
            (
                row("acme/orders", true, ["orders", "", &nowhere, ""]),
                "is not a git folder",
                "folder",
            ),
            (
                row("acme/orders", true, ["bad name!", "", "", ""]),
                "short name must be unique",
                "name",
            ),
            (
                row("acme/orders", true, ["orders", "not a host", "", ""]),
                "host must be a host name",
                "host",
            ),
            (
                row("orders", true, ["orders", "", "", ""]),
                "owner/name",
                "",
            ),
        ];
        for (one, said, _) in cases {
            let refused = post(&server, "/settings/repos/save", &rows(vec![one]));
            assert_eq!(refused.code, 200, "{}", refused.body);
            assert!(refused.body.contains(said), "{said}: {}", refused.body);
            assert!(refused.body.contains("id=\"e-repo-0\""), "{}", refused.body);
            assert!(
                refused.body.contains("rdetails\" open") || said == "owner/name",
                "details open: {}",
                refused.body
            );
        }
        // no repo left is refused too
        let none = post(&server, "/settings/repos/save", &rows(vec![]));
        assert!(none.body.contains("add at least one repo"), "{}", none.body);
        assert_eq!(
            fs::read_to_string(s.state().join("config.json")).unwrap(),
            before
        );
        server.stop();
    }

    #[test]
    fn the_search_finds_your_repos_by_name_and_a_failed_ask_says_why() {
        let (_s, server) = started();
        let found = page(&server, "/settings/repos/search?q=bill").body;
        assert!(found.contains("data-repo=\"acme&#x2f;billing\""), "{found}");
        assert!(found.contains("private"), "{found}");
        assert!(
            !found.contains("acme/orders") && !found.contains("other/ledger"),
            "{found}"
        );
        let none = page(&server, "/settings/repos/search?q=").body;
        assert!(!none.contains("data-repo"), "{none}");
        server.stop();

        // gh cannot list: the reason is shown
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        s.world(&json!({"answers": [{"args": ["api", LIST], "code": 1, "stderr": "HTTP 401: Bad credentials"}]}).to_string());
        let server = Server::start(&s, &[]);
        let said = page(&server, "/settings/repos/search?q=bill").body;
        assert!(said.contains("Bad credentials"), "{said}");
        server.stop();
    }

    #[test]
    fn a_search_that_finds_nothing_says_so_and_how_to_add_the_repo() {
        let (_s, server) = started();
        let nothing = page(&server, "/settings/repos/search?q=zzz").body;
        assert!(nothing.contains("No repo of yours has"), "{nothing}");
        assert!(nothing.contains("zzz"), "{nothing}");
        assert!(!nothing.contains("data-repo"), "{nothing}");
        // a search that finds one, and an empty box, say nothing of it
        for asked in ["bill", ""] {
            let said = page(&server, &format!("/settings/repos/search?q={asked}")).body;
            assert!(!said.contains("No repo of yours"), "{asked:?}: {said}");
        }
        server.stop();

        // gh cannot list: only the reason is shown, never "no repo"
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        s.world(&json!({"answers": [{"args": ["api", LIST], "code": 1, "stderr": "HTTP 401: Bad credentials"}]}).to_string());
        let server = Server::start(&s, &[]);
        let said = page(&server, "/settings/repos/search?q=zzz").body;
        assert!(said.contains("Bad credentials"), "{said}");
        assert!(!said.contains("No repo of yours"), "{said}");
        server.stop();
    }

    const KINDS: [&str; 10] = [
        "full",
        "recheck",
        "mine_first",
        "mine_recheck",
        "description",
        "conflict",
        "checks",
        "channel",
        "planning",
        "building",
    ];

    #[test]
    fn each_kind_of_session_has_a_model_and_an_effort_row_saved_under_its_own_key() {
        let (s, server) = started();
        let html = page(&server, "/settings/reviews").body;
        for kind in KINDS {
            for field in ["model", "effort"] {
                assert!(
                    html.contains(&format!("name=\"auto_review.models.{kind}.{field}\"")),
                    "{kind} {field}"
                );
            }
        }
        for label in [
            "Full review of others' PRs",
            "Failing-check pass",
            "Planning a ticket",
            "Building a ticket",
        ] {
            assert!(
                html.contains(&label.replace('\'', "&#x27;")) || html.contains(label),
                "{label}"
            );
        }
        assert!(
            html.contains("Default · Opus 5.5")
                && html.contains("Default · Claude Code&#x27;s")
                && html.contains("Fable")
                && html.contains("Extra high")
        );

        // posted as the page does, the unchanged rows at "default": only the two changed are written
        let mut sent: Vec<(String, &str)> = Vec::new();
        for kind in KINDS {
            let (model, effort) = match kind {
                "conflict" => ("opus", "high"),
                "planning" => ("sonnet", "default"),
                _ => ("default", "default"),
            };
            sent.push((format!("auto_review.models.{kind}.model"), model));
            sent.push((format!("auto_review.models.{kind}.effort"), effort));
        }
        let sent: Vec<(&str, &str)> = sent.iter().map(|(k, v)| (k.as_str(), *v)).collect();
        let saved = post(&server, "/settings/reviews/save", &sent);
        assert!(saved.body.contains("Saved."), "{}", saved.body);
        let models = config(&s)["auto_review"]["models"].clone();
        assert_eq!(
            models["conflict"],
            json!({"model": "opus", "effort": "high"})
        );
        assert_eq!(models["planning"]["model"], json!("sonnet"));
        assert!(
            models["full"].is_null(),
            "an unchanged kind keeps Claude Code's own: {models}"
        );
        // what a session reads for them (Claude Code's own for a row left at default)
        let again = page(&server, "/settings/reviews").body;
        assert!(
            again.contains("<option value=\"opus\" selected>Opus</option>"),
            "{again}"
        );
        server.stop();
    }

    /// A Wi-Fi network this computer is on, as `PRW_NETWORK` names it.
    const WIFI: &str = r#"{"ip": "::1", "cidr": "::1/128", "kind": "Wi-Fi", "local_name": ""}"#;

    /// A server whose local network is `network` (the JSON `PRW_NETWORK` stands for), and that lets this computer in as a phone.
    fn phone_server(s: &Sandbox, network: &str) -> Server {
        let file = s.state().join("network.json");
        fs::write(&file, network).unwrap();
        let file = file.to_string_lossy();
        Server::start(
            s,
            &[("PRW_NETWORK", &file), ("PRW_PHONE_CLIENTS", "::1/128")],
        )
    }

    #[test]
    fn phone_shows_its_address_copy_and_qr_when_on_and_what_blocks_it_when_not() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let server = phone_server(&s, WIFI);
        let off = page(&server, "/settings/phone").body;
        assert!(
            off.contains("id=\"phone-box\"") && !off.contains("id=\"phone-url\""),
            "{off}"
        );

        let on = post(&server, "/settings/phone/switch", &[("on", "1")]);
        assert_eq!(on.code, 200, "{}", on.body);
        assert!(
            on.body.contains("id=\"phone-url\"")
                && on.body.contains(&format!("t={}", server.token)),
            "{}",
            on.body
        );
        assert!(on.body.contains("id=\"phone-copy\""), "{}", on.body);
        assert!(on.body.contains("<svg"), "the QR code: {}", on.body);
        assert!(on.body.contains("Listening on"), "{}", on.body);
        assert_eq!(config(&s)["phone_access"], json!(true));
        assert!(page(&server, "/settings/phone")
            .body
            .contains("id=\"phone-url\""));

        let off = post(&server, "/settings/phone/switch", &[("on", "0")]);
        assert!(!off.body.contains("id=\"phone-url\""), "{}", off.body);
        assert_eq!(config(&s)["phone_access"], json!(false));
        server.stop();

        // no network: the switch says what blocks it and nothing changes
        let server = phone_server(&s, r#"{"ip": ""}"#);
        let blocked = post(&server, "/settings/phone/switch", &[("on", "1")]);
        assert!(
            blocked.body.contains("no Wi-Fi or network address"),
            "{}",
            blocked.body
        );
        assert!(!blocked.body.contains("id=\"phone-url\""));
        assert_eq!(config(&s)["phone_access"], json!(false));
        server.stop();
    }

    #[test]
    fn a_refused_phone_switch_keeps_its_reason_until_the_next_press() {
        const ASKS_AGAIN: &str = "hx-trigger=\"every 5s\"";
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        // no network: the box with the reason stops asking for its state, which would draw it again without the reason
        let server = phone_server(&s, r#"{"ip": ""}"#);
        let refused = post(&server, "/settings/phone/switch", &[("on", "1")]);
        assert!(
            refused.body.contains("no Wi-Fi or network address"),
            "{}",
            refused.body
        );
        assert!(!refused.body.contains(ASKS_AGAIN), "{}", refused.body);
        server.stop();

        // on: it follows the listener, and has the red line a press with no answer writes into
        let server = phone_server(&s, WIFI);
        let on = post(&server, "/settings/phone/switch", &[("on", "1")]);
        assert!(on.body.contains(ASKS_AGAIN), "{}", on.body);
        assert!(
            on.body.contains("class=\"err\" role=\"alert\""),
            "{}",
            on.body
        );
        // off: nothing to follow
        let off = post(&server, "/settings/phone/switch", &[("on", "0")]);
        assert!(!off.body.contains(ASKS_AGAIN), "{}", off.body);
        server.stop();
    }
}

mod settings_screens {
    //! The controls the old Settings dialog had and /settings lacked (the switch, part 7), end to end: `prw serve` runs as a
    //! program in the sandbox. Team presets get their editor (New, New from your config, Edit, Duplicate, Delete),
    //! Reference repos show when they were fetched and have Fetch now, Usage shows your plan's numbers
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
    fn team_presets_are_made_edited_copied_and_deleted_on_settings() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let install = s.root().join("install");
        fs::create_dir_all(install.join("dashboard")).unwrap();
        fs::write(install.join("dashboard/index.html"), "<html></html>").unwrap();
        fs::write(
            s.state().join("presets.json"),
            json!({"presets": [{"title": "Core", "host": "github.com", "jira_team": "CORE", "check_interval": 120,
                "repos": [{"repo": "acme/extra", "name": "extra", "auto_review": true}]}]})
            .to_string(),
        )
        .unwrap();
        let dir = install.join("dashboard").to_string_lossy().into_owned();
        let server = Server::start(&s, &[("PRW_PAGE_DIR", &dir)]);

        // the section lists the preset of yours with the buttons of the editor, and no built-in tag
        let repos = server.page("/settings/repos").body;
        for needed in ["Core", "New preset", "New from your config", "Duplicate"] {
            assert!(repos.contains(needed), "{needed}: {repos}");
        }
        assert!(!repos.contains("built-in · "), "{repos}");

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
        let mine = saved(&s)["presets"][1].clone();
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
            2,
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
        assert_eq!(saved(&s)["presets"][1]["jira_team"], "NEW");
        assert_eq!(
            saved(&s)["presets"][1]["repos"].as_array().unwrap().len(),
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
            saved(&s)["presets"][1]["jira_team"],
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
        assert_eq!(saved(&s)["presets"][1]["jira_team"], "LATE");

        // Duplicate one of yours: a new editor titled as a copy; New from your config: your repos, hours and team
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

        // Delete: yours go from the file; a title that is not there is told, and nothing offers Hide or Restore
        let gone = server.form(&format!("{PRESETS}/delete"), &[("title", "Mine")]);
        assert!(gone.body.contains("Deleted Mine"), "{}", gone.body);
        assert_eq!(saved(&s)["presets"].as_array().unwrap().len(), 1);
        let last = server.form(&format!("{PRESETS}/delete"), &[("title", "Core")]);
        assert!(last.body.contains("Deleted Core"), "{}", last.body);
        assert_eq!(saved(&s)["presets"], json!([]));
        let repos = server.page("/settings/repos").body;
        assert!(
            !repos.contains("Hide") && !repos.contains("/presets/restore"),
            "{repos}"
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
            jira_with_create(&[common::chatworld::story("PRJ-2121", "Add the void flag")]);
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
            common::jiraworld::base(&[common::chatworld::story("PRJ-2121", "Add the void flag")]);
        // the first read (the check's) gets the list, each later one is refused
        routes.push((
            "GET /rest/api/3/project/PRJ/statuses".into(),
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
}

mod settings_stylesheet {
    //! Settings wears its look: the page's security rule lets the stylesheet it links load. End to end: `prw serve` runs as
    //! a program in the sandbox with the fake gh.
    use crate::common;

    use common::server::{Reply, Server};
    use common::PRW;
    use testkit::Sandbox;

    fn header(reply: &Reply, name: &str) -> String {
        let prefix = format!("{name}:");
        reply
            .head
            .lines()
            .find(|line| line.to_ascii_lowercase().starts_with(&prefix))
            .map(|line| line[prefix.len()..].trim().to_string())
            .unwrap_or_default()
    }

    #[test]
    fn the_security_rule_lets_the_stylesheet_the_page_links_load() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": []}"#);
        let server = Server::start(&s, &[]);
        let page = server.page("/settings/general");
        let href = page
            .body
            .split("rel=\"stylesheet\" href=\"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .expect("the page links a stylesheet")
            .to_string();
        assert!(href.starts_with('/'), "own server: {href}");
        let rule = header(&page, "content-security-policy");
        let style_src = rule
            .split(';')
            .find(|part| part.trim().starts_with("style-src"))
            .expect("the rule has a style-src");
        assert!(style_src.contains("'self'"), "style-src: {style_src}");
        let sheet = server.get(&href);
        assert_eq!(sheet.code, 200);
        assert!(header(&sheet, "content-type").starts_with("text/css"));
    }
}

mod settings_tools {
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

    #[test]
    fn a_save_of_one_rule_keeps_the_other_rules_and_the_reviewer_group() {
        let s = Sandbox::new(PRW);
        s.config(
            r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api", "reviewer_group": "mobile"}],
 "groups": {"mobile": ["bo", "bea"]},
 "rules": [{"group": "mobile", "review_level": "full"}, {"author": "bo", "review_level": "comments"}]}"#,
        );
        s.world(
            &json!({"answers": [
                {"args": ["api", "user"], "stdout": "me\n"},
                {"args": ["api", "repos/acme/api"], "stdout": "{\"n\": \"x\"}"},
            ]})
            .to_string(),
        );
        let server = Server::start(&s, &[]);
        let mut fields = rows(&[
            ["", "bo", "full", "", "", ""],
            ["", "mobile", "full", "", "", ""],
        ]);
        fields.push(("find", ""));
        let saved = post(&server, "/settings/repos/save", &fields);
        assert_eq!(saved.code, 200, "{}", saved.body);
        let after = config(&s);
        let level = |who: &str| {
            let rule = after["rules"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["group"] == who || r["author"] == who);
            rule.map(|r| r["review_level"].clone())
        };
        assert_eq!(level("mobile"), Some(json!("full")), "{after}");
        assert_eq!(level("bo"), Some(json!("full")), "{after}");
        assert_eq!(after["repos"][0]["reviewer_group"], "mobile", "{after}");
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
            html.contains("Repo + author")
                && html.contains("Authors")
                && html.contains("Each repo")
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
        fs::create_dir_all(install.join("dashboard")).unwrap();
        fs::write(install.join("dashboard/index.html"), "<html></html>").unwrap();
        fs::write(
            s.state().join("presets.json"),
            json!({"presets": [{"title": "Core", "host": "github.com", "jira_team": "CORE", "check_interval": 120,
                "repos": [{"repo": "acme/extra", "name": "extra", "auto_review": true}]}]})
            .to_string(),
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
}

mod settings_undo_key {
    //! Two pieces of the Settings page that read the server's markup and need no browser (the maintainer, 2026-11-05):
    //! the key of the Effective settings and Undo last save's list.
    use crate::common;

    use common::server::Server;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}, {"repo": "acme/web", "name": "web"}],
 "groups": {"mobile": ["bo", "bea"]}, "check_interval": 300,
 "rules": [{"repo": "web", "review_level": "none"}, {"group": "mobile", "review_level": "full", "auto_approve": true}, {"author": "bo", "review_level": "comments"}]}"#;

    /// gh reads the watched repos and says who you are, so a save passes its checks.
    fn world(s: &Sandbox) {
        let repo = |name: &str| json!({"args": ["api", format!("repos/acme/{name}")], "stdout": "{\"n\": \"x\"}"});
        s.world(
        &json!({"answers": [{"args": ["api", "user"], "stdout": "me\n"}, repo("api"), repo("web")]}).to_string(),
    );
    }

    fn started() -> (Sandbox, Server) {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        world(&s);
        let server = Server::start(&s, &[]);
        (s, server)
    }

    #[test]
    fn the_key_of_the_effective_settings_lists_only_when_you_ask_where_a_cell_says_it() {
        let key = |config: &str| {
            let s = Sandbox::new(PRW);
            s.config(config);
            world(&s);
            let server = Server::start(&s, &[]);
            let html = server.page("/settings/repos").body;
            let key = html
                .split("class=\"g-key\"")
                .nth(1)
                .expect("the key is drawn");
            key.split("</div>").next().unwrap().to_string()
        };
        assert!(
            !key(CONFIG).contains("Only when you ask"),
            "no cell says it"
        );
        // api's Auto review switch is off: its cells say Only when you ask
        let off = CONFIG.replace(
            r#"{"repo": "acme/api", "name": "api"}"#,
            r#"{"repo": "acme/api", "name": "api", "auto_review": false}"#,
        );
        let key = key(&off);
        assert!(key.contains("Only when you ask"), "a cell says it: {key}");
        assert_eq!(key.matches("Only when you ask").count(), 1, "{key}");
    }

    #[test]
    fn undo_last_save_lists_what_it_changes_back_and_asks_with_a_red_button() {
        let (s, server) = started();
        // nothing earlier to go back to: greyed, with why, no list
        let none = server.page("/settings/checking").body;
        assert!(
            none.contains("id=\"undo-checking\" disabled title=\"No earlier save to go back to.\""),
            "{none}"
        );
        let list = server.page("/settings/checking/undo");
        assert_eq!(list.code, 200, "{}", list.body);
        assert!(
            !list.body.contains("Undo these changes"),
            "a dialog that lists nothing is never shown: {}",
            list.body
        );
        // a save, then the list
        let origin = format!("http://127.0.0.1:{}", server.port);
        let saved = server.ask(
            "POST",
            &format!("/settings/checking/save?t={}", server.token),
            &[
                ("Origin", origin.as_str()),
                ("HX-Request", "true"),
                ("Content-Type", "application/x-www-form-urlencoded"),
            ],
            "find=&check_interval=900",
        );
        assert!(saved.body.contains("Saved."), "{}", saved.body);
        let page = server.page("/settings/checking").body;
        assert!(
            page.contains("hx-get=\"/settings/checking/undo?t="),
            "the button asks for the list first: {page}"
        );
        assert!(!page.contains("hx-confirm"), "no plain confirm: {page}");
        let list = server.page("/settings/checking/undo");
        let body = list.body;
        for needed in [
            "Undo the last save?",
            "Only these change:",
            "<b>Checking · Check PRs every</b>: 15 min → 5 min",
            "<code class=\"ukey\">check_interval</code>",
            "class=\"danger\"",
            "Undo these changes",
            "name=\"mark\"",
        ] {
            assert!(body.contains(needed), "{needed}: {body}");
        }
        assert!(
            !body.contains("Notifications"),
            "only what differs is listed: {body}"
        );
        let mark = body
            .split("name=\"mark\" value=\"")
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap()
            .to_string();
        // the file moves on after the list was shown: nothing is put back
        let config = s.state().join("config.json");
        let mut now: Value =
            serde_json::from_str(&std::fs::read_to_string(&config).unwrap()).unwrap();
        now["check_interval"] = json!(1800);
        std::fs::write(&config, now.to_string()).unwrap();
        let refused = server.ask(
            "POST",
            &format!("/settings/checking/undo?t={}&mark={mark}", server.token),
            &[
                ("Origin", origin.as_str()),
                ("HX-Request", "true"),
                ("Content-Type", "application/x-www-form-urlencoded"),
            ],
            "",
        );
        assert!(
            refused.body.contains("Settings changed since Undo opened"),
            "{}",
            refused.body
        );
        assert_eq!(
            serde_json::from_str::<Value>(&std::fs::read_to_string(&config).unwrap()).unwrap()
                ["check_interval"],
            1800
        );
    }
}

mod settings_usage_ux {
    //! Settings › Usage shows the limits a Save will write. Ticking "Read my plan's usage" with no limit set saves Week 20 %
    //! and both stops at 90 % (`prw_settings::apply`). The page names the same numbers on its lists (`data-start`), and its
    //! script fills the lists with them at the tick, so the lists never say "No limit" and "Off" over a Save that writes
    //! limits. A search that draws only some of the lists names none: a fill of some would make Save skip the others. The
    //! script's fill itself has no test: page tests are parked.
    use crate::common;

    use std::fs;

    use common::server::Server;
    use common::usageworld::world;
    use common::World;
    use serde_json::{json, Value};

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    const LIMITS: [&str; 4] = ["week", "stop_week", "stop_window", "window"];

    /// The list of the limit `limit` as the page draws it, from its tag to its end.
    fn list_of<'a>(html: &'a str, limit: &str) -> Option<&'a str> {
        let from = html.find(&format!("<select id=\"f-usage_{limit}\""))?;
        Some(&html[from..from + html[from..].find("</select>")?])
    }

    /// What that list fills itself with at the tick, if anything. The number is one of the list's own choices.
    fn start_of(html: &str, limit: &str) -> Option<i64> {
        let list = list_of(html, limit).unwrap_or_else(|| panic!("no list for {limit}: {html}"));
        let tag = &list[..list.find('>').expect("the tag's end")];
        let number = tag.split("data-start=\"").nth(1)?.split('"').next()?;
        assert!(
            list.contains(&format!("<option value=\"{number}\"")),
            "the list can show its start: {list}"
        );
        Some(number.parse().expect("a number"))
    }

    #[test]
    fn the_lists_name_the_limits_the_read_starts_with_and_save_writes_the_same() {
        let w = World::new(CONFIG);
        world(&w); // gh answers for the login and the repo, so the save is not refused
        let server = Server::start(&w.s, &[]);
        let html = server.page("/settings/usage").body;
        let shown = LIMITS.map(|limit| start_of(&html, limit));
        assert_eq!(shown, [Some(20), Some(90), Some(90), None]);
        assert!(
            html.contains("picks Week 20 % and both stops at 90 %."),
            "the switch's help names the same numbers: {html}"
        );

        // a search draws the Week list without the stops: no list names a start, so Save still picks all three
        let found = server.page("/settings/usage?find=plan").body;
        assert!(list_of(&found, "stop_week").is_none(), "{found}");
        assert_eq!(start_of(&found, "week"), None, "{found}");

        let form = json!({"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "usage": {"read": true}});
        let saved = server
            .api("POST", "/api/config", &json!({"config": form}))
            .json();
        assert_eq!(saved["ok"], true, "{saved}");
        let config: Value =
            serde_json::from_str(&fs::read_to_string(w.s.state().join("config.json")).unwrap())
                .unwrap();
        let written = LIMITS.map(|limit| config["usage"][limit].as_i64());
        assert_eq!(written, shown, "the page shows what Save writes: {config}");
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

mod confirm_dangerous {
    //! The plain tests of `confirm_dangerous` that `chrome.rs` held: no browser runs here.
    use crate::common;
    use common::server::Server;
    use common::PRW;
    use serde_json::json;
    use std::fs;
    use std::path::{Path, PathBuf};
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}]}"#;

    fn started() -> (Sandbox, Server) {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let server = Server::start(&s, &[]);
        (s, server)
    }

    /// The Save press does not wait for the check as you type, so the button may hold no question yet: the server asks then.
    #[test]
    fn a_save_that_turns_auto_merge_on_with_no_answer_saves_nothing_and_asks() {
        let (s, server) = started();
        // what Save's check of the config asks GitHub
        s.world(
            &json!({"answers": [
                {"args": ["api", "user"], "stdout": "me\n"},
                {"args": ["api", "repos/acme/api"], "stdout": "{\"n\": \"acme/api\"}"},
            ]})
            .to_string(),
        );
        let config = || fs::read_to_string(s.state().join("config.json")).unwrap();
        let saved = server.form("/settings/automation/save", &[("auto_merge.on", "1")]);
        assert!(
            saved
                .body
                .contains(r#"hx-confirm="Merge your approved PRs by itself?""#),
            "{}",
            saved.body
        );
        assert!(!config().contains("auto_merge"), "{}", config());
        let agreed = server.form(
            "/settings/automation/save",
            &[("auto_merge.on", "1"), ("sure", "1")],
        );
        assert!(agreed.body.contains("Saved."), "{}", agreed.body);
        let kept: serde_json::Value = serde_json::from_str(&config()).unwrap();
        assert_eq!(kept["auto_merge"]["on"], true, "{kept}");
    }

    fn repo() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn scripts(dir: &Path, found: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                scripts(&path, found);
            } else if path.extension().is_some_and(|e| e == "js") {
                found.push(path);
            }
        }
    }

    /// A file of `dashboard/ui` that draws a button with the class `danger` (not a dialog's `danger: true`, not
    /// `dangerouslySetInnerHTML`).
    fn draws_a_danger_button(text: &str) -> bool {
        text.lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .any(|line| {
                line.match_indices("danger").any(|(at, _)| {
                    let (before, after) = (&line[..at], &line[at + 6..]);
                    let class = before
                        .rfind("class=")
                        .is_some_and(|c| !before[c..].contains('>'))
                        || before.trim_end().ends_with("\"linkbtn")
                        || before.ends_with(' ') && before.contains("\"linkbtn");
                    class && !after.starts_with(':') && !after.starts_with("ously")
                })
            })
    }

    /// Where a file's danger buttons are bound to their ask when it is not the file itself (checked: that file asks).
    const BOUND_ELSEWHERE: &[(&str, &str)] = &[
        // the card's Stop is bound by groupCard.bind, which asks "Stop the session on KEY?" first
        ("ui/minecard/minecard.js", "ui/groupcard/groupcard.js"),
        // the power button asks "Shut down?" in the page
        ("ui/shell/shell.js", "index.html"),
    ];

    #[test]
    fn every_danger_button_in_the_page_is_bound_to_an_ask() {
        let mut files = vec![];
        scripts(&repo().join("dashboard/ui"), &mut files);
        let asks = |text: &str| {
            text.contains("await ask(") || text.contains("= ask(") || text.contains("return ask(")
        };
        let mut checked = 0;
        for file in files {
            let name = file
                .strip_prefix(repo().join("dashboard"))
                .unwrap()
                .to_string_lossy()
                .to_string();
            let text = fs::read_to_string(&file).unwrap();
            if !draws_a_danger_button(&text) {
                continue;
            }
            checked += 1;
            let binder = BOUND_ELSEWHERE
                .iter()
                .find(|(from, _)| *from == name)
                .map(|(_, to)| *to);
            let holder = binder.map_or(text.clone(), |to| {
                fs::read_to_string(repo().join("dashboard").join(to)).unwrap()
            });
            assert!(
                asks(&holder) || holder.contains("groupCard.askStop("),
                "{name} draws a danger button and nothing {} asks first",
                binder.map_or("in it".to_string(), |to| format!("in {to}"))
            );
        }
        assert!(
            checked >= 6,
            "the guard found only {checked} files with a danger button"
        );
    }
}

mod settings_controls {
    //! The plain tests of `settings_controls` that `chrome.rs` held: no browser runs here.
    use crate::common;
    use common::server::Server;
    use common::PRW;
    use serde_json::json;
    use std::fs;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}], "check_interval": 90, "review_level": "full",
 "working_hours": {"on": true, "from": "07:00", "to": "23:59"}}"#;

    #[test]
    fn the_effort_default_names_the_effort_claude_code_runs_at_from_its_env_or_its_settings() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let claude = s.home().join(".claude");
        fs::create_dir_all(&claude).unwrap();
        fs::write(
            claude.join("settings.json"),
            json!({"effortLevel": "high"}).to_string(),
        )
        .unwrap();
        let server = Server::start(&s, &[]);
        let html = server.page("/settings/reviews").body;
        assert_eq!(
            html.matches("Default · High").count(),
            10,
            "one for each kind of session: {html}"
        );
        assert!(!html.contains("Default (Claude Code"), "{html}");
        server.stop();
        // the env variable wins, as in Claude Code
        let server = Server::start(&s, &[("CLAUDE_CODE_EFFORT_LEVEL", "xhigh")]);
        let html = server.page("/settings/reviews").body;
        assert_eq!(html.matches("Default · Extra high").count(), 10, "{html}");
    }
}

mod settings_general_ux {
    //! The plain tests of `settings_general_ux` that `chrome.rs` held: no browser runs here.
    use crate::common;
    use common::server::Server;
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "title": "Team PR watch", "repos": [{"repo": "acme/api", "name": "api"}], "check_interval": 90}"#;

    fn started() -> (Sandbox, Server) {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let server = Server::start(&s, &[]);
        (s, server)
    }

    #[test]
    fn the_reduce_animations_box_says_when_nothing_is_kept() {
        let (_s, server) = started();
        let motion_box = |html: &str| {
            let at = html.find("data-look=\"motion\"").expect("the motion box");
            let end = at + html[at..].find('>').unwrap();
            html[at..end].to_string()
        };
        let unset = motion_box(&server.page("/settings/general").body);
        assert!(unset.contains("data-unset"), "{unset}");

        let kept = server.api("POST", "/api/ui", &json!({"motion": "full"}));
        assert_eq!(kept.json()["ok"], true, "{}", kept.body);
        let set = motion_box(&server.page("/settings/general").body);
        assert!(!set.contains("data-unset"), "{set}");
    }

    /// The form's check answers every change on the page, a look's pick too, with each field's red line. A look's line
    /// is the page's own (`look.js`): the check must not send it, or its empty line would wipe "Not kept".
    #[test]
    fn the_forms_check_leaves_a_looks_red_line_alone() {
        let (_s, server) = started();
        let reply = server.form("/settings/general/check", &[("title", "Team PR watch")]);
        assert!(reply.body.contains("id=\"e-title\""), "{}", reply.body);
        for line in ["id=\"e-ui_theme\"", "id=\"e-ui_motion\""] {
            assert!(!reply.body.contains(line), "{line}: {}", reply.body);
        }
    }
}

mod settings_github_ux {
    //! The plain tests of `settings_github_ux` that `chrome.rs` held: no browser runs here.
    use crate::common;
    use common::server::Server;
    use common::PRW;
    use serde_json::{json, Value};
    use std::fs;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}, {"repo": "acme/gone", "name": "gone"}]}"#;

    fn world(s: &Sandbox) {
        s.world(
            &json!({"answers": [
                {"args": ["api", "user"], "stdout": "me\n"},
                {"args": ["api", "repos/acme/orders"], "stdout": "{\"n\": \"acme/orders\"}"},
                {"args": ["api", "repos/acme/billing"], "stdout": "{\"n\": \"acme/billing\"}"},
            ]})
            .to_string(),
        );
    }

    fn started(config: &str) -> (Sandbox, Server) {
        let s = Sandbox::new(PRW);
        s.config(config);
        world(&s);
        let server = Server::start(&s, &[]);
        (s, server)
    }

    #[test]
    fn check_github_access_reads_the_form_and_names_each_problem() {
        let (s, server) = started(CONFIG);
        let reply = server.form(
            "/settings/github/access",
            &[("github_host", "github.com"), ("me", "other")],
        );
        assert_eq!(reply.code, 200, "{}", reply.body);
        // the page escapes a repo's slash
        let said = reply.body.replace("&#x2f;", "/");
        assert!(
            said.contains("Your login: gh is logged in as me, not other"),
            "{said}"
        );
        assert!(said.contains("acme/gone: not readable with gh"), "{said}");
        assert!(!said.contains("repos.1"), "{said}");
        // Check saves nothing
        let kept: Value =
            serde_json::from_str(&fs::read_to_string(s.state().join("config.json")).unwrap())
                .unwrap();
        assert_eq!(kept["me"], "me", "{kept}");
        server.stop();

        let (_s, server) = started(
            r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}, {"repo": "acme/billing", "name": "billing"}]}"#,
        );
        let reply = server.form(
            "/settings/github/access",
            &[("github_host", "github.com"), ("me", "me")],
        );
        assert!(
            reply
                .body
                .contains("GitHub access is fine. gh is logged in as me, and 2 repos read."),
            "{}",
            reply.body
        );
        server.stop();
    }

    /// A host that does not answer is named in grey: never "fine", never a red problem.
    #[test]
    fn a_check_while_github_does_not_answer_says_so_for_the_host() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        s.world(
            &json!({"answers": [
                {"args": [], "stderr": "error connecting to github.com", "code": 1},
            ]})
            .to_string(),
        );
        let server = Server::start(&s, &[]);
        let reply = server.form(
            "/settings/github/access",
            &[("github_host", "github.com"), ("me", "other")],
        );
        let said = reply.body;
        assert!(
            said.contains("github.com: GitHub does not answer"),
            "{said}"
        );
        assert!(!said.contains("GitHub access is fine"), "{said}");
        assert!(!said.contains(r#"class="err""#), "{said}");
        server.stop();
    }

    /// The red box at the top of a page holds the problems of other pages: each by its setting's or its repo's name.
    #[test]
    fn the_red_box_names_the_setting_and_the_repo_not_their_keys() {
        let (_s, server) = started(
            r#"{"me": "me", "check_interval": -5, "repos": [{"repo": "acme/orders", "name": "orders"}, {"repo": "nope", "name": "gone"}, {"repo": "", "name": "blank"}]}"#,
        );
        let reply = server.form("/settings/general/check", &[]);
        server.stop();
        let said = reply.body.replace("&#x2f;", "/");
        let at = said.find("id=\"strays-general\"").expect("the red box");
        let said = &said[at..at + said[at..].find("</div></div>").unwrap_or(said.len() - at)];
        assert!(said.contains("<div>Check PRs every: "), "{said}");
        assert!(said.contains("<div>nope: "), "{said}");
        // a row with no repo yet goes by its place
        assert!(said.contains("<div>Repo 3: "), "{said}");
        assert!(
            !said.contains("check_interval") && !said.contains("repos.1"),
            "{said}"
        );
    }
}

mod settings_help {
    //! The plain tests of `settings_help` that `chrome.rs` held: no browser runs here.
    use crate::common;
    use common::server::Server;
    use common::PRW;
    use serde_json::json;
    use std::fs;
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
                form.contains("class=\"fhelp\"")
                    && form.matches("class=\"swhelp\"").count() == left,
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
