//! `prw install`, `prw uninstall`, `prw setup` and `prw ui-kit`, run as programs in a temp HOME with the fake gh, a fake installer
//! (brew or winget) and a release folder of three small skills. `prw install` writes config.json and the skill links,
//! and a second install changes nothing; `--check` names what is missing and changes nothing; `--session-list` adds
//! the waiting-PRs hook after a backup; `prw uninstall --keep` keeps config.json and takes the hook out; `--dry-run`
//! writes nothing; the page's Uninstall answers with what it did.
use crate::common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use common::server::Server;
use common::PRW;
use serde_json::{json, Value};
use testkit::{Run, Sandbox};

/// The fake gh's world: signed in as octo, acme/api readable.
fn signed_in() -> String {
    json!({"answers": [
        {"args": ["auth", "status"], "stdout": "Logged in"},
        {"args": ["api", "user"], "stdout": "octo\n"},
        {"args": ["api", "repos/acme/api"], "stdout": "{\"n\": \"acme/api\"}"},
    ]})
    .to_string()
}

fn signed_out() -> String {
    json!({"answers": [
        {"args": ["auth", "status"], "stderr": "You are not logged in", "code": 1},
    ]})
    .to_string()
}

/// The file a release keeps beside a skill: the small skill an install writes at the plain name.
const THIN: &str = "THIN-SKILL.example.md";

/// A sandbox with no config.json, a release folder, and a PATH that holds only the fakes and the system's.
struct World {
    s: Sandbox,
    env: Vec<(String, String)>,
}

impl World {
    fn new(world: &str) -> World {
        let s = Sandbox::new(PRW);
        fs::remove_file(s.state().join("config.json")).unwrap();
        s.world(world);
        let release = s.root().join("release");
        for (name, extra) in [
            ("prw-pr-fix", None),
            ("prw-pr-review", Some(THIN)),
            ("prw-tests", None),
            ("prw-diagnose", None),
            ("prw-verify-changes", None),
            ("prw-write-ticket", Some(THIN)),
            ("prw-ticket-workflow", Some("TEAM.example.md")),
        ] {
            let folder = release.join("skills").join(name);
            fs::create_dir_all(&folder).unwrap();
            fs::write(
                folder.join("SKILL.md"),
                format!("# {name} of the release\n"),
            )
            .unwrap();
            if let Some(extra) = extra {
                let plain = name.trim_start_matches("prw-");
                let text = if extra == THIN {
                    format!("---\nname: {plain}\n---\nInvoke the `{name}` skill.\n")
                } else {
                    "the team\n".to_string()
                };
                fs::write(folder.join(extra), text).unwrap();
            }
        }
        let bin = s.bin().to_string_lossy().into_owned();
        let path = std::env::join_paths([bin.as_str(), "/usr/bin", "/bin"]).unwrap();
        let env = vec![
            (
                "PRW_RELEASE_DIR".into(),
                release.to_string_lossy().into_owned(),
            ),
            (
                "PRW_PLACES".into(),
                s.root().join("nowhere").to_string_lossy().into_owned(),
            ),
            ("PATH".into(), path.to_string_lossy().into_owned()),
        ];
        World { s, env }
    }

    fn prw(&self, args: &[&str]) -> Run {
        let env: Vec<(&str, &str)> = self
            .env
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        self.s.prw_with(&env, "", args)
    }

