// `prw-dev run setup <part>` (src/cmds/devsetup/): a temp clone and a temp HOME,
// never the real ~/.claude. They were runner/ts/tests/setup.test.mjs. The parts that act on this Mac (work, agent, githooks,
// rust, mirror, sonar, ci, check) are not run here.
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A temp clone (its .git is a folder) with a tools folder dev/; the clone's top folder is returned too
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

/// `prw-dev run setup <part>` in that clone, with a HOME of its own and no GIT_* variable (a hook's would point git elsewhere)
fn setup(top: &Path, repo: &Path, part: &str, env: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_prw-dev"));
    cmd.args(["run", "setup", part])
        .env("PR_WATCH_TOOLS", repo.join("dev"))
        .env("HOME", top.join("home"));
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
    ); // the forwarder's old line, replaced in its place
    assert_eq!(
        hook("PreToolUse", 1),
        json!({"matcher": "Bash|Glob|Edit|Write|Agent|AskUserQuestion|SendMessage", "hooks": [{"type": "command", "command": format!("{t}/board-window/target/release/dev-guard"), "timeout": 10}]})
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
    ); // yours kept, ours in the old one's place
    assert_eq!(
        prompt[2],
        format!("{t}/board-window/target/release/prw-dev run chat-room")
    ); // the room, after the reminder
    let room_wait = settings["hooks"]["UserPromptSubmit"][2]["hooks"][0]["timeout"]
        .as_u64()
        .unwrap();
    assert!(
        room_wait > 15,
        "the room's wait {room_wait} s must pass the 15 s live fetch"
    ); // else a slow fetch is killed and never refreshes the reading
    assert_eq!(prompt.len(), 3, "{prompt:?}"); // no topics prompt hook (a prompt never renames the chat) and no topic check (hooks only stop damage)
    assert_eq!(
        hook("SessionStart", 0),
        json!({"matcher": "startup|clear", "hooks": [{"type": "command", "command": format!("{t}/board-window/target/release/prw-dev topics start {t}"), "timeout": 10}]})
    );
    let stop = |name: &str| json!({"hooks": [{"type": "command", "command": format!("{t}/board-window/target/release/{name}"), "timeout": 10}]});
    assert_eq!(
        settings["hooks"]["Stop"],
        json!([stop("dev-live-state"), stop("prw-dev run reply-check")])
    ); // the reply check, beside the live-state hook; the old settle, open-question and settle-due Stop hooks are gone
    assert_eq!(
        settings["hooks"]["SubagentStop"],
        json!([{"hooks": [{"type": "command", "command": format!("{t}/board-window/target/release/prw-dev run target-sweep drop --hook"), "timeout": 60}]}])
    ); // an agent worktree's target/ goes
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
    ); // yours kept, then the two rules: the tools' files and the program
    let bytes = read(&file);
    let again = setup(&top, &repo, "hooks", &[]);
    assert_eq!(again.status.code(), Some(0), "{}", said(&again));
    assert!(said(&again).contains("\n  there\n"), "{}", said(&again));
    assert_eq!(read(&file), bytes);
    let _ = fs::remove_dir_all(&top);
}

#[test]
fn board_links_each_skill_and_merges_a_stale_copy() {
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
        .unwrap(); // older than dev/skills' file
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
    ); // the copy is now a link
    assert_eq!(read(&t.join("skills/progress/SKILL.md")), "progress"); // dev/skills' newer text stays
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
    ); // already right: said so
    assert!(
        second.contains(&format!(
            "skill: {} -> {}\n",
            skills.join("progress").display(),
            t.join("skills/progress").display()
        )),
        "{second}"
    );
    assert!(!second.contains("merged"), "{second}"); // a second run changes nothing
    let _ = fs::remove_dir_all(&top);
}

