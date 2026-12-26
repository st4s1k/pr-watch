use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn clone(name: &str) -> (PathBuf, PathBuf) {
    let top = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("devsetup-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&top);
    fs::create_dir_all(&top).unwrap();
    let top = fs::canonicalize(top).unwrap();
    let repo = top.join("src/pr-watch");
    fs::create_dir_all(repo.join(".git")).unwrap();
    fs::create_dir_all(repo.join("dev")).unwrap();
    (top, repo)
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

fn setup(top: &Path, repo: &Path, part: &str, env: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_prw-dev"));
    cmd.args(["run", "setup", part])
        .env("PR_WATCH_TOOLS", repo.join("dev"))
        .env("HOME", top.join("home"))
        .env_remove("PR_WATCH_DEV_HOME");
    for (key, _) in std::env::vars() {
        if key.starts_with("GIT_") {
            cmd.env_remove(key);
        }
    }
    cmd.envs(env.iter().copied()).output().unwrap()
}

fn said(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[test]
fn hooks_replace_ours_in_place_keep_yours_and_change_nothing_again() {
    let (top, repo) = clone("hooks");
    let t = repo.join("dev");
    let t = t.to_str().unwrap();
    let file = repo.join(".claude/settings.local.json");
    let old = "/somewhere/old/pr-watch/dev";
    let before = json!({
        "hooks": {
            "PreToolUse": [{"matcher": "Workflow", "hooks": [{"type": "command", "command": format!("{old}/run-queue.sh usage --gate"), "timeout": 120}]}],
            "UserPromptSubmit": [
                {"hooks": [{"type": "command", "command": "echo mine"}]},
                {"hooks": [{"type": "command", "command": format!("/usr/bin/python3 {old}/hooks/session-size-reminder.py"), "timeout": 10}]},
                {"hooks": [{"type": "command", "command": format!("{old}/board-window/target/release/prw-dev topics prompt {old}"), "timeout": 5}]},
                {"hooks": [{"type": "command", "command": format!("{old}/board-window/target/release/prw-dev topics check {old}"), "timeout": 5}]},
            ],
            "Stop": [
                {"hooks": [{"type": "command", "command": format!("SETTLE_SENT=/x {old}/board-window/target/release/prw-dev settle stop {old}"), "timeout": 10}]},
                {"hooks": [{"type": "command", "command": format!("{old}/board-window/target/release/dev-open-question"), "timeout": 10}]},
                {"hooks": [{"type": "command", "command": format!("{old}/board-window/target/release/dev-settle-due"), "timeout": 10}]},
            ],
            "PreCompact": [{"matcher": "manual", "hooks": [{"type": "command", "command": "echo mine"}]}],
            "SessionStart": [{"matcher": "clear", "hooks": [{"type": "command", "command": format!("{old}/run-queue.sh resume-after-clear"), "timeout": 10}]}],
        },
        "permissions": {"allow": ["Bash(git status:*)"]},
    });
    write(&file, &serde_json::to_string_pretty(&before).unwrap());
    let ran = setup(&top, &repo, "hooks", &[]);
    assert_eq!(ran.status.code(), Some(0), "{}", said(&ran));
    let settings: Value = serde_json::from_str(&read(&file)).unwrap();
    let hook = |event: &str, i: usize| settings["hooks"][event][i].clone();
    assert_eq!(
        hook("PreToolUse", 0),
        json!({"matcher": "Workflow", "hooks": [{"type": "command", "command": format!("{t}/board-window/target/release/prw-dev run usage --gate"), "timeout": 120}]})
    );
    assert_eq!(
        hook("PreToolUse", 1),
        json!({"matcher": "Bash|Glob|Edit|Write|Agent|SendMessage", "hooks": [{"type": "command", "command": format!("{t}/board-window/target/release/dev-guard"), "timeout": 10}]})
    );
    let prompt: Vec<String> = settings["hooks"]["UserPromptSubmit"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["hooks"][0]["command"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        prompt[..2],
        [
            "echo mine".to_string(),
            format!("{t}/board-window/target/release/prw-dev run session-size-reminder")
        ]
    );
    assert_eq!(
        prompt[2],
        format!("{t}/board-window/target/release/prw-dev run chat-room")
    );
    let room_wait = settings["hooks"]["UserPromptSubmit"][2]["hooks"][0]["timeout"]
        .as_u64()
        .unwrap();
    assert!(
        room_wait > 15,
        "the room's wait {room_wait} s must pass the 15 s live fetch"
    );
    assert_eq!(prompt.len(), 3, "{prompt:?}");
    assert_eq!(
        hook("SessionStart", 0),
        json!({"matcher": "startup|clear", "hooks": [{"type": "command", "command": format!("{t}/board-window/target/release/prw-dev topics start {t}"), "timeout": 10}]})
    );
    let stop = |name: &str| json!({"hooks": [{"type": "command", "command": format!("{t}/board-window/target/release/{name}"), "timeout": 10}]});
    assert_eq!(
        settings["hooks"]["Stop"],
        json!([stop("dev-live-state"), stop("prw-dev run reply-check")])
    );
    assert_eq!(
        settings["hooks"]["SubagentStop"],
        json!([
            {"hooks": [{"type": "command", "command": format!("{t}/board-window/target/release/prw-dev run target-sweep drop --hook"), "timeout": 60}]},
            stop("prw-dev run agent-span")
        ])
    );
    assert_eq!(
        settings["hooks"]["PreCompact"],
        json!([
            {"matcher": "manual", "hooks": [{"type": "command", "command": "echo mine"}]},
            {"matcher": "auto", "hooks": [{"type": "command", "command": format!("{t}/board-window/target/release/prw-dev run compact-hold"), "timeout": 10}]}
        ])
    );
    assert_eq!(
        settings["enabledPlugins"],
        json!({"settle-mod@pr-watch-tools": true})
    );
    assert_eq!(
        settings["extraKnownMarketplaces"]["pr-watch-tools"],
        json!({"source": {"source": "directory", "path": t}})
    );
    assert_eq!(
        settings["permissions"]["allow"],
        json!([
            "Bash(git status:*)".to_string(),
            format!("Edit({t}/**)"),
            format!("Bash({t}/board-window/target/release/prw-dev:*)")
        ])
    );
    let bytes = read(&file);
    let again = setup(&top, &repo, "hooks", &[]);
    assert_eq!(again.status.code(), Some(0), "{}", said(&again));
    assert!(said(&again).contains("\n  there\n"), "{}", said(&again));
    assert_eq!(read(&file), bytes);
    let _ = fs::remove_dir_all(&top);
}

fn refused(out: &Output, file: &Path) -> bool {
    let line = format!("not written to {}: it does not parse (", file.display());
    said(out).lines().any(|l| l.contains(&line))
}

#[test]
fn hooks_leave_a_settings_file_cut_short_as_it_is_and_go_on() {
    let (top, repo) = clone("cut-short");
    let file = repo.join(".claude/settings.local.json");
    let cut = r#"{ "permissions": {"allow": ["Bash(x:*)"]},"#;
    write(&file, cut);
    let ran = setup(&top, &repo, "hooks", &[]);
    assert_eq!(read(&file), cut);
    assert!(refused(&ran, &file), "{}", said(&ran));
    assert!(!said(&ran).contains("\n  written"), "{}", said(&ran));
    let agy: Value = serde_json::from_str(&read(&repo.join(".agents/hooks.json"))).unwrap();
    assert!(agy["hooks"]["PreToolUse"].is_array(), "{agy}");
    let _ = fs::remove_dir_all(&top);
}

#[test]
fn hooks_list_a_settings_file_they_leave_alone_under_still_needed() {
    let (top, repo) = clone("still-needed");
    let file = repo.join(".claude/settings.local.json");
    write(&file, "{,");
    let ran = setup(&top, &repo, "hooks", &[]);
    assert_eq!(read(&file), "{,");
    let text = said(&ran);
    let (_, needed) = text
        .split_once("Still needed on this Mac")
        .unwrap_or_else(|| panic!("no Still needed:\n{text}"));
    let line = format!("  not written to {}: it does not parse (", file.display());
    assert!(needed.lines().any(|l| l.starts_with(&line)), "{text}");
    let _ = fs::remove_dir_all(&top);
}

#[test]
fn hooks_list_a_settings_file_they_could_not_write_under_still_needed() {
    use std::os::unix::fs::PermissionsExt;
    let (top, repo) = clone("not-written");
    let file = repo.join(".claude/settings.local.json");
    let folder = file.parent().unwrap();
    fs::create_dir_all(folder).unwrap();
    fs::set_permissions(folder, fs::Permissions::from_mode(0o555)).unwrap();
    if fs::write(folder.join("probe"), b"").is_ok() {
        eprintln!("partly run: this user is not refused");
        fs::set_permissions(folder, fs::Permissions::from_mode(0o755)).unwrap();
        let _ = fs::remove_dir_all(&top);
        return;
    }
    let ran = setup(&top, &repo, "hooks", &[]);
    fs::set_permissions(folder, fs::Permissions::from_mode(0o755)).unwrap();
    let text = said(&ran);
    assert_eq!(ran.status.code(), Some(1), "{text}");
    assert!(!text.contains("Ready:"), "{text}");
    let (_, needed) = text
        .split_once("Still needed on this Mac")
        .unwrap_or_else(|| panic!("no Still needed:\n{text}"));
    let line = format!("  not written to {}: ", file.display());
    assert!(needed.lines().any(|l| l.starts_with(&line)), "{text}");
    let _ = fs::remove_dir_all(&top);
}

#[test]
fn hooks_leave_an_agy_file_cut_short_as_it_is_and_still_write_the_settings() {
    let (top, repo) = clone("agy-cut-short");
    let agy = repo.join(".agents/hooks.json");
    write(&agy, "[1, 2");
    let ran = setup(&top, &repo, "hooks", &[]);
    assert_eq!(read(&agy), "[1, 2");
    assert!(refused(&ran, &agy), "{}", said(&ran));
    let settings: Value =
        serde_json::from_str(&read(&repo.join(".claude/settings.local.json"))).unwrap();
    assert!(settings["hooks"]["PreToolUse"].is_array(), "{settings}");
    let _ = fs::remove_dir_all(&top);
}

#[test]
fn hooks_leave_a_settings_file_that_is_no_object_as_it_is() {
    let (top, repo) = clone("no-object");
    let file = repo.join(".claude/settings.local.json");
    write(&file, "[]");
    let ran = setup(&top, &repo, "hooks", &[]);
    assert_eq!(read(&file), "[]");
    assert!(refused(&ran, &file), "{}", said(&ran));
    let _ = fs::remove_dir_all(&top);
}

#[test]
fn hooks_write_an_empty_settings_file_as_a_missing_one() {
    let (top, repo) = clone("empty");
    let file = repo.join(".claude/settings.local.json");
    write(&file, "");
    let ran = setup(&top, &repo, "hooks", &[]);
    assert!(!refused(&ran, &file), "{}", said(&ran));
    assert!(
        said(&ran).contains("\n  written: the usage gate"),
        "{}",
        said(&ran)
    );
    let from_empty = read(&file);
    fs::remove_file(&file).unwrap();
    let again = setup(&top, &repo, "hooks", &[]);
    assert!(
        said(&again).contains("\n  written: the usage gate"),
        "{}",
        said(&again)
    );
    assert_eq!(read(&file), from_empty);
    let _ = fs::remove_dir_all(&top);
}

#[test]
fn hooks_write_the_settings_past_a_stale_folder_at_the_old_temp_name() {
    let (top, repo) = clone("stale-temp");
    let file = repo.join(".claude/settings.local.json");
    fs::create_dir_all(repo.join(".claude/settings.local.json.tmp")).unwrap();
    let ran = setup(&top, &repo, "hooks", &[]);
    assert!(
        !said(&ran).contains(&format!("not written to {}", file.display())),
        "{}",
        said(&ran)
    );
    let settings: Value = serde_json::from_str(&read(&file)).unwrap();
    assert!(settings["hooks"]["PreToolUse"].is_array(), "{settings}");
    let _ = fs::remove_dir_all(&top);
}

#[test]
fn board_links_each_skill_and_merges_a_stale_copy() {
    if Command::new("rsync").arg("--version").output().is_err() {
        eprintln!("not run: no rsync on PATH, and setup merges a stale skill copy with rsync (apt-get install rsync)");
        return;
    }
    let (top, repo) = clone("skills");
    let t = repo.join("dev");
    fs::create_dir_all(t.join("devboard")).unwrap();
    for name in ["ux-check", "progress"] {
        write(&t.join("skills").join(name).join("SKILL.md"), name);
    }
    let skills = repo.join(".claude/skills");
    write(
        &skills.join("mine/SKILL.md"),
        "a folder of its own, not in dev/skills",
    );
    write(&skills.join("progress/SKILL.md"), "a stale copy");
    let stale = fs::File::options()
        .write(true)
        .open(skills.join("progress/SKILL.md"))
        .unwrap();
    stale
        .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000))
        .unwrap();
    write(&skills.join("progress/extra.md"), "only in the copy: kept");
    let ran = setup(&top, &repo, "board", &[]);
    assert_eq!(
        fs::read_link(skills.join("ux-check")).unwrap(),
        t.join("skills/ux-check"),
        "{}",
        said(&ran)
    );
    assert_eq!(
        fs::read_link(skills.join("progress")).unwrap(),
        t.join("skills/progress"),
        "{}",
        said(&ran)
    );
    assert_eq!(read(&t.join("skills/progress/SKILL.md")), "progress");
    assert_eq!(
        read(&t.join("skills/progress/extra.md")),
        "only in the copy: kept"
    );
    assert_eq!(
        read(&skills.join("mine/SKILL.md")),
        "a folder of its own, not in dev/skills"
    );
    let second = said(&setup(&top, &repo, "board", &[]));
    assert_eq!(
        fs::read_link(skills.join("progress")).unwrap(),
        t.join("skills/progress"),
        "{second}"
    );
    assert!(
        second.contains(&format!("skill: {} -> ", skills.join("ux-check").display())),
        "{second}"
    );
    assert!(
        second.contains(&format!(
            "skill: {} -> {}\n",
            skills.join("progress").display(),
            t.join("skills/progress").display()
        )),
        "{second}"
    );
    assert!(!second.contains("merged"), "{second}");
    let _ = fs::remove_dir_all(&top);
}

#[test]
fn a_build_with_no_cargo_names_its_own_part_as_the_next_step() {
    let (top, repo) = clone("nocargo");
    fs::create_dir_all(repo.join("dev/devboard")).unwrap();
    for part in ["board", "ticketboard"] {
        let out = said(&setup(&top, &repo, part, &[]));
        assert!(
            out.contains(&format!(
                "  prw-dev run setup rust, then prw-dev run setup {part}\n"
            )),
            "{out}"
        );
    }
    let _ = fs::remove_dir_all(&top);
}

#[test]
fn board_moves_a_real_skill_folder_into_dev_skills() {
    let (top, repo) = clone("move");
    let t = repo.join("dev");
    fs::create_dir_all(t.join("devboard")).unwrap();
    fs::create_dir_all(t.join("skills")).unwrap();
    write(&repo.join(".claude/skills/ux-check/SKILL.md"), "mine");
    setup(&top, &repo, "board", &[]);
    assert_eq!(read(&t.join("skills/ux-check/SKILL.md")), "mine");
    assert_eq!(
        fs::read_link(repo.join(".claude/skills/ux-check")).unwrap(),
        t.join("skills/ux-check")
    );
    let _ = fs::remove_dir_all(&top);
}

#[test]
fn macos_names_developer_tools_only_when_a_first_start_is_slow() {
    let (top, repo) = clone("macos");
    let run = |ms: &str| setup(&top, &repo, "macos", &[("PRW_FIRST_START_MS", ms)]);
    let slow = run("4200");
    assert_eq!(slow.status.code(), Some(0), "{}", said(&slow));
    assert!(said(&slow).contains("before it starts (4 s): add your terminal under System Settings › Privacy & Security › Developer Tools"), "{}", said(&slow));
    let fast = run("130");
    assert_eq!(fast.status.code(), Some(0));
    assert!(!said(&fast).contains("Developer Tools"), "{}", said(&fast));
    let _ = fs::remove_dir_all(&top);
}

#[test]
fn a_wrong_part_prints_the_parts_and_exits_2() {
    let (top, repo) = clone("wrong");
    let out = setup(&top, &repo, "nonsense", &[]);
    assert_eq!(out.status.code(), Some(2), "{}", said(&out));
    let text = said(&out);
    for part in [
        "work",
        "state",
        "agent",
        "board",
        "hooks",
        "memory",
        "user-rules",
        "githooks",
        "rust",
        "sonar",
        "macos",
        "check",
    ] {
        assert!(
            text.contains(&format!("\n{part} ")) || text.starts_with(&format!("{part} ")),
            "{part} missing in: {text}"
        );
    }
    assert!(
        !text.contains("\nci ") && !text.starts_with("ci "),
        "ci still listed in: {text}"
    );
    let _ = fs::remove_dir_all(&top);
}

#[test]
fn the_check_part_says_the_strings_words_file_must_be_copied_by_hand_when_it_is_missing() {
    let (top, repo) = clone("strings-words");
    let words = top.join("home/.pr-watch-dev/strings.txt");
    let env = [("PATH", "/usr/bin:/bin")];
    let out = said(&setup(&top, &repo, "check", &env));
    assert!(
        out.contains(&format!("strings words: {} is missing", words.display())),
        "{out}"
    );
    assert!(
        out.contains(&format!(
            "copy {} from another Mac by hand",
            words.display()
        )),
        "{out}"
    );
    write(&words, "zorblax\n");
    let out = said(&setup(&top, &repo, "check", &env));
    assert!(
        out.contains(&format!("strings words: {}\n", words.display()))
            && !out.contains("from another Mac"),
        "{out}"
    );
    let _ = fs::remove_dir_all(&top);
}

fn mock_github_user(top: &Path, count: usize) -> (String, PathBuf, std::thread::JoinHandle<()>) {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::os::unix::fs::PermissionsExt;

    let security = top.join("bin/security");
    write(&security, "#!/bin/sh\necho 'tok-dev'\n");
    fs::set_permissions(&security, fs::Permissions::from_mode(0o755)).unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        for _ in 0..count {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 2048];
            let _ = stream.read(&mut buf);
            let body = r#"{"login":"dev"}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(resp.as_bytes());
        }
    });
    (format!("http://{addr}"), security, handle)
}

