use crate::common;

use std::fs;
use std::path::Path;
use std::process::Command;

use common::server::Server;
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

const CONFIG: &str =
    r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 90}"#;

fn world(s: &Sandbox) {
    s.world(
        &json!({"answers": [
            {"call": "GET user", "body": {"login": "me"}},
            {"call": "GET repos/acme/orders", "body": {"full_name": "acme/orders"}},
            {"call": "GET repos/acme/billing", "body": {"full_name": "acme/billing"}},
            {"call": "POST graphql", "has": ["again: pullRequest"], "body": {"data": {"repository": {"again": {"state": "OPEN", "author": {"login": "me"}}}}}},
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

fn orders(extra: &Value) -> Value {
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

    let read = server.api("GET", "/api/config", &json!({})).json();
    assert_eq!(read["config"]["me"], "me");
    assert_eq!(read["config"]["check_interval"], 90);
    assert_eq!(read["defaults"]["check_interval"], 60);
    assert_eq!(read["rules"]["check_interval"]["least"], 30);
    assert_eq!(
        read["rules"]["label"]["rule"],
        "letters, digits, dots, dashes only"
    );
    assert!(read["rowRules"]["repo"]["match"].is_string());
    assert_eq!(read["errors"], json!({}));
    assert_eq!(read["hasBackup"], false);
    assert!(read["path"].as_str().unwrap().ends_with("config.json"));
    assert!(read["permissionRules"][0]
        .as_str()
        .unwrap()
        .contains("Bash("));

    let before = config_file(&s);
    let bad = save(&server, &orders(&json!({"check_interval": 5})), false);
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
            .starts_with("not readable on GitHub"),
        "{refused}"
    );
    assert_eq!(config_file(&s), before, "a refused save writes nothing");
    assert!(!s.state().join("config.json.bak").exists());

    let checked = save(&server, &orders(&json!({"check_interval": 200})), true);
    assert_eq!(checked["ok"], true);
    assert_eq!(config_file(&s), before);

    let good = save(
        &server,
        &orders(&json!({"check_interval": 120, "tickets_dir": ""})),
        false,
    );
    assert_eq!(good["ok"], true, "{good}");
    assert_eq!(saved(&s)["check_interval"], 120);
    assert_eq!(saved(&s)["tickets_dir"], "~/tickets");
    let backup: Value =
        serde_json::from_str(&fs::read_to_string(s.state().join("config.json.bak")).unwrap())
            .unwrap();
    assert_eq!(backup["check_interval"], 90);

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

    let listed = server.api("GET", "/api/presets", &json!({})).json();
    assert!(listed["presets"].is_array(), "{listed}");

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
        .press_button(prw_action::action::Button::Settings(
            prw_action::action::SettingsButton::Interval {
                after: false,
                seconds: Some(300),
            },
        ))
        .json();
    assert_eq!(page["ok"], true, "{page}");
    assert_eq!(saved(&s)["check_interval"], 300);
    let page = server
        .press_switch(&prw_answers::actions::SwitchPress {
            kind: prw_answers::actions::SwitchKind::AutoReview,
            on: false,
            repo: Some("orders".into()),
            from_panel: false,
        })
        .json();
    assert_eq!(page["ok"], true, "{page}");
    assert_eq!(saved(&s)["repos"][0]["auto_review"], false);
    let page = server
        .press_button(prw_action::action::Button::Settings(
            prw_action::action::SettingsButton::WhatsNew { on: Some(false) },
        ))
        .json();
    assert_eq!(page["ok"], true);
    assert_eq!(saved(&s)["update_show_whats_new"], false);
    let one = s.prw(&["switches", "orders", "167", "--json"]).json();
    assert_eq!(one["auto_fix"]["on"], false);
    assert_eq!(one["auto_merge"]["on"], false);

    assert_eq!(s.prw(&["config", "check_interval"]).out, "300\n");
    assert_eq!(s.prw(&["config", "services"]).out, "orders\n");
    assert_eq!(
        s.prw(&["config", "state_dir"]).out.trim(),
        s.state().to_string_lossy()
    );
    assert_eq!(s.prw(&["config", "nonsense"]).code, 1);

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
    let added = server
        .api("POST", "/api/settings/ai-provider/rules", &json!({}))
        .json();
    assert_eq!(added["ok"], true, "{added}");
    let now: Value =
        serde_json::from_str(&fs::read_to_string(claude.join("settings.json")).unwrap()).unwrap();
    assert_eq!(now["model"], "x");
    assert!(now["permissions"]["allow"].as_array().unwrap().len() > 1);
    let backups: Vec<_> = fs::read_dir(s.state().join("backups")).unwrap().collect();
    assert_eq!(backups.len(), 1, "the old file is kept first");
    let again = server
        .api("POST", "/api/settings/ai-provider/rules", &json!({}))
        .json();
    assert_eq!(again["ok"], true, "{again}");
    assert_eq!(again["message"], "The rules are already there.");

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
    let fetched = server
        .api("POST", "/api/settings/repos", &json!({"do": "refs.fetch"}))
        .json();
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
    let either = s
        .prw(&["read", "refs", "grep", "queue|nothing-such", "arch"])
        .out;
    assert!(
        either.contains("arch:docs/adr.md:1:use the queue"),
        "{either}"
    );
    let fixed = s
        .prw(&["read", "refs", "grep", "-F", "queue|nothing-such", "arch"])
        .out;
    assert!(!fixed.contains("adr.md"), "{fixed}");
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
    use crate::common;

    use std::fs;

    use common::server::Server;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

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
                {"call": "GET user", "body": {"login": "me"}},
                {"call": "GET repos/acme/orders", "body": {"full_name": "acme/orders"}},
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
    use crate::common;

    use std::fs;

    use common::server::Server;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    fn press(server: &Server) -> Value {
        server
            .api("POST", "/api/settings/ai-provider/rules", &json!({}))
            .json()
    }

    fn backups(s: &Sandbox) -> usize {
        fs::read_dir(s.state().join("backups")).map_or(0, std::iter::Iterator::count)
    }

    #[test]
    fn the_rules_write_keeps_a_backup_and_never_breaks_the_file() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#);
        let server = Server::start(&s, &[]);
        let file = s.home().join(".claude").join("settings.json");

        let made = press(&server);
        assert_eq!(made["ok"], true, "{made}");
        assert!(made["message"].as_str().unwrap().starts_with("Added to "));
        assert_eq!(backups(&s), 0);
        fs::remove_file(&file).unwrap();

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

        fs::write(&file, r#"{"permissions": {"allow": "all"}}"#).unwrap();
        assert_eq!(press(&server)["ok"], false);
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            r#"{"permissions": {"allow": "all"}}"#
        );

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
        assert_eq!(now["permissions"]["allow"].as_array().unwrap().len(), 3);

        let again = press(&server);
        assert_eq!(again["ok"], true, "{again}");
        assert_eq!(again["message"], "The rules are already there.");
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
            {"call": "GET user", "body": {"login": "octocat"}},
            {"call": "GET repos/acme/orders", "body": {"full_name": "acme/orders"}},
        ]})
        .to_string(),
    );
    let server = Server::start(&s, &[]);
    let reply = server.api(
        "POST",
        "/api/settings/set",
        &json!({"key": "jira_team", "value": "PLATFORM"}),
    );
    assert_eq!(reply.code, 200, "{}", reply.body);
    assert_eq!(reply.json()["ok"], true, "{}", reply.body);
    let now = saved(&s);
    assert_eq!(now["jira_team"], "PLATFORM");
    assert_eq!(now["check_interval"], 90);
    assert_eq!(now["repos"][0]["repo"], "acme/orders");
    server.stop();

    let empty = Sandbox::new(PRW);
    empty.config("{}");
    world(&empty);
    let server = Server::start(&empty, &[]);
    let set_label = server.api(
        "POST",
        "/api/settings/set",
        &json!({"key": "label", "value": "local.acme"}),
    );
    assert_eq!(set_label.code, 200, "{}", set_label.body);
    assert_eq!(saved(&empty)["label"], "local.acme");
    assert!(saved(&empty).get("repos").is_none());

    let cleared = server.api(
        "POST",
        "/api/settings/set",
        &json!({"key": "label", "value": ""}),
    );
    assert_eq!(cleared.code, 200, "{}", cleared.body);
    assert!(
        saved(&empty).get("label").is_none(),
        "clearing label removes the key: {}",
        saved(&empty)
    );
    assert!(empty.state().join("config.json.bak").is_file());
}

