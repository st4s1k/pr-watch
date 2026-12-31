use crate::common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use common::server::Server;
use common::PRW;
use prw_types::clock;
use serde_json::{json, Value};
use testkit::{Run, Sandbox};

fn signed_in() -> String {
    json!({"answers": [
        {"call": "GET user", "body": {"login": "octo"}},
        {"call": "GET repos/acme/api", "body": {"full_name": "acme/api"}},
    ]})
    .to_string()
}

fn signed_out() -> String {
    json!({"answers": [
        {"call": "GET user", "status": 401, "body": {"message": "Bad credentials"}},
    ]})
    .to_string()
}

const THIN: &str = "THIN-SKILL.example.md";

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
            ("prw-chat-widgets", None),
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
        let mut entries = vec![s.bin()];
        if let Some(git_dir) = std::env::var_os("PATH").and_then(|current| {
            std::env::split_paths(&current).find(|dir| {
                dir.join(format!("git{}", std::env::consts::EXE_SUFFIX))
                    .is_file()
            })
        }) {
            entries.push(git_dir);
        }
        if cfg!(unix) {
            entries.push(Path::new("/usr/bin").to_path_buf());
            entries.push(Path::new("/bin").to_path_buf());
        }
        let path = std::env::join_paths(&entries).unwrap();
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

    fn env(&self) -> Vec<(&str, &str)> {
        self.env
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect()
    }

    fn prw(&self, args: &[&str]) -> Run {
        self.s.prw_with(&self.env(), "", args)
    }

    fn start_app(&self, state: &Path) {
        let state = state.to_string_lossy();
        let mut env = self.env();
        env.push(("PRW_STATE_DIR", &state));
        Server::start(&self.s, &env).stop();
    }

    fn settings(&self) -> Value {
        let text = fs::read_to_string(self.s.home().join(".claude").join("settings.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    }
}

fn snapshot(s: &Sandbox) -> BTreeMap<String, String> {
    fn walk(root: &Path, at: &Path, found: &mut BTreeMap<String, String>) {
        for entry in fs::read_dir(at).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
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

#[cfg(unix)]
#[test]
fn an_earlier_link_of_a_session_only_skill_moves_to_its_prw_name_once_and_its_edit_goes_along() {
    let w = World::new(&signed_in());
    let first = w.prw(&["install", "--skills", "--repo", "acme/api"]);
    assert_eq!(first.code, 0, "{}{}", first.out, first.err);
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
    the_uninstall_press_keeps_your_settings();
    #[cfg(any(target_os = "macos", windows))]
    a_missing_tool_is_installed_by_the_systems_installer();
}

fn install_writes_the_config_and_the_skills_once() {
    let w = World::new(&signed_in());
    let own = skill_link(&w, "write-ticket");
    fs::create_dir_all(&own).unwrap();
    fs::write(own.join("SKILL.md"), "mine\n").unwrap();

    let first = w.prw(&["install", "--skills", "--repo", "acme/api"]);
    assert_eq!(first.code, 0, "{}{}", first.out, first.err);
    let config: Value =
        serde_json::from_str(&fs::read_to_string(w.s.state().join("config.json")).unwrap())
            .unwrap();
    assert!(config.get("me").is_none(), "{config}");
    assert!(config.get("github_host").is_none(), "{config}");
    assert_eq!(config["repos"][0]["repo"], "acme/api");
    assert!(
        fs::symlink_metadata(skill_link(&w, "prw-pr-fix")).is_err(),
        "prw-pr-fix is not linked for your own sessions"
    );
    let plugin = w.s.state().join("session-skills");
    assert_eq!(
        fs::read_link(plugin.join("skills/prw-pr-fix")).unwrap(),
        w.s.state().join("skills").join("prw-pr-fix")
    );
    assert_eq!(
        fs::read_link(plugin.join("skills/prw-chat-widgets")).unwrap(),
        w.s.state().join("skills").join("prw-chat-widgets")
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
        "Not signed in to github.com",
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
    assert!(
        checked.out.contains("fix: ticket-workflow install"),
        "{}",
        checked.out
    );
    assert_eq!(snapshot(&w.s), before);

    let ready = World::new(&signed_in());
    assert_eq!(ready.prw(&["install", "--repo", "acme/api"]).code, 0);
    let ok = ready.prw(&["install", "--check"]);
    assert_eq!(ok.code, 0, "{}", ok.out);
    assert!(ok.out.contains("Signed in to github.com"), "{}", ok.out);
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

    let before = snapshot(&w.s);
    let again = w.prw(&["install", "--session-list"]);
    assert!(
        again.out.contains("waiting-PRs hook: present"),
        "{}",
        again.out
    );
    assert_eq!(snapshot(&w.s), before);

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

    let all = w.prw(&["uninstall"]);
    assert_eq!(all.code, 0, "{}{}", all.out, all.err);
    assert!(!w.s.state().exists());
}

fn the_uninstall_press_keeps_your_settings() {
    let w = World::new(&signed_in());
    assert_eq!(
        w.prw(&["install", "--session-list", "--repo", "acme/api"])
            .code,
        0
    );
    let server = Server::start(&w.s, &[("PRW_RELEASE_DIR", &w.env[0].1)]);

    let done = server
        .uninstall(prw_answers::uninstall::UninstallAsk {
            keep: true,
            in_app: true,
        })
        .json();
    assert_eq!(done["left"], json!([]), "{done}");
    let lines = done["lines"].to_string();
    assert!(lines.contains("waiting-PRs hook: removed"), "{lines}");
    let expected_closing = if cfg!(target_os = "macos") {
        "The app moves itself to the Trash and quits."
    } else {
        "After quitting, delete the extracted app folder to remove the app itself."
    };
    assert!(lines.contains(expected_closing), "{lines}");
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

    let checked = w.prw(&["install", "--check"]);
    assert!(
        checked.out.contains("Claude Code") && checked.out.contains(wanted),
        "{}",
        checked.out
    );
}

#[test]
fn a_first_start_on_an_empty_state_folder_adds_no_skill_hook_or_rule_you_did_not_ask_for() {
    let w = World::new(&signed_in());
    let own = w.s.home().join(".pr-watch");
    let yours = json!({"permissions": {"allow": ["Bash(ls:*)"]}});
    let file = w.s.home().join(".claude").join("settings.json");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, yours.to_string()).unwrap();

    w.start_app(&own);

    assert!(own.join("pr-watch.db").is_file(), "the app started there");
    for folder in ["skills", "skills-base", "session-skills"] {
        assert!(!own.join(folder).exists(), "{folder}");
    }
    assert!(!w.s.home().join(".claude/skills").exists());
    assert_eq!(w.settings(), yours, "no hook and no rule of PR Watch");
}

#[test]
fn a_start_deletes_the_copies_of_claudes_settings_that_are_a_week_old() {
    let w = World::new(&signed_in());
    let backups = w.s.state().join("backups");
    fs::create_dir_all(&backups).unwrap();
    let copy = |days: i64| {
        let stamp = clock::file_stamp(clock::now() - days * clock::DAY);
        let path = backups.join(format!("claude-settings-{stamp}.json"));
        fs::write(&path, "{}\n").unwrap();
        path
    };
    let (kept, old) = (copy(6), copy(8));

    w.start_app(&w.s.state());

    assert!(kept.exists());
    assert!(!old.exists());
}

#[test]
fn the_flags_of_gone_parts_are_refused_as_unknown() {
    let w = World::new(&signed_in());
    for flag in [
        "--ticket-board",
        "--no-ticket-board",
        "--switch",
        "--old-files",
    ] {
        let run = w.prw(&["install", flag, "--repo", "acme/api"]);
        assert_eq!(run.code, 2, "{flag}: {}{}", run.out, run.err);
        assert!(
            run.err.contains("is not a flag of any word"),
            "{flag}: {}",
            run.err
        );
    }
}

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

mod the_waiting_prs_hook_of_the_real_home {
    use super::*;

    const STALE: &str = r#"{"hooks": {"SessionStart": [{"hooks": [{"type": "command", "command": "\"/x/prw\" session-start --watched-only --state-dir \"/private/tmp/gone/mine\""}]}]}}"#;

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
        let mut env = w.env();
        env.push(("HOME", &home_text));
        env.push(("USERPROFILE", &home_text));
        env.push(("CLAUDE_CONFIG_DIR", ""));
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
        Server::start(&w.s, &[("PRW_STATE_DIR", own.to_str().unwrap())]).stop();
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

    #[test]
    fn a_hook_put_in_by_session_start_install_stays_after_the_app_starts() {
        let w = World::new(&signed_in());
        let own = own_folder(&w, false);
        let file = w.s.home().join(".claude").join("settings.json");
        fs::write(&file, "{}").unwrap();
        let put = w.s.prw_with(
            &[("PRW_STATE_DIR", own.to_str().unwrap())],
            "",
            &["session-start", "--install"],
        );
        assert_eq!(put.code, 0, "{}{}", put.out, put.err);
        assert!(
            fs::read_to_string(&file).unwrap().contains("session-start"),
            "put in"
        );

        start_serve(&w, &own);

        let text = fs::read_to_string(&file).unwrap();
        assert!(
            text.contains("session-start"),
            "the hook you put in stays: {text}"
        );
    }
}

#[test]
fn uninstall_deletes_nothing_when_the_app_lock_cannot_be_read() {
    let w = World::new(&signed_in());
    fs::write(w.s.state().join("config.json"), "{}").unwrap();
    fs::create_dir_all(w.s.state().join("app.lock")).unwrap();
    let before = snapshot(&w.s);

    let stopped = w.prw(&["uninstall"]);

    assert_ne!(stopped.code, 0, "{}", stopped.out);
    assert!(
        stopped.err.contains("app lock open failed: "),
        "{}",
        stopped.err
    );
    assert_eq!(snapshot(&w.s), before);
}

#[test]
fn an_uninstall_run_in_the_home_folder_with_a_dot_as_state_folder_removes_nothing() {
    let w = World::new(&signed_in());
    w.s.github_token("github.com", Some("tok-gh"));
    let home = w.s.home();
    fs::write(home.join("letter.txt"), "dear you").unwrap();
    let before = snapshot(&w.s);

    for args in [&["uninstall"][..], &["uninstall", "--dry-run"]] {
        let run = w.s.prw_in(&home, &[("PRW_STATE_DIR", ".")], args);

        assert_ne!(run.code, 0, "{}{}", run.out, run.err);
        assert!(run.err.contains("nothing was removed"), "{}", run.err);
        assert_eq!(snapshot(&w.s), before);
        assert_eq!(w.s.security_calls(), Vec::<Vec<String>>::new());
    }
}

#[test]
fn an_uninstall_that_is_refused_leaves_the_app_running() {
    let w = World::new(&signed_in());
    let server = Server::start(&w.s, &[("PRW_RELEASE_DIR", &w.env[0].1)]);
    fs::write(w.s.state().join("letter.txt"), "dear you").unwrap();

    let typed = w.prw(&["uninstall"]);
    let pressed = server.uninstall(prw_answers::uninstall::UninstallAsk {
        keep: false,
        in_app: true,
    });

    assert_ne!(typed.code, 0, "{}{}", typed.out, typed.err);
    assert!(typed.err.contains("letter.txt"), "{}", typed.err);
    assert!(pressed.body.contains("letter.txt"), "{}", pressed.body);
    std::thread::sleep(std::time::Duration::from_millis(1500));
    assert!(
        prw_store::applock::AppLock::is_running(&prw_types::statedir::StateDir::new(w.s.state()))
            .unwrap()
    );
    drop(server);
    assert!(w.s.state().join("letter.txt").is_file());
}

#[test]
fn uninstall_with_keep_off_removes_saved_github_and_jira_tokens() {
    let mut w = World::new(&signed_in());
    let state = w.s.home().join(".pr-watch");
    fs::create_dir_all(&state).unwrap();
    w.env
        .push(("PRW_STATE_DIR".into(), state.display().to_string()));
    fs::write(
        state.join("config.json"),
        json!({
            "repos": [
                {"repo": "acme/api", "host": "github.com"},
                {"repo": "corp/app", "host": "ghe.corp.example"}
            ]
        })
        .to_string(),
    )
    .unwrap();
    w.s.github_token("github.com", Some("tok-gh"));
    w.s.github_token("ghe.corp.example", Some("tok-ghe"));
    w.s.jira_login();
    w.s.security_item("pr-watch-slack", "slack", "xoxp-leftover-slack");
    let private_gh = state.join("tokens").join("ghe.corp.example");
    fs::create_dir_all(private_gh.parent().unwrap()).unwrap();
    fs::write(&private_gh, "tok-priv").unwrap();
    w.s.old_jira_file();
    let jira_file = w.s.home().join(".config").join("jira").join("credentials");

    let kept = w.prw(&["uninstall", "--keep"]);
    assert_eq!(kept.code, 0, "{}{}", kept.out, kept.err);
    assert!(
        w.s.security_calls().is_empty(),
        "{:?}",
        w.s.security_calls()
    );
    assert!(jira_file.exists());
    assert!(private_gh.exists());

    let gone = w.prw(&["uninstall"]);
    assert_eq!(gone.code, 0, "{}{}", gone.out, gone.err);
    let deletes: Vec<Vec<String>> =
        w.s.security_calls()
            .into_iter()
            .filter(|call| call.first().is_some_and(|w| w == "delete-generic-password"))
            .collect();
    assert_eq!(
        deletes,
        vec![
            vec![
                "delete-generic-password".to_string(),
                "-s".into(),
                "pr-watch-github".into(),
                "-a".into(),
                "ghe.corp.example".into(),
            ],
            vec![
                "delete-generic-password".to_string(),
                "-s".into(),
                "pr-watch-github".into(),
                "-a".into(),
                "github.com".into(),
            ],
            vec![
                "delete-generic-password".to_string(),
                "-s".into(),
                "pr-watch-jira".into(),
                "-a".into(),
                "jira".into(),
            ],
            vec![
                "delete-generic-password".to_string(),
                "-s".into(),
                "pr-watch-slack".into(),
                "-a".into(),
                "slack".into(),
            ],
        ]
    );
    assert!(
        !w.s.github_tokens().contains_key("pr-watch-slack/slack"),
        "leftover Slack secret should be removed"
    );
    assert!(
        !gone.out.contains("Slack token: removed"),
        "uninstall should not print Slack noise on success: {}",
        gone.out
    );
    assert!(!jira_file.exists(), "old Jira login file should be removed");
    assert!(
        !private_gh.exists(),
        "private token files should be removed"
    );
    assert!(
        gone.out
            .contains("Tokens stay valid until you revoke them at GitHub and Atlassian."),
        "{}",
        gone.out
    );
    assert!(!state.exists());
}

#[test]
fn uninstall_of_a_second_copy_never_asks_the_keychain_for_the_first_copys_sign_ins() {
    let w = World::new(&signed_in());
    w.s.github_token("github.com", Some("tok-gh"));
    w.s.jira_login();
    w.s.old_jira_file();
    let jira_file = w.s.home().join(".config").join("jira").join("credentials");
    let private_gh = w.s.state().join("tokens").join("github.com");
    fs::create_dir_all(private_gh.parent().unwrap()).unwrap();
    fs::write(&private_gh, "tok-priv").unwrap();
    fs::write(w.s.state().join("config.json"), "{}").unwrap();
    let first = w.s.home().join(".pr-watch");
    fs::create_dir_all(&first).unwrap();
    fs::write(first.join("config.json"), "{}").unwrap();

    let gone = w.prw(&["uninstall"]);

    assert_eq!(gone.code, 0, "{}{}", gone.out, gone.err);
    assert!(
        gone.out.contains(
            "GitHub token and Jira login: kept, the PR Watch in ~/.pr-watch uses them too"
        ),
        "{}",
        gone.out
    );
    assert_eq!(w.s.security_calls(), Vec::<Vec<String>>::new());
    assert!(jira_file.exists());
    assert!(!w.s.state().exists());
}

#[test]
fn uninstall_of_a_mistyped_folder_removes_nothing_and_asks_for_no_token() {
    let w = World::new(&signed_in());
    let disk = w.s.root().join("Disk");
    fs::create_dir_all(disk.join("backups")).unwrap();
    fs::write(disk.join("backups").join("photos.zip"), "mine").unwrap();
    let before = snapshot(&w.s);

    for args in [&["uninstall"][..], &["uninstall", "--dry-run"]] {
        let disk = disk.display().to_string();
        let run =
            w.s.prw_in(&w.s.home(), &[("PRW_STATE_DIR", disk.as_str())], args);

        assert_ne!(run.code, 0, "{}{}", run.out, run.err);
        assert!(
            run.err.contains("is not a state folder of PR Watch"),
            "{}",
            run.err
        );
        assert_eq!(snapshot(&w.s), before);
        assert_eq!(w.s.security_calls(), Vec::<Vec<String>>::new());
    }
}

#[test]
fn uninstall_with_an_empty_or_a_missing_state_folder_finds_nothing_there() {
    for made in [true, false] {
        let w = World::new(&signed_in());
        let folder = w.s.root().join("Empty");
        if made {
            fs::create_dir_all(&folder).unwrap();
        }
        let named = folder.display().to_string();

        let run = w.s.prw_in(
            &w.s.home(),
            &[("PRW_STATE_DIR", named.as_str())],
            &["uninstall"],
        );

        assert_eq!(run.code, 0, "{}{}", run.out, run.err);
        assert!(
            run.out.contains("nothing of PR Watch is in"),
            "made {made}: {}",
            run.out
        );
        assert_eq!(folder.exists(), made);
    }
}

#[test]
fn typed_uninstall_prints_login_item_line_with_and_without_running_app_and_dry_run_sends_nothing() {
    let w = World::new(&signed_in());
    fs::write(w.s.state().join("config.json"), "{}").unwrap();

    let dry = w.prw(&["uninstall", "--dry-run"]);
    assert_eq!(dry.code, 0, "{}{}", dry.out, dry.err);
    assert!(!dry.out.contains("login item:"), "{}", dry.out);

    let stopped = w.prw(&["uninstall", "--keep"]);
    assert_eq!(stopped.code, 0, "{}{}", stopped.out, stopped.err);
    if cfg!(target_os = "macos") {
        assert!(
            stopped.out.contains(
                "login item: PR Watch does not run, so it stays until the app is in the Trash; \
                 turn it off in System Settings, General, Login Items"
            ),
            "{}",
            stopped.out
        );
    } else {
        assert!(!stopped.out.contains("login item:"), "{}", stopped.out);
    }

    let state_dir = prw_types::statedir::StateDir::new(w.s.state());
    let lock = prw_store::applock::AppLock::acquire(&state_dir, false)
        .unwrap()
        .unwrap();
    let db = prw_store::store::Store::open_app(&state_dir).unwrap();
    let state_for_thread = state_dir.clone();
    let responder = std::thread::spawn(move || {
        let asks = prw_store::asks::Asks::on(&db);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let mut saw_uninstall = false;
        while std::time::Instant::now() < deadline {
            if let Ok(rows) = asks.list() {
                if let Some(row) = rows
                    .into_iter()
                    .find(|r| r.kind == prw_store::asks::Ask::Quit)
                {
                    saw_uninstall =
                        row.body.get("uninstall").and_then(Value::as_bool) == Some(true);
                    let at = clock::stamp(clock::now());
                    asks.finish_ask(
                        row.id,
                        true,
                        &json!({"ok": true, "login_item": {"removed": true}}),
                        &at,
                    )
                    .unwrap();
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        drop(db);
        drop(lock);
        let _ = state_for_thread;
        saw_uninstall
    });

    let running = w.prw(&["uninstall", "--keep"]);
    let saw_uninstall = responder.join().unwrap();
    assert!(saw_uninstall, "expected Ask::Quit with uninstall: true");
    assert_eq!(running.code, 0, "{}{}", running.out, running.err);
    assert!(
        running.out.contains("login item: removed"),
        "{}",
        running.out
    );
}