#[test]
fn check_part_passes_on_antigravity_only_mac() {
    use std::os::unix::fs::PermissionsExt;

    let (top, repo) = clone("agy-only");
    let words = top.join("home/.pr-watch-dev/strings.txt");
    write(&words, "zorblax\n");
    let bin = top.join("bin");
    let agy = bin.join("agy");
    write(&agy, "#!/bin/sh\necho 'gemini-2.5-pro'\n");
    fs::set_permissions(&agy, fs::Permissions::from_mode(0o755)).unwrap();
    let (api_url, security, server) = mock_github_user(&top, 1);
    for args in [
        &["init", "-q"][..],
        &["remote", "add", "origin", "https://github.com/o/r"][..],
    ] {
        let mut cmd = Command::new("git");
        cmd.arg("-C").arg(&repo).args(args);
        for (key, _) in std::env::vars() {
            if key.starts_with("GIT_") {
                cmd.env_remove(key);
            }
        }
        assert!(cmd.status().unwrap().success(), "{args:?}");
    }
    let path = format!("{}:/usr/bin:/bin", bin.display());
    let sec = security.to_string_lossy().into_owned();
    let out = setup(
        &top,
        &repo,
        "check",
        &[
            ("PATH", &path),
            ("PRW_PLACES", ""),
            ("PRW_GITHUB_API", &api_url),
            ("PRW_SECURITY_COMMAND", &sec),
        ],
    );
    server.join().unwrap();
    let text = said(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(text.contains("GitHub: signed in to github.com"), "{text}");
    assert!(text.contains("Claude Code: not installed"), "{text}");
    assert!(text.contains("Antigravity: logged in"), "{text}");
    assert!(
        !text.contains("curl -fsSL https://claude.ai/install.sh"),
        "{text}"
    );
    let _ = fs::remove_dir_all(&top);
}

#[test]
fn check_part_passes_when_both_clis_installed_and_only_one_logged_in() {
    use std::os::unix::fs::PermissionsExt;

    let (top, repo) = clone("both-clis-one-login");
    let words = top.join("home/.pr-watch-dev/strings.txt");
    write(&words, "zorblax\n");
    let bin = top.join("bin");
    let agy = bin.join("agy");
    let claude = bin.join("claude");
    write(&agy, "#!/bin/sh\necho 'gemini-2.5-pro'\n");
    write(&claude, "#!/bin/sh\necho '{\"loggedIn\":false}'\n");
    for exe in [&agy, &claude] {
        fs::set_permissions(exe, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let (api_url, security, server) = mock_github_user(&top, 3);
    for args in [
        &["init", "-q"][..],
        &["remote", "add", "origin", "https://github.com/o/r"][..],
    ] {
        let mut cmd = Command::new("git");
        cmd.arg("-C").arg(&repo).args(args);
        for (key, _) in std::env::vars() {
            if key.starts_with("GIT_") {
                cmd.env_remove(key);
            }
        }
        assert!(cmd.status().unwrap().success(), "{args:?}");
    }
    let path = format!("{}:/usr/bin:/bin", bin.display());
    let sec = security.to_string_lossy().into_owned();
    let out = setup(
        &top,
        &repo,
        "check",
        &[
            ("PATH", &path),
            ("PRW_PLACES", ""),
            ("PRW_GITHUB_API", &api_url),
            ("PRW_SECURITY_COMMAND", &sec),
        ],
    );
    let text = said(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(
        text.contains("Claude Code: claude is not logged in"),
        "{text}"
    );
    assert!(text.contains("Antigravity: logged in"), "{text}");
    assert!(
        !text.contains("Run claude auth login in a terminal."),
        "{text}"
    );
    assert!(!text.contains("Still needed on this Mac"), "{text}");

    write(
        &agy,
        "#!/bin/sh\necho 'Error: Please sign in to view available models.' >&2\nexit 1\n",
    );
    fs::set_permissions(&agy, fs::Permissions::from_mode(0o755)).unwrap();
    let out = setup(
        &top,
        &repo,
        "check",
        &[
            ("PATH", &path),
            ("PRW_PLACES", ""),
            ("PRW_GITHUB_API", &api_url),
            ("PRW_SECURITY_COMMAND", &sec),
        ],
    );
    let text = said(&out);
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(
        text.contains("Run claude auth login in a terminal."),
        "{text}"
    );
    assert!(
        text.contains("Run agy acp --login in a terminal."),
        "{text}"
    );

    write(&agy, "#!/bin/sh\nexit 0\n");
    write(&claude, "#!/bin/sh\necho '{\"loggedIn\":true}'\n");
    let out = setup(
        &top,
        &repo,
        "check",
        &[
            ("PATH", &path),
            ("PRW_PLACES", ""),
            ("PRW_GITHUB_API", &api_url),
            ("PRW_SECURITY_COMMAND", &sec),
        ],
    );
    let text = said(&out);
    assert!(text.contains("Antigravity: no answer"), "{text}");
    assert!(!text.contains("Run agy acp --login"), "{text}");
    server.join().unwrap();
    let _ = fs::remove_dir_all(&top);
}

#[test]
fn hooks_drop_the_watch_check_and_keep_the_rest() {
    let (top, repo) = clone("watch");
    let file = repo.join(".claude/settings.local.json");
    let mode = repo.join(".claude/skills/mode");
    let before = json!({"hooks": {"SessionStart": [
        {"hooks": [{"type": "command", "command": format!("{}/watch-check.sh", mode.display()), "timeout": 5}]},
        {"hooks": [{"type": "command", "command": "/x/prw-dev topics start /x", "timeout": 10}]},
    ]}});
    write(&file, &serde_json::to_string_pretty(&before).unwrap());
    let ran = setup(&top, &repo, "hooks", &[]);
    assert_eq!(ran.status.code(), Some(0), "{}", said(&ran));
    let text = read(&file);
    assert!(!text.contains("watch-check"), "{text}");
    assert!(text.contains("topics start"), "{text}");
    let _ = fs::remove_dir_all(&top);
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn walk_text_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if path.is_dir() {
            if matches!(
                name.as_ref(),
                "target" | "node_modules" | ".git" | "shots" | "mockups"
            ) {
                continue;
            }
            walk_text_files(&path, out);
        } else if path.is_file() {
            out.push(path);
        }
    }
}

#[test]
fn ci_is_no_longer_a_setup_part() {
    let (top, repo) = clone("no-ci");
    let out = setup(&top, &repo, "ci", &[]);
    assert_eq!(out.status.code(), Some(2), "{}", said(&out));
    let text = said(&out);
    assert!(
        !text.contains("\nci ") && !text.starts_with("ci "),
        "ci still listed in: {text}"
    );
    let _ = fs::remove_dir_all(&top);
}

#[test]
fn no_source_names_self_hosted_ci_runners() {
    let root = repo_root();
    let needles = [
        concat!("actions/runners/", "registration-token"),
        concat!("actions-runner", "-prw"),
        concat!("prw-linux", "-runner"),
    ];
    let mut files = Vec::new();
    for sub in ["dev", "bin", ".github", "docs"] {
        walk_text_files(&root.join(sub), &mut files);
    }
    let mut hits = Vec::new();
    for file in files {
        let Ok(text) = fs::read_to_string(&file) else {
            continue;
        };
        for needle in needles {
            if text.contains(needle) {
                hits.push(format!("{}: {needle}", file.display()));
            }
        }
    }
    assert!(
        hits.is_empty(),
        "self-hosted runner references remain:\n{}",
        hits.join("\n")
    );
}

#[test]
fn dev_tools_doc_names_no_ci_runner_setup() {
    let text = read(&repo_root().join("docs/development/dev-tools.md"));
    let setup_ci = concat!("setup ", "ci");
    let win_pass = concat!("--windows", "logonpassword");
    assert!(
        !text.contains(setup_ci),
        "dev-tools.md still mentions {setup_ci}"
    );
    assert!(
        !text.contains(win_pass),
        "dev-tools.md still mentions {win_pass}"
    );
}

#[test]
fn workflows_never_use_self_hosted_runners() {
    let dir = repo_root().join(".github/workflows");
    let mut hits = Vec::new();
    for entry in fs::read_dir(&dir).unwrap().flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("yml") {
            continue;
        }
        let text = read(&path);
        for (i, line) in text.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.starts_with("runs-on:") && trimmed.contains("self-hosted") {
                hits.push(format!("{}:{}: {trimmed}", path.display(), i + 1));
            }
        }
    }
    assert!(
        hits.is_empty(),
        "workflow uses self-hosted runner:\n{}",
        hits.join("\n")
    );
}

#[test]
fn a_settingsfile_change_runs_hooks_and_ticketboard() {
    assert_eq!(
        prw_dev::cmds::devsetup::Setup::parts_for_files(&[
            "dev/board-window/src/cmds/devsetup/settingsfile.rs",
        ]),
        ["hooks", "ticketboard"]
    );
}

#[test]
fn every_auto_part_file_exists_in_the_repo() {
    let root = repo_root();
    let missing: Vec<&str> = prw_dev::cmds::devsetup::Setup::auto_part_files()
        .filter(|path| !root.join(path).is_file())
        .collect();
    assert!(
        missing.is_empty(),
        "AUTO_PARTS names missing files: {missing:?}"
    );
}

#[test]
fn rust_setup_handles_cargo_dir_with_spaces_and_metachars_without_shell_injection() {
    use std::os::unix::fs::PermissionsExt;

    let (top, repo) = clone("rust-cargo-safe");
    let marker = top.join("pwned");
    let cargo_dir = top.join(format!("dir with space; touch {}", marker.display()));
    let cargo = cargo_dir.join("cargo");
    write(&cargo, "#!/bin/sh\nexit 0\n");
    write(&cargo_dir.join("cargo-sweep"), "#!/bin/sh\necho 0.8.0\n");
    write(&cargo_dir.join("cargo-machete"), "#!/bin/sh\necho 0.10.1\n");
    write(&cargo_dir.join("rustup"), "#!/bin/sh\nexit 0\n");

    let tools_bin = top.join("tools-bin");
    let tar_args = top.join("tar.args");
    let tar_stdin = top.join("tar.stdin");
    write(
        &tools_bin.join("curl"),
        "#!/bin/sh\nprintf 'archive-bytes'\n",
    );
    write(
        &tools_bin.join("tar"),
        &format!(
            "#!/bin/sh\ncat > '{}'\nprintf '%s\\n' \"$@\" > '{}'\nexit 0\n",
            tar_stdin.display(),
            tar_args.display()
        ),
    );
    for exe in [
        &cargo,
        &cargo_dir.join("cargo-sweep"),
        &cargo_dir.join("cargo-machete"),
        &cargo_dir.join("rustup"),
        &tools_bin.join("curl"),
        &tools_bin.join("tar"),
    ] {
        fs::set_permissions(exe, fs::Permissions::from_mode(0o755)).unwrap();
    }

    let path = format!("{}:/usr/bin:/bin", tools_bin.display());
    let cargo_str = cargo.to_string_lossy().into_owned();
    let out = setup(
        &top,
        &repo,
        "rust",
        &[("CARGO", &cargo_str), ("PATH", &path)],
    );
    assert!(!marker.exists(), "CARGO path executed shell injection");
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    let recorded = read(&tar_args);
    let args: Vec<&str> = recorded.lines().collect();
    assert_eq!(args, ["zxf", "-", "-C", cargo_dir.to_str().unwrap()]);
    assert_eq!(read(&tar_stdin), "archive-bytes");
    let _ = fs::remove_dir_all(&top);
}