#[test]
fn a_set_with_a_bad_value_is_refused_with_its_rule() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    world(&s);
    let before = config_file(&s);
    let server = Server::start(&s, &[]);
    let reply = server.api(
        "POST",
        "/api/settings/set",
        &json!({"key": "label", "value": "not a label!"}),
    );
    assert_eq!(reply.code, 400, "{}", reply.body);
    let body = reply.json();
    assert_eq!(body["ok"], false, "{body}");
    assert_eq!(body["message"], "letters, digits, dots, dashes only");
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

fn after_the_first_look(server: &Server) -> Value {
    let mut answer = Value::Null;
    for _ in 0..100 {
        answer = server.api("GET", "/api/settings", &json!({})).json();
        let claude = &answer["provider"]["claude"];
        if claude["signedIn"] == true || claude["why"] != "" || !claude["noAnswer"].is_null() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    answer
}

#[test]
fn the_settings_answer_names_the_gh_login_and_claude_code_s() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    world(&s);
    let server = Server::start(&s, &[]);
    let answer = after_the_first_look(&server);
    assert_eq!(answer["github"]["hosts"][0]["host"], "github.com");
    assert_eq!(answer["github"]["hosts"][0]["signedIn"], "me");
    assert_eq!(answer["github"]["hosts"][0]["answered"], true);
    assert!(answer["credentials"].is_null(), "{answer}");
    assert_eq!(answer["provider"]["claude"]["signedIn"], true, "{answer}");
    assert!(
        answer["provider"]["agy"]["signedIn"].is_boolean(),
        "{answer}"
    );
    server.stop();

    let server = Server::start(&s, &[("FAKE_CLAUDE_LOGGED_OUT", "1")]);
    let answer = after_the_first_look(&server);
    assert!(answer["credentials"].is_null(), "{answer}");
    assert_eq!(answer["provider"]["claude"]["signedIn"], false, "{answer}");
    assert_eq!(
        answer["provider"]["claude"]["why"],
        "claude is not logged in"
    );
}