    fn settings(&self) -> Value {
        let text = fs::read_to_string(self.s.home().join(".claude").join("settings.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    }
}

/// Every file of the state folder (but its logs and db) and of HOME with its bytes, a link with its target.
fn snapshot(s: &Sandbox) -> BTreeMap<String, String> {
    fn walk(root: &Path, at: &Path, found: &mut BTreeMap<String, String>) {
        for entry in fs::read_dir(at).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            if name.starts_with("state/logs")
                || name.starts_with("state/pr-watch.db")
                || name == "home/claude-starts.jsonl"
            {
                continue;
            }
            let kind = entry.file_type().unwrap();
            if kind.is_symlink() {
                found.insert(
                    name,
                    format!("-> {}", fs::read_link(&path).unwrap().display()),
                );
            } else if kind.is_dir() {
                found.insert(name.clone(), "dir".into());
                walk(root, &path, found);
            } else {
                found.insert(name, fs::read_to_string(&path).unwrap_or_default());
            }
        }
    }
    let mut found = BTreeMap::new();
    for folder in [s.state(), s.home()] {
        walk(s.root(), &folder, &mut found);
    }
    found
}

fn skill_link(w: &World, name: &str) -> std::path::PathBuf {
    w.s.home().join(".claude").join("skills").join(name)
}

#[test]
fn an_earlier_link_of_a_session_only_skill_moves_to_its_prw_name_once_and_its_edit_goes_along() {
    let w = World::new(&signed_in());
    let first = w.prw(&["install", "--skills", "--repo", "acme/api"]);
    assert_eq!(first.code, 0, "{}{}", first.out, first.err);
    // an install before the prw- names: the copy and its base under the plain name, the link in ~/.claude/skills
    let (copy, now) = (
        w.s.state().join("skills/pr-fix"),
        w.s.state().join("skills/prw-pr-fix"),
    );
    fs::rename(&now, &copy).unwrap();
    fs::rename(
        w.s.state().join("skills-base/prw-pr-fix"),
        w.s.state().join("skills-base/pr-fix"),
    )
    .unwrap();
    fs::write(copy.join("SKILL.md"), "edited by me\n").unwrap();
    fs::remove_dir_all(w.s.state().join("session-skills")).unwrap();
    std::os::unix::fs::symlink(&copy, skill_link(&w, "pr-fix")).unwrap();
    // a link of your own to somewhere else stays
    let own = w.s.root().join("mine");
    fs::create_dir_all(&own).unwrap();
    std::os::unix::fs::symlink(&own, skill_link(&w, "pr-check")).unwrap();

    let again = w.prw(&["install", "--skills"]);
    assert_eq!(again.code, 0, "{}{}", again.out, again.err);
    assert!(
        again.out.contains("pr-fix: moved to prw-pr-fix"),
        "{}",
        again.out
    );
    assert!(fs::symlink_metadata(skill_link(&w, "pr-fix")).is_err());
    assert!(!copy.exists(), "the copy moved");
    assert_eq!(fs::read_link(skill_link(&w, "pr-check")).unwrap(), own);
    assert_eq!(
        fs::read_to_string(now.join("SKILL.md")).unwrap(),
        "edited by me\n",
        "the edit goes along with the copy"
    );
    assert!(w.s.state().join("skills-base/prw-pr-fix").is_dir());
    assert_eq!(
        fs::read_link(w.s.state().join("session-skills/skills/prw-pr-fix")).unwrap(),
        now
    );
    let third = w.prw(&["install", "--skills"]);
    assert!(!third.out.contains("moved"), "once: {}", third.out);
}

#[test]
fn install_and_uninstall_change_what_they_say_and_nothing_else() {
    install_writes_the_config_and_the_skills_once();
    the_check_names_what_is_missing_and_changes_nothing();
    a_dry_run_writes_nothing();
    the_hook_comes_with_a_backup_and_goes_with_uninstall();
    the_page_uninstalls_and_setup_opens_the_page();
    #[cfg(any(target_os = "macos", windows))]
    a_missing_tool_is_installed_by_the_systems_installer();
}

fn install_writes_the_config_and_the_skills_once() {
    let w = World::new(&signed_in());
    // a write-ticket of your own
    let own = skill_link(&w, "write-ticket");
    fs::create_dir_all(&own).unwrap();
    fs::write(own.join("SKILL.md"), "mine\n").unwrap();

    let first = w.prw(&["install", "--skills", "--repo", "acme/api"]);
    assert_eq!(first.code, 0, "{}{}", first.out, first.err);
    let config: Value =
        serde_json::from_str(&fs::read_to_string(w.s.state().join("config.json")).unwrap())
            .unwrap();
    assert_eq!(config["me"], "octo");
    assert_eq!(config["github_host"], "github.com");
    assert_eq!(config["repos"][0]["repo"], "acme/api");
    // a session-only skill is not in ~/.claude/skills: PR Watch's sessions get it from the plugin folder
    assert!(
        fs::symlink_metadata(skill_link(&w, "prw-pr-fix")).is_err(),
        "prw-pr-fix is not linked for your own sessions"
    );
    let plugin = w.s.state().join("session-skills");
    assert_eq!(
        fs::read_link(plugin.join("skills/prw-pr-fix")).unwrap(),
        w.s.state().join("skills").join("prw-pr-fix")
    );
    assert!(
        fs::read_to_string(plugin.join(".claude-plugin/plugin.json"))
            .unwrap()
            .contains("\"name\":\"prw\"")
    );
    assert!(w
        .s
        .state()
        .join("skills-base")
        .join("prw-pr-fix")
        .join("SKILL.md")
        .is_file());
    for name in ["prw-tests", "prw-diagnose", "prw-verify-changes"] {
        assert_eq!(
            fs::read_link(skill_link(&w, name)).unwrap(),
            w.s.state().join("skills").join(name)
        );
        assert!(w
            .s
            .state()
            .join("skills-base")
            .join(name)
            .join("SKILL.md")
            .is_file());
    }
    assert_eq!(
        fs::read_to_string(own.join("SKILL.md")).unwrap(),
        "mine\n",
        "a folder of your own stays yours"
    );
    assert_eq!(
        fs::read_link(skill_link(&w, "prw-write-ticket")).unwrap(),
        w.s.state().join("skills").join("prw-write-ticket"),
        "PR Watch's own is linked beside it"
    );
    assert!(
        !skill_link(&w, "prw-ticket-workflow").exists(),
        "an extra only on its flag"
    );
    assert!(
        !w.s.home().join(".claude").join("settings.json").exists(),
        "no hook while session_list is off"
    );

    let before = snapshot(&w.s);
    let second = w.prw(&["install", "--skills"]);
    assert_eq!(second.code, 0, "{}{}", second.out, second.err);
    assert!(
        second.out.contains("prw-pr-fix: up to date"),
        "{}",
        second.out
    );
    assert_eq!(snapshot(&w.s), before, "a second install changes nothing");

    // the extra, on its flag; the release's other files come with it
    let extra = w.prw(&["install", "--ticket-workflow"]);
    assert_eq!(extra.code, 0, "{}{}", extra.out, extra.err);
    assert!(w
        .s
        .state()
        .join("skills")
        .join("prw-ticket-workflow")
        .join("TEAM.example.md")
        .is_file());
    assert!(skill_link(&w, "prw-ticket-workflow").exists());

    // not signed in: no config, one line why
    let out = World::new(&signed_out());
    let refused = out.prw(&["install"]);
    assert_eq!(refused.code, 1, "{}{}", refused.out, refused.err);
    assert!(refused.err.contains("not signed in"), "{}", refused.err);
    assert!(!out.s.state().join("config.json").exists());
}

fn the_check_names_what_is_missing_and_changes_nothing() {
    let w = World::new(&signed_out());
    let before = snapshot(&w.s);
    let checked = w.prw(&["install", "--check"]);
    assert_eq!(checked.code, 1, "{}", checked.out);
    assert!(checked.err.contains("is missing"), "{}", checked.err);
    for wanted in [
        "OK",
        "git",
        "MISSING",
        "gh is not signed in to github.com",
        "config.json",
        "optional",
        "Claude Code",
    ] {
        assert!(
            checked.out.contains(wanted),
            "{wanted} in:\n{}",
            checked.out
        );
    }
    assert!(checked.out.contains("fix: prw install"), "{}", checked.out);
    assert_eq!(snapshot(&w.s), before);

    // a ready computer: nothing needed is missing
    let ready = World::new(&signed_in());
    assert_eq!(ready.prw(&["install", "--repo", "acme/api"]).code, 0);
    let ok = ready.prw(&["install", "--check"]);
    assert_eq!(ok.code, 0, "{}", ok.out);
    assert!(
        ok.out.contains("gh is signed in to github.com"),
        "{}",
        ok.out
    );
}

fn a_dry_run_writes_nothing() {
    let w = World::new(&signed_in());
    let before = snapshot(&w.s);
    let dry = w.prw(&[
        "install",
        "--dry-run",
        "--skills",
        "--session-list",
        "--ticket-workflow",
    ]);
    assert_eq!(dry.code, 0, "{}{}", dry.out, dry.err);
    assert!(dry.out.contains("would install"), "{}", dry.out);
    assert!(
        dry.out.contains("Dry run: nothing was changed."),
        "{}",
        dry.out
    );
    assert_eq!(snapshot(&w.s), before);

    assert_eq!(
        w.prw(&[
            "install",
            "--skills",
            "--session-list",
            "--repo",
            "acme/api"
        ])
        .code,
        0
    );
    let before = snapshot(&w.s);
    let dry = w.prw(&["uninstall", "--dry-run"]);
    assert_eq!(dry.code, 0, "{}{}", dry.out, dry.err);
    assert!(dry.out.contains("would remove"), "{}", dry.out);
    assert_eq!(snapshot(&w.s), before);
}

fn the_hook_comes_with_a_backup_and_goes_with_uninstall() {
    let w = World::new(&signed_in());
    let file = w.s.home().join(".claude").join("settings.json");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, r#"{"model": "x", "hooks": {"SessionStart": [{"hooks": [{"type": "command", "command": "mine"}]}]}}"#)
        .unwrap();

    let added = w.prw(&[
        "install",
        "--session-list",
        "--skills",
        "--repo",
        "acme/api",
    ]);
    assert_eq!(added.code, 0, "{}{}", added.out, added.err);
    let settings = w.settings();
    assert_eq!(settings["model"], "x");
    for event in ["SessionStart", "UserPromptSubmit"] {
        let commands: Vec<String> = settings["hooks"][event]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|group| group["hooks"].as_array().unwrap().clone())
            .map(|hook| hook["command"].as_str().unwrap().to_string())
            .collect();
        assert!(
            commands
                .iter()
                .any(|c| c.contains("session-start") && c.contains("--watched-only")),
            "{commands:?}"
        );
    }
    assert_eq!(
        settings["hooks"]["SessionStart"][0]["hooks"][0]["command"], "mine",
        "your own hook stays"
    );
    let backups: Vec<_> = fs::read_dir(w.s.state().join("backups"))
        .unwrap()
        .flatten()
        .collect();
    assert_eq!(backups.len(), 1);
    assert!(
        fs::read_to_string(backups[0].path())
            .unwrap()
            .contains("\"mine\""),
        "the backup is the file before"
    );
    let config = fs::read_to_string(w.s.state().join("config.json")).unwrap();
    assert!(config.contains("\"session_list\": true"), "{config}");

    // again: nothing is copied or changed
    let before = snapshot(&w.s);
    let again = w.prw(&["install", "--session-list"]);
    assert!(
        again.out.contains("waiting-PRs hook: present"),
        "{}",
        again.out
    );
    assert_eq!(snapshot(&w.s), before);

    // uninstall --keep: the hook and the links go, config.json and the copies stay
    let gone = w.prw(&["uninstall", "--keep"]);
    assert_eq!(gone.code, 0, "{}{}", gone.out, gone.err);
    let settings = w.settings();
    assert_eq!(settings["model"], "x");
    assert_eq!(
        settings["hooks"]["SessionStart"].as_array().unwrap().len(),
        1,
        "only ours went"
    );
    assert!(settings["hooks"].get("UserPromptSubmit").is_none());
    assert!(w.s.state().join("config.json").is_file());
    assert!(w.s.state().join("skills").join("prw-pr-fix").is_dir());
    assert!(
        fs::symlink_metadata(skill_link(&w, "prw-tests")).is_err(),
        "the link is gone"
    );

    // without --keep: your settings, the state folder and the logs go too
    let all = w.prw(&["uninstall"]);
    assert_eq!(all.code, 0, "{}{}", all.out, all.err);
    assert!(!w.s.state().exists());
}

fn the_page_uninstalls_and_setup_opens_the_page() {
    let w = World::new(&signed_in());
    assert_eq!(
        w.prw(&["install", "--session-list", "--repo", "acme/api"])
            .code,
        0
    );
    let server = Server::start(&w.s, &[("PRW_RELEASE_DIR", &w.env[0].1)]);

    let log = w.s.root().join("opened.log");
    let opened =
        w.s.prw_with(&[("PRW_OPEN_LOG", log.to_str().unwrap())], "", &["setup"]);
    assert_eq!(opened.code, 0, "{}{}", opened.out, opened.err);
    let said = fs::read_to_string(&log).unwrap();
    assert!(
        said.contains(&format!(
            "127.0.0.1:{}/setup?t={}",
            server.port, server.token
        )),
        "{said}"
    );

    let preview = server
        .api("POST", "/api/setup/uninstall", &json!({"preview": true}))
        .json();
    assert_eq!(preview["ok"], true);
    assert_eq!(preview["holds"], json!([]));
    let done = server
        .api(
            "POST",
            "/api/setup/uninstall",
            &json!({"keep": true, "inApp": true}),
        )
        .json();
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(done["nothingLeft"], true);
    let lines = done["lines"].to_string();
    assert!(lines.contains("waiting-PRs hook: removed"), "{lines}");
    assert!(
        lines.contains("The app moves itself to the Trash and quits."),
        "{lines}"
    );
    assert!(w.settings()["hooks"].is_null());
    server.stop();
}

/// An installed world with a serve running.
fn serving() -> (World, Server) {
    let w = World::new(&signed_in());
    let installed = w.prw(&["install", "--session-list", "--repo", "acme/api"]);
    assert_eq!(installed.code, 0, "{}{}", installed.out, installed.err);
    let server = Server::start(&w.s, &[("PRW_RELEASE_DIR", &w.env[0].1)]);
    (w, server)
}

const NO_SERVE: &str = "prw serve is not running: open the PR Watch app, or run prw serve";

#[test]
fn ui_kit_asks_the_app_for_its_window() {
    let (w, server) = serving();
    let log = w.s.root().join("opened.log");
    let mut said = None;
    let heard = server.heard_after(true, "ui-kit", || {
        said = Some(w.s.prw_with(&[("PRW_OPEN_LOG", log.to_str().unwrap())], "", &["ui-kit"]));
    });
    assert_eq!(heard, r#"data: {"kind":"ui-kit"}"#);
    let said = said.unwrap();
    assert_eq!(said.code, 0, "{}{}", said.out, said.err);
    assert_eq!(said.out, "the UI kit is open in PR Watch\n");
    assert!(!log.exists(), "no browser: the app shows it");
    server.stop();
}

#[test]
fn ui_kit_json_prints_the_address_and_asks_nothing() {
    let (w, server) = serving();
    let said = w.prw(&["ui-kit", "--json"]);
    assert_eq!(said.code, 0, "{}{}", said.out, said.err);
    let url = serde_json::from_str::<Value>(&said.out).unwrap()["url"].clone();
    assert_eq!(
        url,
        format!("http://127.0.0.1:{}/ui-kit?t={}", server.port, server.token)
    );
    server.stop();
}

#[test]
fn ui_kit_without_the_app_says_so() {
    let (w, server) = serving();
    let said = w.prw(&["ui-kit"]);
    assert_ne!(said.code, 0, "{}{}", said.out, said.err);
    assert!(
        said.err.contains("the PR Watch app is not open"),
        "{}",
        said.err
    );
    server.stop();
}

#[test]
fn ui_kit_without_serve_says_how_to_start_it() {
    let w = World::new(&signed_in());
    for args in [&["ui-kit"][..], &["ui-kit", "--json"][..]] {
        let said = w.prw(args);
        assert_ne!(said.code, 0, "{}{}", said.out, said.err);
        assert!(said.err.contains(NO_SERVE), "{args:?}: {}", said.err);
    }
}

#[cfg(any(target_os = "macos", windows))]
fn a_missing_tool_is_installed_by_the_systems_installer() {
    let w = World::new(&signed_in());
    w.s.remove("claude");
    let name = if cfg!(windows) { "winget" } else { "brew" };
    w.s.install("fake-installer", name);
    let fixed = w.prw(&["install", "--fix", "claude"]);
    assert_eq!(fixed.code, 0, "{}{}", fixed.out, fixed.err);
    let calls = w.s.installer_calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    let said = calls[0].join(" ");
    let wanted = if cfg!(windows) {
        "Anthropic.ClaudeCode"
    } else {
        "install --cask claude-code"
    };
    assert!(said.contains(wanted), "{said}");

    // the check offers the same fix, as the line a person can run
    let checked = w.prw(&["install", "--check"]);
    assert!(
        checked.out.contains("Claude Code") && checked.out.contains(wanted),
        "{}",
        checked.out
    );
}

#[test]
fn install_links_the_prw_names_and_writes_a_small_skill_per_plain_name() {
    let w = World::new(&signed_in());
    let first = w.prw(&["install", "--skills", "--repo", "acme/api"]);
    assert_eq!(first.code, 0, "{}{}", first.out, first.err);
    let shipped = skill_link(&w, "prw-pr-review");
    assert_eq!(
        fs::read_link(&shipped).unwrap(),
        w.s.state().join("skills/prw-pr-review")
    );
    assert!(fs::read_to_string(shipped.join("SKILL.md"))
        .unwrap()
        .contains("of the release"));
    let small = skill_link(&w, "pr-review");
    assert!(
        !fs::symlink_metadata(&small).unwrap().is_symlink(),
        "a real folder of yours"
    );
    let text = fs::read_to_string(small.join("SKILL.md")).unwrap();
    assert!(
        text.contains("name: pr-review") && text.contains("`prw-pr-review`"),
        "{text}"
    );
    assert!(
        fs::symlink_metadata(skill_link(&w, "pr-fix")).is_err(),
        "a session-only skill has no small skill"
    );
    assert_eq!(
        fs::read_link(w.s.state().join("session-skills/skills/prw-pr-fix")).unwrap(),
        w.s.state().join("skills/prw-pr-fix")
    );
}

#[test]
fn a_plain_folder_of_yours_is_never_touched() {
    let w = World::new(&signed_in());
    let own = skill_link(&w, "write-ticket");
    fs::create_dir_all(&own).unwrap();
    fs::write(own.join("SKILL.md"), "mine\n").unwrap();
    let run = w.prw(&["install", "--skills", "--force", "--repo", "acme/api"]);
    assert_eq!(run.code, 0, "{}{}", run.out, run.err);
    assert_eq!(fs::read_to_string(own.join("SKILL.md")).unwrap(), "mine\n");
    assert!(
        fs::symlink_metadata(&own).unwrap().is_dir(),
        "still your folder, not a link"
    );
    assert!(skill_link(&w, "prw-write-ticket").is_symlink());
}

#[test]
fn a_small_skill_you_deleted_stays_gone() {
    let w = World::new(&signed_in());
    let first = w.prw(&["install", "--skills", "--repo", "acme/api"]);
    assert_eq!(first.code, 0, "{}{}", first.out, first.err);
    fs::remove_dir_all(skill_link(&w, "pr-review")).unwrap();
    let again = w.prw(&["install", "--skills"]);
    assert_eq!(again.code, 0, "{}{}", again.out, again.err);
    assert!(
        fs::symlink_metadata(skill_link(&w, "pr-review")).is_err(),
        "not back: {}",
        again.out
    );
}

#[test]
fn the_ticket_board_flags_are_refused_as_unknown() {
    let w = World::new(&signed_in());
    for flag in ["--ticket-board", "--no-ticket-board"] {
        let run = w.prw(&["install", flag, "--repo", "acme/api"]);
        assert_eq!(run.code, 2, "{flag}: {}{}", run.out, run.err);
        assert!(
            run.err.contains("is not a flag of any word"),
            "{flag}: {}",
            run.err
        );
    }
}

/// Guards the removal: an install never writes the board's folder in `~/.claude` and leaves a developer's link alone.
#[cfg(unix)]
#[test]
fn an_install_leaves_the_ticketboard_folder_alone() {
    let linked = World::new(&signed_in());
    let target = linked.s.root().join("my-board");
    fs::create_dir_all(&target).unwrap();
    let link = skill_link(&linked, "ticketboard");
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let done = linked.prw(&[
        "install",
        "--skills",
        "--ticket-workflow",
        "--repo",
        "acme/api",
    ]);
    assert_eq!(done.code, 0, "{}{}", done.out, done.err);
    assert_eq!(fs::read_link(&link).unwrap(), target, "still your link");
    assert!(!linked
        .s
        .home()
        .join(".claude/plugins/installed_plugins.json")
        .exists());

    let bare = World::new(&signed_in());
    let done = bare.prw(&[
        "install",
        "--skills",
        "--ticket-workflow",
        "--repo",
        "acme/api",
    ]);
    assert_eq!(done.code, 0, "{}{}", done.out, done.err);
    assert!(fs::symlink_metadata(skill_link(&bare, "ticketboard")).is_err());
}

mod first_run {
    //! The first run at /setup (part 3 of the first run, Settings and install): `prw serve` runs as a program in a temp HOME
    //! with the fake gh (its device login, its repos and its world of PRs), a fake brew, a fake claude and a release folder
    //! of three small skills. Screen 1 only when something blocks, screen 2 for everyone, Start watching and its end.
    use crate::common;

    use std::fs;
    use std::path::{Path, PathBuf};

    use common::ghworld::{answer, node, world_for};
    use common::server::{Reply, Server};
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const FORM: (&str, &str) = ("Content-Type", "application/x-www-form-urlencoded");
    const NOW: &str = "2026-10-31T10:00:00Z";
    const LIST: &str =
        "user/repos?per_page=100&sort=pushed&affiliation=owner,collaborator,organization_member";

    fn url(repo: &str) -> String {
        format!("https://api.github.com/repos/{repo}")
    }

    /// `count` lines of a search answer: the repo's url and when the PR was made.
    fn found(repo: &str, count: usize, made: &str) -> String {
        (0..count)
            .map(|_| format!("{}\t{made}\n", url(repo)))
            .collect()
    }

    /// The 41 repos you can see: acme/api (private), acme/web, acme/payments and 38 of others, in two owners.
    fn repo_list() -> String {
        let mut lines = vec![
            "acme/api\ttrue".to_string(),
            "acme/web\tfalse".into(),
            "acme/payments\tfalse".into(),
        ];
        lines.extend((0..38).map(|n| {
            format!(
                "{}/lib-{n}\tfalse",
                if n % 2 == 0 { "zeta" } else { "beta" }
            )
        }));
        lines.join("\n") + "\n"
    }

    /// The open PRs of one repo, all drafts: nothing in them starts a review.
    fn open(repo: &str, numbers: &[u32]) -> Vec<Value> {
        let name = repo.split('/').nth(1).unwrap();
        let prs: Vec<(u32, Value)> = numbers
            .iter()
            .map(|n| {
                (
                    *n,
                    node(*n, "someone", "A change", json!({"isDraft": true})),
                )
            })
            .collect();
        let list: String = numbers.iter().map(|n| format!("{n}\n")).collect();
        vec![
            answer(
                &[
                    "api",
                    &format!("repos/{repo}/pulls?state=open&per_page=100"),
                ],
                &[],
                list,
            ),
            answer(
                &["api", "graphql"],
                &[&format!("name={name}")],
                world_for(&prs).to_string(),
            ),
        ]
    }

    /// What the fake gh knows: signed in or not, who you opened and reviewed PRs for, and the 3 repos' open PRs.
    fn world(signed_in: bool, mine: bool, more: Vec<Value>) -> String {
        let mut answers = more;
        answers.push(if signed_in {
            json!({"args": ["auth", "status"], "stdout": "Logged in"})
        } else {
            json!({"args": ["auth", "status"], "stderr": "You are not logged in", "code": 1})
        });
        answers.push(json!({"args": ["auth", "login"], "early": "! First copy your one-time code: 8F2A-91C3\nPress Enter to open github.com in your browser...", "until": "login-ends"}));
        answers.push(json!({"args": ["api", "user"], "stdout": "octo-reviewer\n"}));
        if mine {
            let authored = found("acme/api", 12, "2026-10-20T10:00:00Z")
                + &found("acme/web", 4, "2026-10-01T10:00:00Z")
                + &found("acme/old", 2, "2026-07-03T10:00:00Z");
            let reviewed = found("acme/api", 31, "2026-10-20T10:00:00Z")
                + &found("acme/web", 9, "2026-10-01T10:00:00Z")
                + &found("acme/payments", 6, "2026-10-02T10:00:00Z");
            answers.push(
            json!({"args": ["api", "search/issues"], "has": ["author:@me"], "stdout": authored}),
        );
            answers.push(json!({"args": ["api", "search/issues"], "has": ["reviewed-by:@me"], "stdout": reviewed}));
        } else {
            answers.push(json!({"args": ["api", "search/issues"], "stdout": ""}));
        }
        answers.push(json!({"args": ["api", LIST], "stdout": repo_list()}));
        answers.push(json!({"args": ["api", "repos/acme/ghost"], "stderr": "Could not resolve to a Repository (HTTP 404)", "code": 1}));
        answers.push(
            json!({"args": ["api", "repos/acme/extra"], "stdout": "{\"n\": \"acme/extra\"}"}),
        );
        for repo in ["acme/api", "acme/web", "acme/payments"] {
            answers.push(
                json!({"args": ["api", &format!("repos/{repo}")], "stdout": "{\"n\": \"x\"}"}),
            );
        }
        answers.extend(open("acme/api", &[1, 2, 3]));
        answers.extend(open("acme/web", &[4, 5]));
        answers.extend(open("acme/payments", &[6, 7]));
        json!({ "answers": answers }).to_string()
    }

    struct First {
        s: Sandbox,
        env: Vec<(String, String)>,
    }

    impl First {
        fn new(world: &str) -> First {
            let s = Sandbox::new(PRW);
            s.remove("claude"); // a machine without Claude Code
            fs::remove_file(s.state().join("config.json")).unwrap();
            s.world(world);
            let release = s.root().join("release");
            for name in ["prw-pr-review", "prw-write-ticket", "prw-ticket-workflow"] {
                let folder = release.join("skills").join(name);
                fs::create_dir_all(&folder).unwrap();
                fs::write(
                    folder.join("SKILL.md"),
                    format!("# {name} of the release\n"),
                )
                .unwrap();
            }
            let bin = s.bin().to_string_lossy().into_owned();
            let system = only_git(s.root());
            let path = std::env::join_paths([bin.as_str(), system.to_str().unwrap()]).unwrap();
            let env = vec![
                (
                    "PRW_RELEASE_DIR".into(),
                    release.to_string_lossy().into_owned(),
                ),
                (
                    "PRW_PLACES".into(),
                    s.root().join("nowhere").to_string_lossy().into_owned(),
                ),
                ("PATH".into(), path.to_string_lossy().into_owned()),
                ("PRW_NOW".into(), NOW.into()),
            ];
            First { s, env }
        }

        fn serve(&self) -> Server {
            let env: Vec<(&str, &str)> = self
                .env
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            Server::start(&self.s, &env)
        }
    }

    /// A folder holding only git, linked from where the system keeps it: the system's own `gh` (Linux has one in
    /// `/usr/bin`) must not answer for the sandbox's.
    fn only_git(root: &Path) -> PathBuf {
        let folder = root.join("system");
        fs::create_dir_all(&folder).unwrap();
        let git = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
            .map(|dir| dir.join(format!("git{}", std::env::consts::EXE_SUFFIX)))
            .find(|file| file.is_file())
            .expect("git is installed");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&git, folder.join("git")).unwrap();
        #[cfg(not(unix))]
        fs::copy(&git, folder.join("git.exe")).unwrap();
        folder
    }

    /// The reply as a browser reads it: minijinja writes a slash as `&#x2f;`.
    fn decoded(mut reply: Reply) -> Reply {
        reply.body = reply.body.replace("&#x2f;", "/");
        reply
    }

    fn page(server: &Server, path: &str) -> Reply {
        decoded(server.get(&format!(
            "{path}{}t={}",
            common::server::join(path),
            server.token
        )))
    }

    /// An htmx request: the answer is a part of the page.
    fn part(server: &Server, method: &str, path: &str, body: &str) -> Reply {
        let origin = format!("http://127.0.0.1:{}", server.port);
        let with = format!("{path}{}t={}", common::server::join(path), server.token);
        decoded(server.ask(
            method,
            &with,
            &[("Origin", &origin), ("HX-Request", "true"), FORM],
            body,
        ))
    }

    /// The repos that are ticked in a screen, in the order shown.
    fn ticked(html: &str) -> Vec<String> {
        html.split("name=\"repo\" value=\"")
            .skip(1)
            .filter_map(|rest| {
                let (value, after) = rest.split_once('"')?;
                after
                    .trim_start()
                    .starts_with("checked")
                    .then(|| value.to_string())
            })
            .collect()
    }

    fn shown(html: &str) -> Vec<String> {
        html.split("name=\"repo\" value=\"")
            .skip(1)
            .filter_map(|rest| rest.split_once('"').map(|(value, _)| value.to_string()))
            .collect()
    }

    fn wait_for(server: &Server, path: &str, text: &str) -> String {
        let ends = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while std::time::Instant::now() < ends {
            let reply = part(server, "GET", path, "");
            if reply.body.contains(text) {
                return reply.body;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        panic!(
            "{path} never said {text:?}: {}",
            part(server, "GET", path, "").body
        );
    }

    #[test]
    fn the_first_runs_errors_keep_their_words() {
        use prw_firstrun::{checkline::CheckLine, Error};
        let failed = json!({"steps": [{"state": "failed", "lines": [
            {"text": "acme/api: Not Found"}, {"text": "acme/web: Not Found"}]}]});
        let said = CheckLine {
            steps: &failed,
            said: "did not run",
        }
        .result()
        .unwrap_err()
        .to_string();
        assert_eq!(said, "acme/api: Not Found; acme/web: Not Found");
        let silent = json!({"steps": [{"state": "failed", "lines": []}]});
        let said = CheckLine {
            steps: &silent,
            said: "did not run",
        }
        .result()
        .unwrap_err()
        .to_string();
        assert_eq!(said, "did not run");
        assert_eq!(Error::NoGh.to_string(), "gh is not installed");
        let cannot = Error::from(std::io::Error::other("no such file"));
        assert_eq!(cannot.to_string(), "gh cannot run: no such file");
    }

    #[test]
    fn screen_one_is_there_only_when_something_blocks_and_sign_in_shows_the_code() {
        let w = First::new(&world(false, true, vec![]));
        let server = w.serve();
        let status = server.api("GET", "/api/status", &json!({})).json();
        assert_eq!(status["configured"], false);
        assert_eq!(
            server.get(&format!("/?t={}", server.token)).code,
            303,
            "no config: the page leads to /setup"
        );

        let first = page(&server, "/setup");
        assert_eq!(first.code, 200, "{}", first.body);
        assert!(
            first.body.contains(r#"id="screen-before""#),
            "{}",
            first.body
        );
        assert!(
            first.body.contains("GitHub: not signed in")
                && first.body.contains("Sign in to GitHub")
        );
        assert!(
        first.body.contains("Claude Code is not installed")
            && first.body.contains(
                "Optional: without it PR Watch watches and notifies, and Claude does not review."
            )
    );
        assert!(first.body.contains("Sign in to GitHub first.") && first.body.contains("disabled"));
        assert!(
            first.body.contains("Ready: git"),
            "what is ready folds: {}",
            first.body
        );
        assert!(
            first.body.contains("window.prwatchBeforeClose")
                || first.body.contains("/setup/page.js")
        );
        assert!(page(&server, "/setup/page.js")
            .body
            .contains("prwatchBeforeClose"));

        let began = part(&server, "POST", "/setup/login", "host=github.com");
        assert_eq!(began.code, 200, "{}", began.body);
        let code = wait_for(&server, "/setup/before", "8F2A-91C3");
        assert!(code.contains("Your code") && code.contains("Copy code"));
        assert!(code.contains("github.com/login/device") && code.contains("Waiting for GitHub…"));
        let calls = w.s.gh_calls();
        let login = calls
            .iter()
            .find(|c| c.starts_with(&["auth".to_string(), "login".to_string()]))
            .expect("gh auth login ran");
        for word in [
            "--hostname",
            "github.com",
            "--web",
            "--git-protocol",
            "https",
            "--scopes",
            "repo,read:org",
        ] {
            assert!(login.contains(&word.to_string()), "{login:?}");
        }

        // gh ends well and the world says signed in: the row turns green and Continue goes on.
        w.s.world(&world(true, true, vec![]));
        fs::write(w.s.root().join("login-ends"), "").unwrap();
        let done = wait_for(&server, "/setup/before", "Ready: ");
        assert!(
            !done.contains("Sign in to GitHub first.") && done.contains("Continue"),
            "{done}"
        );
        let two = page(&server, "/setup/repos");
        assert!(two.body.contains(r#"id="screen-repos""#));
        server.stop();
    }

    #[test]
    fn a_missing_gh_blocks_with_its_fix_and_a_missing_claude_is_installed_by_the_installer() {
        let w = First::new(&world(true, true, vec![]));
        fs::remove_file(
            w.s.bin()
                .join(format!("gh{}", std::env::consts::EXE_SUFFIX)),
        )
        .unwrap();
        let server = w.serve();
        let first = page(&server, "/setup").body;
        assert!(
            first.contains(r#"id="screen-before""#) && first.contains("GitHub CLI"),
            "{first}"
        );
        assert!(
            first.contains("Sign in to GitHub first.") || first.contains("Continue"),
            "{first}"
        );
        assert!(
            first.contains("Install GitHub CLI") || first.contains("cli.github.com"),
            "{first}"
        );
        // The optional row's grey line sits behind its "?" once: not beside it too.
        let note =
            "Optional: without it PR Watch watches and notifies, and Claude does not review.";
        assert_eq!(first.matches(note).count(), 1, "{first}");
        assert!(
            first.contains(&format!(r#"<span class="tip">{note}"#))
                && !first.contains("class=\"meta\">Optional"),
            "{first}"
        );
        server.stop();

        #[cfg(any(target_os = "macos", windows))]
        {
            let w = First::new(&world(true, true, vec![]));
            w.s.install(
                "fake-installer",
                if cfg!(windows) { "winget" } else { "brew" },
            );
            let server = w.serve();
            let two = page(&server, "/setup");
            assert!(
                two.body.contains(r#"id="screen-repos""#),
                "ready: screen 2 at once"
            );
            assert!(
                two.body.contains("Install Claude Code")
                    && two.body.contains("Off until Claude Code is installed."),
                "{}",
                two.body
            );
            let fixed = part(&server, "POST", "/setup/fix", "tool=claude");
            assert_eq!(fixed.code, 200, "{}", fixed.body);
            let calls = w.s.installer_calls();
            assert_eq!(calls.len(), 1, "{calls:?}");
            assert!(calls[0].join(" ").contains(if cfg!(windows) {
                "Anthropic.ClaudeCode"
            } else {
                "install --cask claude-code"
            }));
            server.stop();
        }
    }

    fn without_gh() -> First {
        let w = First::new(&world(true, true, vec![]));
        fs::remove_file(
            w.s.bin()
                .join(format!("gh{}", std::env::consts::EXE_SUFFIX)),
        )
        .unwrap();
        w
    }

    fn the_installer(w: &First) {
        w.s.install(
            "fake-installer",
            if cfg!(windows) { "winget" } else { "brew" },
        );
    }

    #[test]
    #[cfg(any(target_os = "macos", windows))]
    fn a_failed_install_keeps_its_problem_until_pressed_again() {
        let w = without_gh();
        let server = w.serve();
        let failed = part(&server, "POST", "/setup/fix", "tool=gh");
        assert!(failed.body.contains("no installer here: download it from"));
        let later = part(&server, "GET", "/setup/before", "").body;
        assert!(
            later.contains("no installer here: download it from"),
            "{later}"
        );
        the_installer(&w);
        part(&server, "POST", "/setup/fix", "tool=gh");
        let again = part(&server, "GET", "/setup/before", "").body;
        assert!(
            !again.contains("no installer here: download it from") && again.contains("GitHub CLI"),
            "{again}"
        );
        server.stop();
    }

    #[test]
    #[cfg(any(target_os = "macos", windows))]
    fn a_running_installer_says_installing_across_the_redraw() {
        let w = without_gh();
        the_installer(&w);
        let hold = w.s.root().join("installer-holds");
        fs::write(&hold, "").unwrap();
        let server = w.serve();
        std::thread::scope(|scope| {
            let pressed = scope.spawn(|| part(&server, "POST", "/setup/fix", "tool=gh"));
            let busy = wait_for(&server, "/setup/before", ">Installing…</button>");
            assert!(busy.contains(r#"disabled hx-post="/setup/fix"#), "{busy}");
            fs::remove_file(&hold).unwrap();
            pressed.join().unwrap();
        });
        let done = part(&server, "GET", "/setup/before", "").body;
        assert!(!done.contains(">Installing…</button>"), "{done}");
        server.stop();
    }

    #[test]
    fn only_the_first_missing_row_has_the_main_button() {
        let w = without_gh();
        let server = w.serve();
        let before = part(&server, "GET", "/setup/before", "").body;
        let main = before.matches("primary\"").count();
        assert_eq!(main, 1, "{before}");
        let gh = before.split("tool\": \"gh").next().unwrap_or_default();
        assert!(gh.rfind("primary").is_some(), "{before}");
        assert!(!before.contains(r#"<button class="primary" hx-get="/setup/repos"#));
        server.stop();
    }

    #[test]
    #[cfg(any(target_os = "macos", windows))]
    fn a_dropped_request_does_not_leave_the_row_installing() {
        use std::io::Write;
        let w = without_gh();
        the_installer(&w);
        let hold = w.s.root().join("installer-holds");
        fs::write(&hold, "").unwrap();
        let server = w.serve();
        let mut socket = std::net::TcpStream::connect(("127.0.0.1", server.port)).unwrap();
        let body = "tool=gh";
        write!(
            socket,
            "POST /setup/fix?t={} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\nHX-Request: true\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}",
            server.token,
            body.len(),
            port = server.port
        )
        .unwrap();
        wait_for(&server, "/setup/before", ">Installing…</button>");
        drop(socket);
        std::thread::sleep(std::time::Duration::from_millis(300));
        fs::remove_file(&hold).unwrap();
        let ends = std::time::Instant::now() + std::time::Duration::from_secs(30);
        let mut now = String::new();
        while std::time::Instant::now() < ends {
            now = part(&server, "GET", "/setup/before", "").body;
            if !now.contains(">Installing…</button>") {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert!(!now.contains(">Installing…</button>"), "{now}");
        server.stop();
    }

    #[test]
    fn without_gh_the_sign_in_row_waits_with_no_button() {
        let w = without_gh();
        let server = w.serve();
        let first = page(&server, "/setup").body;
        assert!(
            first.contains("GitHub: not signed in")
                && first.contains("After the GitHub CLI is installed.")
                && !first.contains("/setup/login"),
            "{first}"
        );
        server.stop();
    }

    #[test]
    fn screen_two_ticks_what_you_worked_in_and_searches_and_adds() {
        let w = First::new(&world(true, true, vec![]));
        let server = w.serve();
        let two = page(&server, "/setup").body;
        assert!(
            two.contains(r#"id="screen-repos""#) && !two.contains(r#"id="screen-before""#),
            "{two}"
        );
        assert!(
            two.contains("octo-reviewer") && two.contains("github.com") && two.contains("Change")
        );
        assert_eq!(
            ticked(&two),
            ["acme/api", "acme/web", "acme/payments"],
            "{two}"
        );
        assert!(
            !shown(&two).contains(&"acme/old".to_string()),
            "a PR of 120 days ago ticks nothing"
        );
        for text in [
            "12 PRs · 31 reviews",
            "4 PRs · 9 reviews",
            "6 reviews",
            "private",
            "Search all your repos (41)",
            "Your PRs and reviews, last 90 days",
            "Automatic review",
        ] {
            assert!(two.contains(text), "{text}: {two}");
        }
        let asked: Vec<String> =
            w.s.gh_calls()
                .iter()
                .filter(|c| c.contains(&"search/issues".to_string()))
                .map(|c| c.join(" "))
                .collect();
        assert!(
            asked
                .iter()
                .all(|call| call.contains("created:>=2026-08-02")
                    || call.contains("updated:>=2026-08-02")),
            "{asked:?}"
        );

        // the search narrows the 41 repos and groups them by owner; what is ticked stays ticked
        let found = part(&server, "GET", "/setup/search?q=lib-1", "").body;
        assert!(
            found.contains("zeta") && found.contains("beta") && found.contains(r#"class="owner""#),
            "{found}"
        );
        assert!(
            shown(&found).iter().all(|repo| repo.contains("lib-1")),
            "{found}"
        );
        let web = part(&server, "GET", "/setup/search?q=web", "").body;
        assert_eq!(shown(&web), ["acme/web"], "{web}");

        // Add refuses a repo gh cannot read with gh's reason, and takes another, ticked
        let ghost = part(&server, "POST", "/setup/add", "add=acme%2Fghost");
        assert!(
            ghost.body.contains("Could not resolve to a Repository")
                && ticked(&ghost.body).is_empty(),
            "{}",
            ghost.body
        );
        let extra = part(&server, "POST", "/setup/add", "add=acme%2Fextra");
        assert_eq!(ticked(&extra.body), ["acme/extra"], "{}", extra.body);

        // Automatic review is off and dimmed while claude is missing
        assert!(
            two.contains("Off until Claude Code is installed.")
                && two.contains("Install Claude Code"),
            "{two}"
        );
        w.s.install("fake-tty", "claude");
        let with = page(&server, "/setup").body;
        assert!(
            !with.contains("Off until Claude Code is installed.")
                && with.contains(r#"name="review" checked"#),
            "{with}"
        );
        server.stop();

        // With none of your PRs nothing is ticked, and it says so.
        let w = First::new(&world(true, false, vec![]));
        let server = w.serve();
        let none = page(&server, "/setup").body;
        assert!(
            ticked(&none).is_empty()
                && none.contains(
                    "No PR of yours in the last 90 days, so nothing is ticked. Search your repos."
                ),
            "{none}"
        );
        server.stop();
    }

    #[test]
    fn add_counts_the_new_repo_and_refuses_one_already_listed() {
        let w = First::new(&world(true, true, vec![]));
        let server = w.serve();
        let extra = part(
            &server,
            "POST",
            "/setup/add",
            "add=acme%2Fextra&repo=acme%2Fapi&repo=acme%2Fweb",
        )
        .body;
        assert!(
            extra.contains(r#"id="navnote""#) && extra.contains("3 repos"),
            "{extra}"
        );
        let twice = part(
            &server,
            "POST",
            "/setup/add",
            "add=acme%2Fweb&shown=acme%2Fweb",
        )
        .body;
        assert!(
            twice.contains("acme/web is already in the list above.") && ticked(&twice).is_empty(),
            "{twice}"
        );
        let ticked_one = part(
            &server,
            "POST",
            "/setup/add",
            "add=ACME%2Fweb&repo=acme%2Fweb",
        )
        .body;
        assert!(
            ticked_one.contains("ACME/web is already in the list above."),
            "a ticked repo of a search, in other letters: {ticked_one}"
        );
        server.stop();
    }

    #[test]
    fn a_search_that_finds_nothing_says_so() {
        let w = First::new(&world(true, true, vec![]));
        let server = w.serve();
        let said = "No repo of yours has";
        let nothing = part(&server, "GET", "/setup/search?q=zzz", "").body;
        assert!(nothing.contains(said), "{nothing}");
        for found in ["/setup/search?q=web", "/setup/search?q="] {
            let body = part(&server, "GET", found, "").body;
            assert!(!body.contains(said), "{found}: {body}");
        }
        server.stop();
    }

    #[test]
    fn start_watching_saves_installs_checks_and_ends_with_what_can_wait() {
        let w = First::new(&world(true, true, vec![]));
        w.s.install("fake-tty", "claude");
        let own =
            w.s.home()
                .join(".claude")
                .join("skills")
                .join("write-ticket");
        fs::create_dir_all(&own).unwrap();
        fs::write(own.join("SKILL.md"), "mine\n").unwrap();
        let server = w.serve();
        let body = "repo=acme%2Fapi&repo=acme%2Fweb&repo=acme%2Fpayments&review=on";
        let summary = part(&server, "POST", "/setup/summary", body).body;
        assert!(
            summary.contains("3 repos · checks every 1 min · notifications on"),
            "{summary}"
        );
        let end = part(&server, "POST", "/setup/start", body);
        assert_eq!(end.code, 200, "{}", end.body);
        for text in [
            "Watching 3 repos",
            "The first check passed",
            "Settings saved",
            "GitHub login OK (octo-reviewer)",
            "Repos readable",
            "The watcher started",
            "Review skills installed",
            "First check OK: 3 repos, 7 open PRs",
            "Later, when you want them",
            "/settings/jira",
            "/settings/usage",
            "/settings/claude",
            "/settings/updates",
            "Open the dashboard",
        ] {
            assert!(end.body.contains(text), "{text}: {}", end.body);
        }
        let config: Value =
            serde_json::from_str(&fs::read_to_string(w.s.state().join("config.json")).unwrap())
                .unwrap();
        assert_eq!(config["me"], "octo-reviewer");
        assert_eq!(config["github_host"], "github.com");
        assert_eq!(config["auto_review"]["on"], true);
        let repos: Vec<&str> = config["repos"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["repo"].as_str().unwrap())
            .collect();
        assert_eq!(repos, ["acme/api", "acme/web", "acme/payments"]);
        assert!(w.s.state().join("config.json.bak").is_file());
        assert_eq!(
            fs::read_to_string(own.join("SKILL.md")).unwrap(),
            "mine\n",
            "a write-ticket of yours stays yours"
        );
        assert!(w
            .s
            .home()
            .join(".claude")
            .join("skills")
            .join("prw-pr-review")
            .exists());

        // a re-run shows the saved repos ticked and the switch as saved
        let again = page(&server, "/setup").body;
        assert!(
            again.contains(r#"id="screen-repos""#)
                && ticked(&again).len() == 3
                && again.contains(r#"name="review" checked"#),
            "{again}"
        );
        server.stop();
    }

    #[test]
    fn a_repo_that_fails_the_first_check_is_named_and_back_keeps_the_ticks() {
        let broken = vec![
            json!({"args": ["api", "repos/acme/web/pulls?state=open&per_page=100"], "stderr": "boom", "code": 1}),
        ];
        let w = First::new(&world(true, true, broken));
        let server = w.serve();
        let end = part(
            &server,
            "POST",
            "/setup/start",
            "repo=acme%2Fapi&repo=acme%2Fweb",
        );
        assert!(
            end.body.contains("acme/web") && end.body.contains("boom"),
            "{}",
            end.body
        );
        assert!(!end.body.contains("The first check passed"), "{}", end.body);
        assert!(end.body.contains("Back"), "{}", end.body);
        server.stop();

        // a repo gh cannot read stops before anything is written
        let w = First::new(&world(true, true, vec![]));
        let server = w.serve();
        let end = part(&server, "POST", "/setup/start", "repo=acme%2Fghost");
        assert!(
            end.body.contains("Could not resolve to a Repository"),
            "{}",
            end.body
        );
        assert!(!w.s.state().join("config.json").exists());
        server.stop();
    }

    #[test]
    fn a_team_preset_ticks_its_repos_and_the_old_setup_addresses_are_gone() {
        let w = First::new(&world(true, true, vec![]));
        fs::write(
            w.s.state().join("presets.json"),
            json!({"presets": [{"title": "Core", "host": "github.com", "jira_team": "CORE", "check_interval": 120,
                "repos": [{"repo": "acme/extra", "name": "extra", "auto_review": true}]}]})
            .to_string(),
        )
        .unwrap();
        let pages = w.s.root().join("install").join("dashboard");
        fs::create_dir_all(&pages).unwrap();
        fs::write(pages.join("index.html"), "<html></html>").unwrap();
        let page_dir = pages.to_string_lossy().into_owned();
        let mut env: Vec<(&str, &str)> = w
            .env
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        env.push(("PRW_PAGE_DIR", &page_dir));
        let server = Server::start(&w.s, &env);
        let two = page(&server, "/setup").body;
        assert!(two.contains("Your team") && two.contains("Core"), "{two}");
        // The grey lines of screen 2 sit behind a "?" with the words unchanged; no grey hint is left beside them.
        assert!(
        two.contains(r#"<span class="tip">Use it ticks the team's repos and fills in its hours and how often it checks."#)
            && two.contains(r#"<span class="tip">Claude reviews new PRs and pushes in these repos by itself"#)
            && !two.contains("class=\"hint\">Use it"),
        "{two}"
    );
        let used = part(&server, "POST", "/setup/team", "team=Core&repo=acme%2Fapi").body;
        assert!(
            ticked(&used).contains(&"acme/extra".to_string())
                && ticked(&used).contains(&"acme/api".to_string()),
            "{used}"
        );
        let end = part(
            &server,
            "POST",
            "/setup/start",
            "repo=acme%2Fapi&repo=acme%2Fextra&preset=Core",
        );
        assert!(
            end.body.contains("Watching 2 repos") || end.body.contains("acme/extra"),
            "{}",
            end.body
        );
        let config: Value =
            serde_json::from_str(&fs::read_to_string(w.s.state().join("config.json")).unwrap())
                .unwrap();
        assert_eq!(config["check_interval"], 120, "the preset's interval");

        // the setup's old addresses: state is gone, the rest answer as before
        for gone in [
            "state", "fix", "login", "readable", "jira", "install", "progress", "import",
        ] {
            let reply = if gone == "state" || gone == "progress" {
                server.api("GET", &format!("/api/setup/{gone}"), &json!({}))
            } else {
                server.api("POST", &format!("/api/setup/{gone}"), &json!({}))
            };
            assert_eq!(reply.code, 404, "{gone}: {}", reply.body);
        }
        assert_eq!(
            server
                .api("POST", "/api/setup/uninstall", &json!({"preview": true}))
                .code,
            200
        );
        server.stop();
    }

    #[test]
    fn the_setup_pages_come_from_the_packed_copy_too() {
        let w = First::new(&world(true, true, vec![]));
        let mut env: Vec<(&str, &str)> = w
            .env
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        env.push(("PRW_TEMPLATES", "embedded"));
        let server = Server::start(&w.s, &env);
        let two = page(&server, "/setup");
        assert!(
            two.body.contains(r#"id="screen-repos""#) && !two.body.contains("tower-livereload"),
            "{}",
            two.body
        );
        assert_eq!(page(&server, "/setup/before").code, 200);
        server.stop();
    }

    #[test]
    fn start_watching_again_keeps_groups_rules_reference_repos_and_a_ticked_repos_own_settings() {
        let w = First::new(&world(true, true, vec![]));
        w.s.install("fake-tty", "claude");
        let reference = w.s.home().join("arch");
        fs::create_dir_all(&reference).unwrap();
        let before = json!({
            "me": "octo-reviewer",
            "groups": {"mobile": ["bo", "bea"]},
            "rules": [{"repo": "web", "review_level": "none"}],
            "reference_repos": [reference.to_string_lossy()],
            "repos": [
                {"repo": "acme/api", "name": "gateway", "auto_review": false, "review_level": "comments",
                 "auto_approve": true, "suggest_conflicts": false, "investigate_checks": true,
                 "auto_rebase": {"check": "make test"}},
                {"repo": "acme/gone", "name": "gone"}
            ],
        });
        w.s.config(&before.to_string());
        let server = w.serve();
        let body = "repo=acme%2Fapi&repo=acme%2Fweb&review=on";
        let end = part(&server, "POST", "/setup/start", body);
        assert_eq!(end.code, 200, "{}", end.body);
        let config: Value =
            serde_json::from_str(&fs::read_to_string(w.s.state().join("config.json")).unwrap())
                .unwrap();
        for key in ["groups", "rules", "reference_repos"] {
            assert_eq!(config[key], before[key], "{key}");
        }
        assert_eq!(
            config["repos"][0], before["repos"][0],
            "a ticked repo keeps its own"
        );
        assert_eq!(config["repos"][1]["repo"], "acme/web");
        assert_eq!(
            config["repos"].as_array().unwrap().len(),
            2,
            "an unticked repo goes"
        );
        server.stop();
    }
}

mod install_error_words {
    #[test]
    fn the_install_errors_keep_their_words() {
        use prw_install::{Error, HookError, ReleaseError, SkillsError};
        use std::io;
        use std::path::PathBuf;
        let path = || PathBuf::from("/a/b");
        let gone = || io::Error::other("gone");
        let said = |error: Error| error.to_string();
        assert_eq!(
            said(HookError::NoHome.into()),
            "your home folder is not known"
        );
        assert_eq!(
            ReleaseError::OwnPlace(gone()).to_string(),
            "prw's own place is not known: gone"
        );
        assert_eq!(
            HookError::OwnPlace(gone()).to_string(),
            "prw's own place is not known: gone"
        );
        assert_eq!(
            SkillsError::NoHome.to_string(),
            "your home folder is not known"
        );
        assert_eq!(
            ReleaseError::NotFound.to_string(),
            "the release's skills are not found: set PRW_RELEASE_DIR"
        );
        assert_eq!(
            said(Error::from(SkillsError::File {
                path: path(),
                why: gone()
            })),
            "/a/b: gone"
        );
        assert_eq!(
            said(
                SkillsError::Io {
                    step: "the skill is not read",
                    why: gone()
                }
                .into()
            ),
            "the skill is not read: gone"
        );
        assert_eq!(
            said(Error::NotMade {
                path: path(),
                why: gone()
            }),
            "/a/b is not made: gone"
        );
        assert_eq!(
            said(Error::NotRemoved {
                path: path(),
                why: gone()
            }),
            "/a/b is not removed: gone"
        );
        assert_eq!(
            said(Error::NotPurging(path())),
            "not purging: the state folder is /a/b"
        );
        assert_eq!(
            said(Error::from(HookError::Misshaped(path()))),
            "/a/b has hooks that are not shaped as Claude Code's settings"
        );
        assert_eq!(
            said(Error::Missing {
                what: "GitHub CLI".into(),
                fix: "brew install gh".into()
            }),
            "GitHub CLI not found; install it: brew install gh"
        );
        assert_eq!(
            said(Error::NotSignedIn {
                host: "github.com".into(),
                why: "no token".into()
            }),
            "gh is not signed in to github.com (no token): run gh auth login --hostname github.com"
        );
        assert_eq!(
            said(Error::BadConfig {
                field: "me".into(),
                why: "not valid".into()
            }),
            "config.json is not written: me: not valid"
        );
        assert_eq!(
            said(Error::from(SkillsError::Skill {
                name: "prw-x".into(),
                step: "not linked".into(),
                why: gone()
            })),
            "skill prw-x: not linked: gone"
        );
        assert_eq!(said(Error::from(SkillsError::WhichSkill)), "Which skill?");
        assert_eq!(said(Error::from(SkillsError::WhichFile)), "Which file?");
    }
}

mod the_waiting_prs_hook_of_the_real_home {
    use super::*;

    const STALE: &str = r#"{"hooks": {"SessionStart": [{"hooks": [{"type": "command", "command": "\"/x/prw\" session-start --watched-only --state-dir \"/private/tmp/gone/mine\""}]}]}}"#;

    /// A home outside every temp folder: the user's real one, as far as the guard can tell.
    fn real_home(name: &str) -> std::path::PathBuf {
        let home =
            Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(home.join(".claude")).unwrap();
        home
    }

    #[test]
    fn a_temp_state_folder_cannot_rewrite_the_real_settings() {
        let w = World::new(&signed_in());
        let home = real_home("guard");
        let file = home.join(".claude").join("settings.json");
        fs::write(&file, STALE).unwrap();
        let home_text = home.to_string_lossy().into_owned();
        let mut env: Vec<(&str, &str)> = w
            .env
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        env.push(("HOME", &home_text));
        env.push(("USERPROFILE", &home_text));
        let run = w.s.prw_with(
            &env,
            "",
            &["install", "--session-list", "--repo", "acme/api"],
        );
        let said = format!("{}{}", run.out, run.err);
        assert!(
            said.contains("is not your PR Watch folder (~/.pr-watch)"),
            "{said}"
        );
        assert_eq!(fs::read_to_string(&file).unwrap(), STALE, "left as it was");
        let _ = fs::remove_dir_all(&home);
    }

    fn start_serve(w: &World, own: &Path) {
        let mut command = w.s.command(Path::new(PRW));
        command.arg("serve").env("PRW_STATE_DIR", own);
        drop(Server::spawn(command));
    }

    fn own_folder(w: &World, session_list: bool) -> std::path::PathBuf {
        let own = w.s.home().join(".pr-watch");
        fs::create_dir_all(&own).unwrap();
        fs::write(
            own.join("config.json"),
            json!({"repos": [], "session_list": session_list}).to_string(),
        )
        .unwrap();
        let file = w.s.home().join(".claude").join("settings.json");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, STALE).unwrap();
        own
    }

    #[test]
    fn a_stale_entry_is_replaced_at_start_when_the_list_is_on() {
        let w = World::new(&signed_in());
        let own = own_folder(&w, true);
        start_serve(&w, &own);
        let text = fs::read_to_string(w.s.home().join(".claude").join("settings.json")).unwrap();
        assert!(!text.contains("gone"), "{text}");
        assert!(
            text.contains("UserPromptSubmit") && text.contains("session-start"),
            "{text}"
        );
        assert!(
            !text.contains("--state-dir"),
            "the own folder needs none: {text}"
        );
    }

    #[test]
    fn an_entry_is_taken_out_at_start_when_the_list_is_off() {
        let w = World::new(&signed_in());
        let own = own_folder(&w, false);
        start_serve(&w, &own);
        let text = fs::read_to_string(w.s.home().join(".claude").join("settings.json")).unwrap();
        assert!(!text.contains("session-start"), "{text}");
    }
}