#[test]
fn a_build_with_no_cargo_names_its_own_part_as_the_next_step() {
    let (top, repo) = clone("nocargo");
    fs::create_dir_all(repo.join("dev/devboard")).unwrap();
    for part in ["board", "ticketboard"] {
        let out = said(&setup(&top, &repo, part, &[])); // HOME has no ~/.cargo/bin/cargo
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
    let run = |ms: &str, tmux: &str| {
        setup(
            &top,
            &repo,
            "macos",
            &[
                ("PRW_FIRST_START_MS", ms),
                ("PRW_FIRST_START_TMUX_MS", tmux),
            ],
        )
    };
    let slow = run("4200", "50");
    assert_eq!(slow.status.code(), Some(0), "{}", said(&slow));
    assert!(said(&slow).contains("before it starts (4 s): add your terminal under System Settings › Privacy & Security › Developer Tools"), "{}", said(&slow));
    let fast = run("130", "50");
    assert_eq!(fast.status.code(), Some(0));
    assert!(!said(&fast).contains("Developer Tools"), "{}", said(&fast));
    let slow_tmux = said(&run("100", "3000"));
    assert!(slow_tmux.contains("runners' tmux waits 3 s for a new program: list /bin/bash and the tmux program under System Settings › Privacy & Security › Developer Tools"), "{slow_tmux}");
    assert!(said(&run("100", "90")).contains("start at once in the runners' tmux"));
    let _ = fs::remove_dir_all(&top);
}

#[test]
fn state_removes_an_inbox_with_no_file() {
    let (top, repo) = clone("inbox");
    let inbox = repo.join("dev/inbox");
    fs::create_dir_all(inbox.join("bugs/done")).unwrap();
    let out = setup(&top, &repo, "state", &[]);
    assert!(
        said(&out).contains("inbox: removed (nothing reads it)"),
        "{}",
        said(&out)
    );
    assert!(!inbox.exists(), "an inbox of empty folders is gone");
    write(&inbox.join("a.item"), "**A.**\n");
    let out = setup(&top, &repo, "state", &[]);
    assert!(
        said(&out).contains("inbox: holds files, left as it is"),
        "{}",
        said(&out)
    );
    assert!(inbox.join("a.item").exists(), "an inbox with a file stays");
    let _ = fs::remove_dir_all(&top);
}

#[test]
fn a_wrong_part_prints_the_parts_and_exits_2() {
    let (top, repo) = clone("wrong");
    let out = setup(&top, &repo, "nonsense", &[]);
    assert_eq!(out.status.code(), Some(2), "{}", said(&out));
    let text = said(&out);
    for part in [
        "work", "state", "agent", "board", "hooks", "memory", "githooks", "rust", "mirror",
        "sonar", "ci", "macos", "check",
    ] {
        assert!(
            text.contains(&format!("\n{part} ")) || text.starts_with(&format!("{part} ")),
            "{part} missing in: {text}"
        );
    }
    let _ = fs::remove_dir_all(&top);
}

#[test]
fn the_check_part_says_the_strings_words_file_must_be_copied_by_hand_when_it_is_missing() {
    let (top, repo) = clone("strings-words");
    let words = top.join("home/.pr-watch-dev/strings.txt");
    let env = [("PATH", "/usr/bin:/bin")]; // no gh and no claude to ask: the part says they are not installed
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

#[test]
fn state_excludes_the_unmoved_folders_until_they_move() {
    let (top, repo) = clone("waiting");
    write(&repo.join("dev/board-window/Cargo.toml"), "");
    write(&repo.join("dev/state/queue.log"), "x");
    write(&repo.join("dev/sessions/a"), "1");
    let home = top.join("home/.pr-watch-dev");
    let env = [("PR_WATCH_DEV_HOME", home.to_str().unwrap())];
    let lines = [
        "/dev/queue/",
        "/dev/sessions/",
        "/dev/topics/",
        "/dev/shots/",
        "/dev/usage/*.json",
        "/dev/pictures/neutral-words.local.txt",
    ];
    let exclude = repo.join(".git/info/exclude");
    let count = |text: &str, line: &str| text.lines().filter(|l| *l == line).count();
    setup(&top, &repo, "state", &env);
    let text = read(&exclude);
    assert!(lines.iter().all(|l| count(&text, l) == 1), "{text}");
    setup(&top, &repo, "state", &env);
    assert_eq!(read(&exclude), text, "a second run adds none");
    let mut mine = read(&exclude);
    mine.push_str("/mine/\n");
    fs::write(&exclude, mine).unwrap();
    fs::remove_dir_all(repo.join("dev/state")).unwrap();
    fs::remove_dir_all(repo.join("dev/sessions")).unwrap();
    setup(&top, &repo, "state", &env);
    let text = read(&exclude);
    assert!(
        lines.iter().all(|l| count(&text, l) == 0) && count(&text, "/mine/") == 1,
        "{text}"
    );
}