#[test]
fn saving_a_github_token_shows_the_login() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    s.github_token("github.com", None);
    s.world(
        &json!({"answers": [
            {"call": "GET user", "status": 200, "headers": {"X-OAuth-Scopes": "repo, read:org, workflow"}, "body": {"login": "ann"}},
        ]})
        .to_string(),
    );
    let server = Server::start(&s, &[]);

    let saved = server.api(
        "POST",
        "/api/settings/github/token",
        &json!({"host": "github.com", "token": "ghp_new"}),
    );

    assert_eq!(saved.code, 200, "{}", saved.body);
    assert_eq!(saved.json()["message"], "Signed in as ann on github.com");
    assert_eq!(s.github_tokens()["pr-watch-github/github.com"], "ghp_new");
    let answer = server.api("GET", "/api/settings", &json!({})).json();
    assert_eq!(answer["github"]["hosts"][0]["signedIn"], "ann");
    assert!(
        !server
            .api("GET", "/api/settings", &json!({}))
            .body
            .contains("ghp_new"),
        "the token never goes back out"
    );
    server.stop();
}

#[test]
fn a_refused_github_token_saves_nothing_and_says_so() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    s.github_token("github.com", None);
    s.world(
        &json!({"answers": [
            {"call": "GET user", "status": 401, "body": {"message": "Bad credentials"}},
        ]})
        .to_string(),
    );
    let server = Server::start(&s, &[]);

    let refused = server.api(
        "POST",
        "/api/settings/github/token",
        &json!({"host": "github.com", "token": "ghp_bad"}),
    );

    assert_eq!(refused.code, 400, "{}", refused.body);
    assert_eq!(refused.json()["message"], "GitHub refused this token.");
    assert!(s.github_tokens().is_empty());
    server.stop();
}

#[test]
fn a_token_github_refuses_later_turns_the_row_signed_out() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    s.world(
        &json!({"answers": [
            {"call": "GET user", "status": 401, "body": {"message": "Bad credentials"}},
        ]})
        .to_string(),
    );
    let server = Server::start(&s, &[]);

    let answer = server.api("GET", "/api/settings", &json!({})).json();

    assert_eq!(answer["github"]["hosts"][0]["signedIn"], "", "{answer}");
    assert_eq!(answer["github"]["hosts"][0]["answered"], true, "{answer}");
    assert_eq!(answer["github"]["hosts"][0]["why"], "Not signed in");
    assert!(answer["github"]["hosts"][0]["tokenPage"]
        .as_str()
        .is_some_and(|page| page.contains("scopes=repo,read:org,workflow")));
    server.stop();
}

