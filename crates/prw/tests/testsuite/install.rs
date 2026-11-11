//! `prw install`, `prw uninstall` and `prw setup`, run as programs in a temp HOME with the fake gh, a fake installer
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
fn the_ticket_board_install_starts_claude_with_telemetry_off() {
    let w = World::new(&signed_in());
    let done = w.prw(&["install", "--ticket-board", "--repo", "acme/api"]);
    assert_eq!(done.code, 0, "{}{}", done.out, done.err);
    assert!(common::quiet_starts(&w.s) >= 1);
}