#[test]
fn check_access_names_the_repo_gh_cannot_read() {
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/missing", "name": "missing"}]}"#);
    s.world(
        &json!({"answers": [
            {"call": "GET user", "body": {"login": "me"}},
            {"call": "GET repos/acme/missing", "status": 404, "body": {"message": "Not Found"}},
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
    assert_eq!(tested.code, 400, "{}", tested.body);
    assert_eq!(tested.json()["ok"], false);
    assert_eq!(
        tested.json()["message"],
        "The Jira site must start with https://"
    );
    assert!(!creds.exists(), "Test saves nothing");
    assert!(jira.seen().is_empty(), "a site without https is not asked");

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
    assert!(
        !creds.exists(),
        "login lives in password store, not old file"
    );
    let stored = s.github_tokens()["pr-watch-jira/jira"]
        .as_str()
        .expect("stored jira")
        .to_string();
    assert!(
        stored.contains("octo@work.test") && stored.contains("tok-1"),
        "{stored}"
    );

    let signed = server.api("GET", "/api/settings", &json!({}));
    assert!(!signed.body.contains("tok-1"), "token never sent on wire");
    let signed_json = signed.json();
    assert_eq!(signed_json["jira"]["email"], "octo@work.test");
    assert_eq!(signed_json["jira"]["tokenSaved"], true);
    assert_eq!(signed_json["jira"]["tokenPlace"], "store");
    assert_eq!(signed_json["jira"]["signedIn"], true);

    let prs_signed = server.api("GET", "/api/my-prs", &json!({})).json();
    assert_eq!(prs_signed["jiraSignedIn"], true, "{prs_signed}");

    let keep_tok = server.api(
        "POST",
        "/api/settings/jira/login",
        &json!({"email": "new@work.test", "token": ""}),
    );
    assert_eq!(keep_tok.code, 200, "{}", keep_tok.body);
    let stored = s.github_tokens()["pr-watch-jira/jira"]
        .as_str()
        .expect("stored jira")
        .to_string();
    assert!(
        stored.contains("new@work.test") && stored.contains("tok-1"),
        "{stored}"
    );

    let test_saved = server.api(
        "POST",
        "/api/settings/jira/test",
        &json!({"site": jira.url, "email": "", "token": ""}),
    );
    assert_eq!(test_saved.code, 400, "{}", test_saved.body);
    assert_eq!(
        test_saved.json()["message"],
        "The Jira site must start with https://"
    );
    assert!(jira.seen().is_empty(), "a site without https is not asked");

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
    let names: Vec<&str> = general
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|setting| setting["name"].as_str())
        .collect();
    assert!(!names.contains(&"Title"), "{answer}");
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
    let rebase = answer["sections"]["mine"]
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
    let claude = server
        .api("GET", "/api/settings/ai-provider", &json!({}))
        .json();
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
        "/api/settings/ai-provider/switch",
        &json!({"which": "nope", "on": true}),
    );
    assert_eq!(reply.code, 400, "{}", reply.body);

    server.api(
        "POST",
        "/api/settings/set",
        &json!({"key": "jira_team", "value": "One"}),
    );
    server.api(
        "POST",
        "/api/settings/set",
        &json!({"key": "jira_team", "value": "Two"}),
    );
    let undo = server.api("GET", "/api/settings/undo", &json!({})).json();
    assert_eq!(undo["rows"][0]["label"], "Jira team", "{undo}");
    assert_eq!(undo["rows"][0]["what"], "Two → One", "{undo}");
    server.stop();
}

#[test]
fn git_credential_get_prints_the_hosts_token() {
    let s = Sandbox::new(PRW);
    s.github_token("ghe.example.com", Some("ghe-secret"));
    let run = s.prw_with(
        &[],
        "protocol=https\nhost=ghe.example.com\n\n",
        &["git-credential", "get"],
    );
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.out, "username=x-access-token\npassword=ghe-secret\n");
}

#[test]
fn git_credential_get_prints_nothing_without_one() {
    let s = Sandbox::new(PRW);
    for args in [
        &["git-credential", "get"][..],
        &["git-credential", "store"],
        &["git-credential", "erase"],
    ] {
        let run = s.prw_with(&[], "protocol=https\nhost=unknown.example.com\n\n", args);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.out, "");
    }
}

#[test]
fn git_credential_store_ends_without_reading_a_long_input() {
    let s = Sandbox::new(PRW);
    let input = "protocol=https\nhost=unknown.example.com\n".repeat(30_000);
    assert!(input.len() > 1 << 20);
    let run = s.prw_with(&[], &input, &["git-credential", "store"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.out, "");
}

#[test]
fn signed_git_gets_the_token_from_prw() {
    use std::io::Write as _;
    let s = Sandbox::new(PRW);
    s.remove("gh");
    s.github_token("ghe.example.com", Some("test-token"));
    let git = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .map(|dir| dir.join("git"))
        .find(|path| path.is_file())
        .expect("git");
    let clean_path =
        std::env::join_paths([s.bin().as_path(), Path::new("/usr/bin"), Path::new("/bin")])
            .expect("path");
    let helper = format!("credential.helper=!'{PRW}' git-credential");
    let mut cmd = s.command(&git);
    cmd.env("PATH", clean_path)
        .args([
            "-c",
            "credential.helper=",
            "-c",
            &helper,
            "credential",
            "fill",
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut child = cmd.spawn().expect("git credential fill");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(b"protocol=https\nhost=ghe.example.com\n\n")
        .expect("write");
    let output = child.wait_with_output().expect("wait");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let out = String::from_utf8_lossy(&output.stdout);
    assert!(out.contains("username=x-access-token\n"), "{out}");
    assert!(out.contains("password=test-token\n"), "{out}");
}

mod config_stamp {
    use super::*;

    const CHANGED: &str =
        "Settings changed outside this window. Showing the new values; try again.";

    fn two_rules() -> Value {
        json!({
            "me": "me",
            "repos": [{"repo": "acme/orders", "name": "orders"}],
            "rules": [
                {"author": "carl", "review_level": "none"},
                {"author": "dora", "review_level": "full"},
            ],
        })
    }

    fn started() -> (Sandbox, Server) {
        let s = Sandbox::new(PRW);
        s.config(&two_rules().to_string());
        world(&s);
        let server = Server::start(&s, &[]);
        (s, server)
    }

    fn outside(s: &Sandbox) {
        let mut now = saved(s);
        now["rules"] = json!([
            {"author": "ivy", "review_level": "full"},
            {"author": "carl", "review_level": "none"},
            {"author": "dora", "review_level": "full"},
        ]);
        fs::write(s.state().join("config.json"), now.to_string()).unwrap();
    }

    fn stamp_now(server: &Server) -> Value {
        server.api("GET", "/api/config", &json!({})).json()["stamp"].clone()
    }

    #[test]
    fn a_press_made_on_an_old_page_is_refused_and_the_file_stays_as_it_was_changed() {
        let (s, server) = started();
        let old = server.api("GET", "/api/settings/repos", &json!({})).json()["stamp"].clone();
        assert!(old.as_str().is_some_and(|stamp| !stamp.is_empty()), "{old}");
        outside(&s);
        let before = config_file(&s);
        let refused = server.api(
            "POST",
            "/api/settings/repos",
            &json!({"do": "rule.drop", "n": 1, "stamp": old}),
        );
        assert_eq!(refused.code, 409, "{}", refused.body);
        assert_eq!(refused.json()["message"], CHANGED);
        assert_eq!(refused.json()["view"]["stamp"], stamp_now(&server));
        assert_eq!(config_file(&s), before);
        let taken = server.api(
            "POST",
            "/api/settings/repos",
            &json!({"do": "rule.drop", "n": 1, "stamp": stamp_now(&server)}),
        );
        assert_eq!(taken.code, 200, "{}", taken.body);
        server.stop();
    }

    #[test]
    fn a_save_with_an_old_stamp_is_refused_and_one_without_is_taken() {
        let (s, server) = started();
        let old = stamp_now(&server);
        outside(&s);
        let before = config_file(&s);
        let refused = server.api(
            "POST",
            "/api/config",
            &json!({"config": orders(&json!({})), "stamp": old}),
        );
        assert_eq!(refused.code, 409, "{}", refused.body);
        assert_eq!(config_file(&s), before);
        let plain = server.api(
            "POST",
            "/api/config",
            &json!({"config": orders(&json!({"check_interval": 120}))}),
        );
        assert_eq!(plain.code, 200, "{}", plain.body);
        server.stop();
    }

    #[test]
    fn a_set_is_taken_after_an_outside_change_and_answers_the_stamp_of_what_it_saved() {
        let (s, server) = started();
        outside(&s);
        let reply = server.api(
            "POST",
            "/api/settings/set",
            &json!({"key": "jira_team", "value": "PLATFORM"}),
        );
        assert_eq!(reply.code, 200, "{}", reply.body);
        assert_eq!(reply.json()["stamp"], stamp_now(&server));
        let now = saved(&s);
        assert_eq!(now["jira_team"], "PLATFORM");
        assert_eq!(now["rules"].as_array().map(Vec::len), Some(3));
        server.stop();
    }

    #[test]
    fn the_my_prs_answer_carries_the_stamp_of_the_file_and_follows_an_outside_change() {
        let (s, server) = started();
        let first = server.api("GET", "/api/my-prs", &Value::Null).json();
        assert_eq!(first["configStamp"], stamp_now(&server));
        outside(&s);
        let second = server.api("GET", "/api/my-prs", &Value::Null).json();
        assert_ne!(first["configStamp"], second["configStamp"]);
        assert_eq!(second["configStamp"], stamp_now(&server));
        server.stop();
    }
}
