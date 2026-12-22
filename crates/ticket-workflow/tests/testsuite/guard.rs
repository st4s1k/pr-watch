use std::fs;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

use prw_core::session::Kind;
use serde_json::{json, Value};
use testkit::{Run, Sandbox};

use crate::common::guardworld::{bash, hook, limits, prw_apart, refused, world, KINDS};
use crate::common::{session_id, PRW};

fn words(s: &Sandbox, kind: &str) -> Value {
    s.prw(&["guard", "words", kind, "--json"]).json()
}

#[test]
fn the_guard_keeps_a_session_inside_its_kind() {
    let (s, folder) = world();
    let fix = limits("fix", &folder, &[]);
    let review = limits("review", &folder, &[]);

    let push = bash(&s, &fix, &folder, "git push origin HEAD");
    assert!(refused(&push), "{}", push.err);
    assert!(
        push.err.contains("ticket-workflow fixes-staged"),
        "{}",
        push.err
    );
    assert_eq!(bash(&s, &fix, &folder, "git diff HEAD").code, 0);
    assert_eq!(bash(&s, &fix, &folder, "git add a.txt").code, 0);
    assert!(refused(&bash(&s, &review, &folder, "git add a.txt")));
    assert!(refused(&bash(&s, &fix, &folder, "git commit -m x")));
    assert!(refused(&bash(&s, &fix, &folder, "git -C /etc status")));
    assert!(refused(&bash(
        &s,
        &fix,
        &folder,
        "git diff --output=/etc/x"
    )));

    assert_eq!(
        bash(&s, &fix, &folder, "ticket-workflow fixes-staged").code,
        0
    );
    assert!(refused(&bash(
        &s,
        &review,
        &folder,
        "pr-watch fixes-staged"
    )));
    assert!(refused(&bash(
        &s,
        &review,
        &folder,
        "ticket-workflow fixes-staged"
    )));
    assert!(refused(&bash(
        &s,
        &fix,
        &folder,
        "pr-watch review status orders 12"
    )));
    assert!(refused(&bash(&s, &fix, &folder, "ticket-workflow serve")));
    assert!(refused(&bash(
        &s,
        &fix,
        &folder,
        "ticket-workflow fixes-staged --state-dir /x"
    )));
    assert_eq!(
        bash(&s, &review, &folder, "pr-watch read pr orders 12").code,
        0
    );
    assert!(refused(&bash(
        &s,
        &review,
        &folder,
        "pr-watch read nothing orders 12"
    )));

    for command in ["(ls)", "echo $(ls)", "echo `ls`", "ls > /etc/out"] {
        assert!(refused(&bash(&s, &fix, &folder, command)), "{command}");
    }
    for command in ["cat a | grep b", "ls && ls", "ls; ls", "ls > out"] {
        assert_eq!(bash(&s, &fix, &folder, command).code, 0, "{command}");
    }

    assert_eq!(
        bash(&s, &fix, &folder, "ticket-workflow read pr orders 12").code,
        0
    );
    assert!(refused(&bash(&s, &fix, &folder, "gh pr view 12")));
    assert!(refused(&bash(&s, &fix, &folder, "gh pr merge 12")));
    for kind in [
        "review", "fix", "conflict", "check", "plan", "build", "watch",
    ] {
        let edit = bash(
            &s,
            &limits(kind, &folder, &[]),
            &folder,
            "gh pr edit 12 --title x",
        );
        assert!(refused(&edit), "{kind}");
        assert!(edit.err.contains("gh stays off"), "{kind}: {}", edit.err);
    }
    assert!(refused(&bash(
        &s,
        &fix,
        &folder,
        "gh api -X POST repos/o/r/merges"
    )));

    let inside = format!("{folder}/a.txt");
    let read = |path: &str| {
        hook(
            &s,
            &fix,
            &json!({"tool_name": "Read", "tool_input": {"file_path": path}, "cwd": folder}),
        )
    };
    assert_eq!(read(&inside).code, 0);
    assert!(refused(&read("/etc/hosts")));
    assert!(refused(&read(&format!(
        "{folder}/../../../../../../../../../etc/hosts"
    ))));
    let write = |path: &str| {
        hook(
            &s,
            &fix,
            &json!({"tool_name": "Write", "tool_input": {"file_path": path}, "cwd": folder}),
        )
    };
    assert_eq!(write(&format!("{folder}/new.txt")).code, 0);
    assert!(refused(&write("/etc/hosts")));
    assert!(refused(&bash(&s, &fix, &folder, "cat /etc/hosts")));

    let merge = hook(
        &s,
        &fix,
        &json!({"tool_name": "mcp__github__merge_pull_request", "tool_input": {}}),
    );
    assert!(refused(&merge));

    assert!(refused(&s.prw_with(&[], "not json", &["guard", &fix])));
    assert!(refused(&s.prw_with(
        &[],
        "{}",
        &["guard", "{\"kind\": \"nothing\"}"]
    )));
}

#[test]
fn chat_is_no_guarded_kind() {
    let (s, folder) = world();
    let chat = limits("chat", &folder, &["PRJ-1"]);
    let call =
        json!({"tool_name": "Bash", "tool_input": {"command": "gh pr merge 12"}, "cwd": folder});
    let run = hook(&s, &chat, &call);
    assert_eq!(
        run.code, 0,
        "a chat that started before the update still has this hook: its call passes, whatever it is: {}",
        run.err
    );
    assert!(run.err.is_empty() && run.out.is_empty(), "{}", run.err);
    let odd = hook(
        &s,
        &limits("odd", &folder, &[]),
        &json!({"tool_name": "Bash", "tool_input": {"command": "ls"}, "cwd": folder}),
    );
    assert!(
        refused(&odd) && !odd.err.contains("chat"),
        "no other kind passes, and the guard's kinds do not name chat: {}",
        odd.err
    );
    let words = s.prw_with(&[], "", &["guard", "words", "chat"]);
    assert_ne!(words.code, 0, "{}", words.out);
    assert!(
        words.err.contains("chat is no kind of session"),
        "{}",
        words.err
    );
}

#[test]
fn a_jira_refusal_names_each_key_once_the_ticket_first() {
    let (s, folder) = world();
    let keys = s.home().join("build.keys");
    fs::write(&keys, "PRJ-2\nPRJ-1\nPRJ-3\n").expect("the keys file");
    let build = json!({
        "kind": "build", "folders": [folder], "jira_keys": ["PRJ-1"], "keys_file": keys,
    })
    .to_string();
    let said = bash(&s, &build, &folder, "ticket-workflow jira qa PRJ-9 qa.md");
    assert!(refused(&said), "{}", said.err);
    assert!(
        said.err
            .contains("only on PRJ-1, PRJ-2, PRJ-3, not on PRJ-9"),
        "{}",
        said.err
    );
}

#[test]
fn every_read_form_a_kind_may_run_is_one_prw_read_answers() {
    let (s, _) = world();
    let usage = s.prw(&["read", "no-such-form"]).err;
    let answered: Vec<&str> = usage
        .split_once("ticket-workflow read")
        .map_or("", |(_, forms)| forms)
        .split('|')
        .filter_map(|part| part.split_whitespace().next())
        .collect();
    for kind in KINDS {
        for word in words(&s, kind)["words"].as_array().expect("words") {
            if word["name"] != "read" {
                continue;
            }
            for form in word["forms"].as_array().unwrap() {
                let form = form.as_str().unwrap();
                if form.starts_with('/') {
                    continue;
                }
                assert!(
                    answered.contains(&form),
                    "{kind}: ticket-workflow read {form} is allowed but ticket-workflow does not answer it: {usage}"
                );
            }
        }
    }
}

#[test]
fn a_heavy_build_waits_while_the_computer_is_loaded() {
    let (s, folder) = world();
    let fix = limits("fix", &folder, &[]);
    let call = json!({"tool_name": "Bash", "tool_input": {"command": "cargo test"}, "cwd": folder});

    let quick = s.prw_with(&[("PRW_LOAD", "0.1")], &call.to_string(), &["guard", &fix]);
    assert_eq!(quick.code, 0);
    assert_eq!(
        *s.prw(&["mac-waits", "--json"]).json()["waits"]
            .as_array()
            .unwrap(),
        Vec::<Value>::new()
    );

    let mut command = s.command(Path::new(PRW));
    command
        .args(["guard", &fix])
        .env("PRW_LOAD", "9999")
        .env("PRW_MACWAIT_POLL_MS", "50")
        .env("PRW_MACWAIT_LIMIT_S", "3")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut waiting = command.spawn().expect("the guard runs");
    std::io::Write::write_all(
        &mut waiting.stdin.take().unwrap(),
        call.to_string().as_bytes(),
    )
    .unwrap();
    let start = Instant::now();
    let listed = loop {
        let waits = s.prw(&["mac-waits", "--json"]).json()["waits"].clone();
        if !waits.as_array().unwrap().is_empty() || start.elapsed() > Duration::from_secs(10) {
            break waits;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(listed[0]["pid"], waiting.id());
    assert!(s.prw(&["mac-waits"]).out.contains("waits for the Mac"));
    let status = waiting.wait().expect("it ends");
    assert!(status.success(), "it goes on at the limit");
    assert_eq!(
        *s.prw(&["mac-waits", "--json"]).json()["waits"]
            .as_array()
            .unwrap(),
        Vec::<Value>::new()
    );

    let mut ls = s.command(Path::new(PRW));
    ls.args(["guard", &fix])
        .env("PRW_LOAD", "9999")
        .env("PRW_MACWAIT_LIMIT_S", "600")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut ls = ls.spawn().expect("the guard runs");
    let call =
        json!({"tool_name": "Bash", "tool_input": {"command": "ls"}, "cwd": folder}).to_string();
    std::io::Write::write_all(&mut ls.stdin.take().unwrap(), call.as_bytes()).unwrap();
    let cap = Instant::now() + Duration::from_secs(30);
    let ended = loop {
        if let Some(status) = ls.try_wait().unwrap() {
            break Some(status);
        }
        if Instant::now() > cap {
            ls.kill().ok();
            break None;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(
        ended.map(|status| status.code()),
        Some(Some(0)),
        "ls waited for the Mac"
    );
}

#[test]
fn a_review_may_write_in_the_tickets_folder_and_no_other_kind_may() {
    let (s, folder) = world();
    let tickets = s.home().join("t");
    fs::create_dir_all(tickets.join("X")).expect("a ticket folder");
    let limits =
        |kind: &str| json!({"kind": kind, "folders": [folder], "tickets_dir": "~/t"}).to_string();
    let write = |kind: &str, path: &Path| {
        let call = json!({"tool_name": "Write", "tool_input": {"file_path": path}, "cwd": folder});
        prw_apart(&s, &call.to_string(), &["guard", &limits(kind)])
    };
    assert_eq!(write("review", &tickets.join("X/WORK.md")).code, 0);
    assert!(refused(&write(
        "review",
        &s.home().join("t-beside/WORK.md")
    )));
    assert!(refused(&write("fix", &tickets.join("X/WORK.md"))));
}

#[test]
fn a_review_may_edit_its_own_skill_and_no_other_skill_or_kind() {
    let (s, folder) = world();
    let skills = s.home().join(".claude/skills");
    fs::create_dir_all(skills.join("prw-pr-review/references")).expect("the review skill");
    fs::create_dir_all(skills.join("prw-pr-fix")).expect("another skill");
    let write = |kind: &str, path: &Path| {
        let limits = json!({"kind": kind, "folders": [folder]}).to_string();
        let call = json!({"tool_name": "Edit", "tool_input": {"file_path": path}, "cwd": folder});
        prw_apart(&s, &call.to_string(), &["guard", &limits])
    };
    let read_md = skills.join("prw-pr-review/references/read.md");
    assert_eq!(write("review", &read_md).code, 0);
    assert_eq!(
        write("review", &skills.join("prw-pr-review/SKILL.md")).code,
        0
    );
    assert!(refused(&write(
        "review",
        &skills.join("prw-pr-fix/SKILL.md")
    )));
    assert!(refused(&write("fix", &read_md)));
}

#[test]
fn a_review_reads_the_teams_team_file_and_nothing_else_of_that_skill() {
    let (s, folder) = world();
    let team = s.home().join(".claude/skills/ticket-workflow");
    fs::create_dir_all(&team).expect("the team skill");
    fs::write(team.join("TEAM.md"), "repos\n").expect("the team file");
    fs::write(team.join("SKILL.md"), "steps\n").expect("the skill");
    let run = |kind: &str, tool: &str, file: &str| {
        let limits = json!({"kind": kind, "folders": [folder]}).to_string();
        let call =
            json!({"tool_name": tool, "tool_input": {"file_path": team.join(file)}, "cwd": folder});
        prw_apart(&s, &call.to_string(), &["guard", &limits])
    };
    assert_eq!(run("review", "Read", "TEAM.md").code, 0);
    assert!(refused(&run("review", "Write", "TEAM.md")));
    assert!(refused(&run("review", "Read", "SKILL.md")));
    assert!(refused(&run("fix", "Read", "TEAM.md")));
}

#[test]
fn a_session_reads_its_own_saved_tool_output_and_nothing_else_there() {
    let (s, folder) = world();
    let claude = s.home().join(".claude");
    let own = claude.join("projects/p/s1/tool-results");
    fs::create_dir_all(&own).expect("its tool-results");
    fs::create_dir_all(claude.join("projects/p/s2/tool-results")).expect("a sibling's");
    fs::write(own.join("big.txt"), "diff\n").expect("a saved output");
    fs::write(claude.join("settings.json"), "{}").expect("settings");
    for kind in KINDS {
        let limits = limits(kind, &folder, &[]);
        let run = |tool: &str, path: &Path| {
            let call = json!({"tool_name": tool, "tool_input": {"file_path": path},
                "cwd": folder, "session_id": "s1"});
            prw_apart(&s, &call.to_string(), &["guard", &limits])
        };
        assert_eq!(run("Read", &own.join("big.txt")).code, 0, "{kind}");
        assert!(refused(&run("Write", &own.join("big.txt"))), "{kind}");
        assert!(refused(&run(
            "Read",
            &claude.join("projects/p/s2/tool-results/big.txt")
        )));
        assert!(refused(&run(
            "Read",
            &claude.join("projects/p/s1/other.txt")
        )));
        assert!(refused(&run("Read", &claude.join("settings.json"))));
    }
}

#[test]
fn a_session_writes_in_its_own_scratchpad_and_not_a_siblings() {
    let (s, folder) = world();
    let pad = |session: &str| {
        crate::common::guardworld::claude_temp_path(&s, session, "scratchpad/body.md")
    };
    for kind in KINDS {
        let limits = limits(kind, &folder, &[]);
        let run = |path: &str| {
            let call = json!({"tool_name": "Write", "tool_input": {"file_path": path},
                "cwd": folder, "session_id": "s1"});
            prw_apart(&s, &call.to_string(), &["guard", &limits])
        };
        assert_eq!(run(&pad("s1")).code, 0, "{kind}");
        assert!(refused(&run(&pad("s2"))), "{kind}");
        assert!(
            refused(&run(&crate::common::guardworld::claude_temp_path(
                &s,
                "s1",
                "other/body.md"
            ))),
            "{kind}"
        );
    }
}

#[test]
fn a_review_saves_a_job_log_only_into_its_own_scratchpad() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);
    let pad = |session: &str| {
        crate::common::guardworld::claude_temp_path(&s, session, "scratchpad/x.log")
    };
    let run = |command: &str| {
        let call = json!({"tool_name": "Bash", "tool_input": {"command": command},
            "cwd": folder, "session_id": "s1"});
        prw_apart(&s, &call.to_string(), &["guard", &review])
    };
    let own = run(&format!("pr-watch read job orders 671598 {}", pad("s1")));
    assert_eq!(own.code, 0, "{}", own.err);
    let local = run("pr-watch read job orders 671598 x.log");
    assert_eq!(local.code, 0, "{}", local.err);
    assert!(refused(&run(&format!(
        "pr-watch read job orders 671598 {}",
        pad("s2")
    ))));
    assert!(refused(&run("pr-watch read job orders 671598 /etc/x.log")));
    assert!(refused(&run("pr-watch read job orders 671598")));
    let redirect = run(&format!(
        "gh api repos/acme/orders/actions/jobs/671598/logs > {}",
        pad("s1")
    ));
    assert!(refused(&redirect), "{}", redirect.err);
}

#[test]
fn a_review_saves_a_pr_file_only_into_its_own_scratchpad() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);
    let pad = |session: &str| {
        crate::common::guardworld::claude_temp_path(&s, session, "scratchpad/a.png")
    };
    let run = |command: &str| {
        let call = json!({"tool_name": "Bash", "tool_input": {"command": command},
            "cwd": folder, "session_id": "s1"});
        prw_apart(&s, &call.to_string(), &["guard", &review])
    };
    let own = run(&format!(
        "pr-watch read save orders 7 docs/a.png {}",
        pad("s1")
    ));
    assert_eq!(own.code, 0, "{}", own.err);
    let local = run("pr-watch read save orders 7 docs/a.png a.png");
    assert_eq!(local.code, 0, "{}", local.err);
    assert!(refused(&run(&format!(
        "pr-watch read save orders 7 docs/a.png {}",
        pad("s2")
    ))));
    assert!(refused(&run(
        "pr-watch read save orders 7 docs/a.png /etc/a.png"
    )));
    assert!(refused(&run("pr-watch read save orders 7 docs/a.png")));
}

#[test]
fn a_session_reads_its_own_scratchpad_and_not_a_siblings() {
    let (s, folder) = world();
    let pad = |session: &str| {
        crate::common::guardworld::claude_temp_path(&s, session, "scratchpad/fixture.sql")
    };
    for kind in KINDS {
        let limits = limits(kind, &folder, &[]);
        let run = |tool: &str, path: &str| {
            let input = if tool == "Read" {
                json!({"file_path": path})
            } else {
                json!({"command": format!("cat {path}")})
            };
            let call = json!({"tool_name": tool, "tool_input": input,
                "cwd": folder, "session_id": "s1"});
            prw_apart(&s, &call.to_string(), &["guard", &limits])
        };
        for tool in ["Read", "Bash"] {
            assert_eq!(run(tool, &pad("s1")).code, 0, "{kind} {tool}");
            assert!(refused(&run(tool, &pad("s2"))), "{kind} {tool}");
        }
    }
}

#[test]
fn a_review_may_search_the_tickets_folder_and_read_a_repo_it_watches() {
    let (s, folder) = world();
    fs::create_dir_all(s.home().join("t/X")).expect("a ticket folder");
    fs::create_dir_all(s.home().join("t-beside")).expect("a folder beside it");
    let limits = json!({"kind": "review", "folders": [folder], "tickets_dir": "~/t"}).to_string();
    let run = |command: &str| {
        let call = json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": folder});
        prw_apart(&s, &call.to_string(), &["guard", &limits])
    };
    for command in [
        "grep -rn x ~/t",
        "rg x ~/t/X",
        "find ~/t -name WORK.md",
        "pr-watch read repo owner/repo",
    ] {
        assert_eq!(run(command).code, 0, "{command}");
    }
    assert!(refused(&run("grep -rn x ~/t-beside")));
}

#[test]
fn a_fix_session_reads_the_rules_file_of_pr_implement() {
    let (s, folder) = world();
    let rules = s.home().join(".claude/skills/pr-implement/references");
    fs::create_dir_all(&rules).expect("the rules folder");
    fs::create_dir_all(s.home().join(".claude/skills/pr-implement/scripts"))
        .expect("a folder beside it");
    let limits = json!({"kind": "fix", "folders": [folder],
        "read": ["~/.claude/skills/pr-implement/references"]})
    .to_string();
    let run = |command: &str| {
        let call = json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": folder});
        prw_apart(&s, &call.to_string(), &["guard", &limits])
    };
    assert_eq!(
        run("cat ~/.claude/skills/pr-implement/references/rules.md").code,
        0
    );
    assert!(refused(&run(
        "cat ~/.claude/skills/pr-implement/scripts/x.sh"
    )));
}

#[test]
fn a_fix_session_reads_the_code_style_rules_skill_and_no_other_skill() {
    let (s, folder) = world();
    let skills = s.home().join(".claude/skills");
    fs::create_dir_all(skills.join("code-style-rules")).expect("the skill");
    fs::create_dir_all(skills.join("other-skill")).expect("a skill beside it");
    let limits = json!({"kind": "fix", "folders": [folder],
        "read": ["~/.claude/skills/code-style-rules"]})
    .to_string();
    let run = |tool: &str, input: serde_json::Value| {
        let call = json!({"tool_name": tool, "tool_input": input, "cwd": folder});
        prw_apart(&s, &call.to_string(), &["guard", &limits])
    };
    let bash = |command: &str| run("Bash", json!({"command": command}));
    let at = |name: &str| format!("{}/{name}", skills.display());
    assert_eq!(bash("grep -rn x ~/.claude/skills/code-style-rules").code, 0);
    assert_eq!(
        run(
            "Read",
            json!({"file_path": at("code-style-rules/SKILL.md")})
        )
        .code,
        0
    );
    assert!(refused(&bash("grep -rn x ~/.claude/skills/other-skill")));
    assert!(refused(&run(
        "Write",
        json!({"file_path": at("code-style-rules/SKILL.md")})
    )));
}

#[test]
fn a_build_or_fix_session_runs_a_script_git_tracks_in_its_folder() {
    let (s, folder) = world();
    let script = "register/refresh.sh";
    fs::create_dir_all(format!("{folder}/register")).expect("the scripts folder");
    for name in [script, "register/register.py", "register/new.sh"] {
        fs::write(format!("{folder}/{name}"), "true\n").expect("a script");
    }
    for args in [
        &["init", "-q"][..],
        &["add", script, "register/register.py"],
    ] {
        let done = std::process::Command::new("git")
            .args(args)
            .current_dir(&folder)
            .status()
            .expect("git runs");
        assert!(done.success(), "{args:?}");
    }
    for kind in ["build", "fix"] {
        let own = limits(kind, &folder, &[]);
        let run = |command: &str| bash(&s, &own, &folder, command);
        let bash_folder = folder.replace('\\', "/");
        for command in [
            "bash register/refresh.sh check".to_string(),
            format!("bash {bash_folder}/register/refresh.sh"),
            "python3 -I register/register.py check".to_string(),
        ] {
            let said = run(&command);
            assert_eq!(said.code, 0, "{kind}: {command}: {}", said.err);
        }
        for command in [
            "bash register/new.sh",
            "bash register/missing.sh",
            "bash -x register/refresh.sh",
            "bash register/../register/refresh.sh",
            "bash /etc/profile",
            "python3 register/register.py check",
            "python3 -I register/new.sh",
        ] {
            assert!(refused(&run(command)), "{kind}: {command}");
        }
        for (by_path, form) in [
            ("register/refresh.sh check", "bash register/refresh.sh"),
            (
                "register/register.py check",
                "python3 -I register/register.py",
            ),
        ] {
            let said = run(by_path);
            assert!(refused(&said), "{kind}: {by_path}");
            assert!(said.err.contains(form), "{kind}: {by_path}: {}", said.err);
        }
    }
    for kind in ["review", "plan", "conflict", "check"] {
        let own = limits(kind, &folder, &[]);
        let said = bash(&s, &own, &folder, "bash register/refresh.sh check");
        assert!(refused(&said), "{kind}");
    }
}

fn listed_skills(s: &Sandbox, kind: &str) -> Vec<String> {
    words(s, kind)["skills"]
        .as_array()
        .expect("the kind's skills")
        .iter()
        .filter_map(Value::as_str)
        .map(|name| name.trim_start_matches("prw:").to_string())
        .collect()
}

#[test]
fn a_review_session_reads_the_code_style_rules_skill_its_own_skill_sends_it_to() {
    let (s, folder) = world();
    let skills = s.home().join(".claude/skills");
    fs::create_dir_all(skills.join("code-style-rules/tests")).expect("the skill");
    fs::create_dir_all(skills.join("prw-pr-conflict")).expect("a skill not on the review's list");
    let read: Vec<String> = listed_skills(&s, "review")
        .iter()
        .map(|skill| format!("~/.claude/skills/{skill}"))
        .collect();
    let limits = json!({"kind": "review", "folders": [folder], "read": read}).to_string();
    let run = |tool: &str, file: &str| {
        let path = format!("{}/{file}", skills.display());
        let call = json!({"tool_name": tool, "tool_input": {"file_path": path}, "cwd": folder});
        prw_apart(&s, &call.to_string(), &["guard", &limits])
    };
    assert_eq!(run("Read", "code-style-rules/SKILL.md").code, 0);
    assert_eq!(
        run("Read", "code-style-rules/tests/common-rules.md").code,
        0
    );
    assert!(refused(&run(
        "Write",
        "code-style-rules/tests/common-rules.md"
    )));
    assert!(refused(&run("Read", "prw-pr-conflict/SKILL.md")));
}

fn skill_texts(dir: &Path, into: &mut Vec<String>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            skill_texts(&path, into);
        } else if path.extension().is_some_and(|got| got == "md") {
            into.push(fs::read_to_string(&path).expect("a skill's text"));
        }
    }
}

const NEVER_REACHED: [(&str, &str); 2] =
    [("plan", "prw-verify-changes"), ("plan", "verify-changes")];

#[test]
fn every_skill_a_shipped_skill_says_to_read_first_is_on_its_kinds_list() {
    let s = Sandbox::new(PRW);
    let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills-prw");
    let lists: Vec<(&str, Vec<String>)> = KINDS
        .iter()
        .map(|kind| (*kind, listed_skills(&s, kind)))
        .collect();
    let known: Vec<&String> = lists.iter().flat_map(|(_, list)| list).collect();
    for (kind, list) in &lists {
        let mut texts = Vec::new();
        skill_texts(&shipped.join(&list[0]), &mut texts);
        for line in texts.iter().flat_map(|text| text.lines()) {
            if !line.contains(" first") {
                continue;
            }
            for name in known
                .iter()
                .filter(|name| line.contains(&format!("`{name}`")))
                .filter(|name| !NEVER_REACHED.contains(&(*kind, name.as_str())))
            {
                assert!(
                    list.contains(name),
                    "{kind}: its skill says to read `{name}` first, and its list lacks it: {line}"
                );
            }
        }
    }
}

#[test]
fn a_fix_sessions_old_word_passes_the_guard_so_prw_names_the_new_one() {
    const NEW: &str =
        "use ticket-workflow settled <id> <outcome>: fixed, no-code, no-change or not-mine";
    let (s, folder) = world();
    let fix = limits("fix", &folder, &[]);
    let review = limits("review", &folder, &[]);

    for (old, rest, says) in [
        (
            "comment",
            r#"t1 fixed "Guard added" --reply "Fixed in the next push""#,
            format!("{NEW}, or ticket-workflow your-call <id> <why>"),
        ),
        ("change-done", r#"h1 "done""#, NEW.to_string()),
        ("not-mine", r#"t1 "another PR's""#, NEW.to_string()),
    ] {
        let call = format!("ticket-workflow {old} orders 195 {rest}");
        let passed = bash(&s, &fix, &folder, &call);
        assert_eq!(passed.code, 0, "{old}: {}", passed.err);
        let answer = s.prw(&[old, "orders", "195", "t1", "fixed"]);
        assert_ne!(answer.code, 0, "{old} does nothing");
        assert_eq!(
            answer.err.trim(),
            format!("ticket-workflow: {says}"),
            "{old}"
        );
    }
    assert_eq!(refusal_records(&s), 0, "an old word leaves no record");

    let other = bash(&s, &review, &folder, "pr-watch comment orders 195 t1 fixed");
    assert!(refused(&other), "{}", other.err);
    assert!(
        other.err.contains("not a word of a review session"),
        "{}",
        other.err
    );
    let nonsense = bash(&s, &fix, &folder, "ticket-workflow nonsense");
    assert!(refused(&nonsense), "{}", nonsense.err);
    assert!(
        nonsense.err.contains("Your words: ack, settled"),
        "{}",
        nonsense.err
    );
    assert_eq!(refusal_records(&s), 2);
}

fn refusal_records(s: &Sandbox) -> usize {
    let listed = s.prw(&["errors", "--json"]).json();
    listed["errors"].as_array().map_or(0, |rows| {
        rows.iter()
            .filter(|record| {
                !record["message"]
                    .as_str()
                    .is_some_and(|message| message.starts_with("Steps the guard refused"))
            })
            .count()
    })
}

fn refusal_record(s: &Sandbox, step: &str) -> Value {
    let listed = s.prw(&["errors", "--json"]).json();
    let records = listed["errors"].as_array().expect("the records").clone();
    let found = records
        .into_iter()
        .filter(|record| {
            !record["message"]
                .as_str()
                .is_some_and(|message| message.starts_with("Steps the guard refused"))
        })
        .find(|record| {
            record["message"]
                .as_str()
                .is_some_and(|message| message.contains(step))
        });
    found.unwrap_or_else(|| panic!("no record of {step}"))
}

fn nothing_to_add(s: &Sandbox, step: &str) -> String {
    let record = refusal_record(s, step);
    assert_eq!(record["severity"], "info", "{record}");
    let hint = record["fixHint"].as_str().unwrap_or_default().to_string();
    assert!(hint.contains("nothing is to add"), "{hint}");
    assert!(!hint.contains("lacks it"), "{hint}");
    hint
}

fn review_says(s: &Sandbox, folder: &str, command: &str) -> Run {
    let run = s.prw(&["state", "list", "pr", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let id = session_id(Kind::Review, "", "orders", "12");
    let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
    db.write(|tx| {
        tx.exec(
            "INSERT OR IGNORE INTO sessions (id, kind, key, pr, job, host, claude, since, state)
         VALUES (?1, 'review', '', 'orders#12', '', '', '', 1, 'live')",
            [id],
        )
    })
    .unwrap();
    let call = json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": folder});
    s.prw_with(
        &[("PR_WATCH_BACKGROUND", id)],
        &call.to_string(),
        &["guard", &limits("review", folder, &[])],
    )
}

#[test]
fn a_refs_form_typed_without_refs_names_prw_read_refs() {
    let (s, folder) = world();
    for (form, call) in [
        ("ls", "pr-watch read ls docs-repo"),
        ("show", "pr-watch read show docs-repo a.md"),
        ("grep", "pr-watch read grep -n x docs-repo"),
        ("diff", "pr-watch read diff docs-repo abc"),
        ("permalink", "pr-watch read permalink docs-repo a.md 3-4"),
    ] {
        let said = review_says(&s, &folder, call);
        assert!(refused(&said), "{form}: {}", said.err);
        let line = format!("pr-watch read {form} is under refs: pr-watch read refs {form} ");
        assert!(said.err.contains(&line), "{form}: {}", said.err);
    }
    let bare = review_says(&s, &folder, "pr-watch read grep maxGiftWrapFees");
    assert!(refused(&bare), "{}", bare.err);
    assert!(
        bare.err.contains("pr-watch read refs grep "),
        "{}",
        bare.err
    );
    nothing_to_add(&s, "pr-watch read ls");
}

#[test]
fn a_refs_form_on_the_sessions_own_repo_names_its_checkout() {
    let (s, folder) = world();
    for (form, call) in [
        ("ls", "pr-watch read ls orders"),
        ("show", "pr-watch read show orders a.md"),
        ("grep", "pr-watch read grep -n x orders"),
        ("diff", "pr-watch read diff orders abc"),
        ("permalink", "pr-watch read permalink orders a.md 3-4"),
    ] {
        let said = review_says(&s, &folder, call);
        assert!(refused(&said), "{form}: {}", said.err);
        for part in [
            "orders is your own repo. Read it in your checkout",
            "pr-watch read code orders <pattern>",
        ] {
            assert!(said.err.contains(part), "{form}: {}", said.err);
        }
        assert!(
            !said.err.contains("pr-watch read refs"),
            "{form}: {}",
            said.err
        );
    }
}

#[test]
fn a_grep_pattern_that_looks_like_the_own_repo_is_not_its_repo() {
    let (s, folder) = world();
    for call in [
        "pr-watch read grep -C 3 orders",
        "pr-watch read grep -e foo -e orders",
        "pr-watch read grep orders",
    ] {
        let said = review_says(&s, &folder, call);
        assert!(refused(&said), "{call}: {}", said.err);
        assert!(
            said.err
                .contains("pr-watch read grep is under refs: pr-watch read refs grep "),
            "{call}: {}",
            said.err
        );
        assert!(!said.err.contains("your own repo"), "{call}: {}", said.err);
    }
}

#[test]
fn a_refs_form_on_the_own_repo_by_its_full_name_names_its_checkout() {
    let (s, folder) = world();
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders-service", "name": "orders"}]}"#);
    for call in [
        "pr-watch read ls orders-service",
        "pr-watch read ls acme/orders-service",
    ] {
        let said = review_says(&s, &folder, call);
        assert!(refused(&said), "{call}: {}", said.err);
        assert!(
            said.err
                .contains("is your own repo. Read it in your checkout"),
            "{call}: {}",
            said.err
        );
        assert!(
            !said.err.contains("pr-watch read refs"),
            "{call}: {}",
            said.err
        );
    }
}

#[test]
fn a_search_pattern_is_not_a_path_and_a_file_outside_stays_refused() {
    let (s, folder) = world();
    let run = |command: &str| {
        let call = json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": folder});
        prw_apart(
            &s,
            &call.to_string(),
            &["guard", &limits("review", &folder, &[])],
        )
    };
    for command in [
        r#"grep -n "// \|^abstract\|^}" a.java"#,
        "grep -rn -A 3 '/api/v1' .",
        "grep -ne /one -e/two --regexp /three --regexp=/four a.java",
        "grep --include='*.java' -m1 -- /api a.java",
        "rg -n -g '*.java' '//.*todo' .",
    ] {
        let reply = run(command);
        assert!(!refused(&reply), "{command}: {}", reply.err);
    }
    for command in [
        "grep // /etc/hosts",
        "grep /etc/hosts -e x",
        "grep -e x /etc/hosts",
        "grep -f patterns /etc/hosts",
        "grep -f /etc/hosts a.java",
        "grep -nf/etc/hosts a.java",
        "grep --file=/etc/hosts a.java",
        "grep -Y /etc/hosts a.java",
        "grep /etc/host*",
        "grep -e /etc/host? a.java",
        "rg --files /etc",
        "rg -e x /etc/hosts",
        "cat /etc/hosts",
    ] {
        let reply = run(command);
        assert!(refused(&reply), "{command}: {} {}", reply.code, reply.err);
    }
}

#[test]
fn a_read_refused_in_a_package_cache_names_prw_libfile() {
    let (s, folder) = world();
    let pom = s.home().join(".m2/repository/a/b/c.pom");
    let other = s.home().join("other/c.pom");
    for file in [&pom, &other] {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "x").unwrap();
    }
    let run = |kind: &str, tool: &str, input: Value| {
        let call = json!({"tool_name": tool, "tool_input": input, "cwd": folder});
        prw_apart(
            &s,
            &call.to_string(),
            &["guard", &limits(kind, &folder, &[])],
        )
    };
    let cache = run(
        "review",
        "Bash",
        json!({"command": "grep -n x ~/.m2/repository/a/b/c.pom"}),
    );
    assert!(refused(&cache), "{} {:?}", cache.code, cache.err);
    for want in [
        "is outside your folders",
        "usage: ticket-workflow libfile <path> [<entry>]",
        "--grep",
    ] {
        assert!(cache.err.contains(want), "{}", cache.err);
    }
    let root = run(
        "review",
        "Bash",
        json!({"command": "grep -rn x ~/.m2/repository"}),
    );
    assert!(refused(&root), "{}", root.err);
    assert!(root.err.contains("ticket-workflow libfile"), "{}", root.err);
    let guess = run(
        "review",
        "Bash",
        json!({"command": "cat ~/.m2/repository/a/b/1.2/b-1.2.pom"}),
    );
    assert!(refused(&guess), "{}", guess.err);
    assert!(
        guess.err.contains("ticket-workflow libfile"),
        "{}",
        guess.err
    );
    let escape = run(
        "review",
        "Bash",
        json!({"command": "cat ~/.m2/repository/../nope/x.pom"}),
    );
    assert!(
        !escape.err.contains("ticket-workflow libfile"),
        "{}",
        escape.err
    );
    let tool = run("review", "Read", json!({"file_path": pom}));
    assert!(refused(&tool), "{}", tool.err);
    assert!(tool.err.contains("ticket-workflow libfile"), "{}", tool.err);
    let elsewhere = run(
        "review",
        "Bash",
        json!({"command": "grep -n x ~/other/c.pom"}),
    );
    assert!(refused(&elsewhere), "{}", elsewhere.err);
    assert!(
        elsewhere
            .err
            .contains("is outside your folders; read only inside them"),
        "{}",
        elsewhere.err
    );
    assert!(
        !elsewhere.err.contains("ticket-workflow libfile"),
        "{}",
        elsewhere.err
    );
    let watch = run("watch", "Read", json!({"file_path": pom}));
    assert!(refused(&watch), "{}", watch.err);
    assert!(
        !watch.err.contains("ticket-workflow libfile"),
        "{}",
        watch.err
    );
}

#[test]
fn a_read_refused_in_a_package_cache_is_info_in_errors() {
    let (s, folder) = world();
    let dir = s.home().join(".m2/repository/common-giftwrap/1.0");
    let other = s.home().join("other/c.pom");
    fs::create_dir_all(&dir).unwrap();
    fs::create_dir_all(other.parent().unwrap()).unwrap();
    fs::write(&other, "x").unwrap();

    let run = |kind: &str, command: &str| {
        let call = json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": folder});
        prw_apart(
            &s,
            &call.to_string(),
            &["guard", &limits(kind, &folder, &[])],
        )
    };
    let cache = run("fix", r#"find ~/.m2/repository -type d -name "1.*""#);
    assert!(refused(&cache), "{}", cache.err);
    assert!(
        cache.err.contains("ticket-workflow libfile"),
        "{}",
        cache.err
    );
    let hint = nothing_to_add(&s, "find ~/.m2/repository");
    assert!(hint.contains("ticket-workflow libfile"), "{hint}");

    let plain = run("fix", "cat ~/other/c.pom");
    assert!(refused(&plain), "{}", plain.err);
    let gap = refusal_record(&s, "cat ~/other/c.pom");
    assert_eq!(gap["severity"], "info", "{gap}");
}

#[test]
fn a_read_refused_in_a_reference_repo_names_prw_read_refs_and_is_info() {
    let (s, folder) = world();
    let ref_dir = s.home().join("Workspace/team-repo-platform");
    let beside = s.home().join("Workspace/unrelated-repo");
    fs::create_dir_all(&ref_dir).unwrap();
    fs::create_dir_all(&beside).unwrap();
    s.config(&json!({"me": "me", "reference_repos": [ref_dir]}).to_string());

    let run = |kind: &str, command: &str| {
        let call = json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": folder});
        prw_apart(
            &s,
            &call.to_string(),
            &["guard", &limits(kind, &folder, &[])],
        )
    };
    let ref_bash = ref_dir.to_string_lossy().replace('\\', "/");
    let beside_bash = beside.to_string_lossy().replace('\\', "/");
    let found = run("review", &format!(r#"find {ref_bash} -name "Typed*""#));
    assert!(refused(&found), "{}", found.err);
    assert!(found.err.contains("pr-watch read refs"), "{}", found.err);
    let hint = nothing_to_add(&s, &format!("find {ref_bash}"));
    assert!(hint.contains("pr-watch read refs"), "{hint}");

    let tag = run(
        "review",
        &format!("git -C {ref_bash} tag --sort=-creatordate"),
    );
    assert!(refused(&tag), "{}", tag.err);
    assert!(tag.err.contains("pr-watch read refs"), "{}", tag.err);
    let hint = nothing_to_add(&s, &format!("git -C {ref_bash} tag"));
    assert!(hint.contains("pr-watch read refs"), "{hint}");

    let other = run("review", &format!("find {beside_bash} -name x"));
    assert!(refused(&other), "{}", other.err);
    assert!(!other.err.contains("pr-watch read refs"), "{}", other.err);
    let gap = refusal_record(&s, &format!("find {beside_bash}"));
    assert_eq!(gap["severity"], "info", "{gap}");
}

mod guard_own_output {
    use std::fs;

    use prw_types::hostpath::HostPath;
    use serde_json::json;

    use crate::common::guardworld::{claude_temp_path, limits, prw_apart, refused, world, KINDS};

    #[test]
    fn a_session_reads_its_own_saved_output_with_bash_and_not_a_siblings() {
        let (s, folder) = world();
        let claude = s.home().join(".claude");
        fs::create_dir_all(claude.join("projects/p/s1/tool-results")).expect("its tool-results");
        let own = HostPath::to_slashes(
            &claude
                .join("projects/p/s1/tool-results/big.txt")
                .to_string_lossy(),
        );
        let sibling = HostPath::to_slashes(
            &claude
                .join("projects/p/s2/tool-results/big.txt")
                .to_string_lossy(),
        );
        let settings = HostPath::to_slashes(&claude.join("settings.json").to_string_lossy());
        let other_txt =
            HostPath::to_slashes(&claude.join("projects/p/s1/other.txt").to_string_lossy());
        let own_tasks = claude_temp_path(&s, "s1", "tasks/b1.output");
        let sibling_tasks = claude_temp_path(&s, "s2", "tasks/b1.output");
        let other_temp = claude_temp_path(&s, "s1", "other/b1.output");
        for kind in KINDS {
            let limits = limits(kind, &folder, &[]);
            let run = |command: &str| {
                let call = json!({"tool_name": "Bash", "tool_input": {"command": command},
                "cwd": folder, "session_id": "s1"});
                prw_apart(&s, &call.to_string(), &["guard", &limits])
            };
            for command in [
                format!("cat {own}"),
                format!("head -n 5 {own}"),
                format!("grep -n error {own}"),
                format!("rg error {own}"),
                format!("cat {own_tasks}"),
                format!("tail -n 20 {own_tasks}"),
                format!("grep -c error {own_tasks}"),
            ] {
                let said = run(&command);
                assert_eq!(said.code, 0, "{kind}: {command}: {}", said.err);
            }
            for command in [
                format!("cat {sibling}"),
                format!("grep error {sibling_tasks}"),
                format!("cat {settings}"),
                format!("cat {other_txt}"),
                format!("cat {other_temp}"),
            ] {
                assert!(refused(&run(&command)), "{kind}: {command}");
            }
        }
    }

    #[test]
    fn the_tasks_folder_is_read_by_the_read_tool_too_and_written_by_no_tool() {
        let (s, folder) = world();
        for kind in KINDS {
            let limits = limits(kind, &folder, &[]);
            let tool = |name: &str, session: &str| {
                let call = json!({
                    "tool_name": name,
                    "tool_input": {"file_path": claude_temp_path(&s, session, "tasks/b1.output")},
                    "cwd": folder,
                    "session_id": "s1"
                });
                prw_apart(&s, &call.to_string(), &["guard", &limits])
            };
            assert_eq!(tool("Read", "s1").code, 0, "{kind}");
            assert!(refused(&tool("Read", "s2")), "{kind}");
            assert!(refused(&tool("Write", "s1")), "{kind}");
            assert!(refused(&tool("Edit", "s1")), "{kind}");
        }
    }
}

mod leftovers_guard {
    use std::fs;

    use serde_json::json;

    use crate::common::fixworld::{at, thread, told_on, B};
    use crate::common::ghworld::{answer, node, world_for};
    use crate::common::guardworld::{bash, limits, prw_apart, refused, world};
    use crate::common::World;

    fn github(w: &World) {
        let fields = json!({"headRefOid": "abc1234def5678", "reviewThreads": {"nodes": [thread("PRRT_me", "me", "rename it")]}});
        let prs = [(167, node(167, "me", "ORD-5 Add the thing", &fields))];
        w.s.world(
            &json!({"answers": [
                crate::common::ghworld::open_list("acme/orders", &[167]),
                answer(&["api", "graphql"], &["name=orders"], &world_for(&prs).to_string()),
                crate::common::ghworld::user("me"),
            ]})
            .to_string(),
        );
    }

    #[test]
    fn a_session_writes_in_the_memory_folder_of_its_start_folder_and_nowhere_else_under_the_config()
    {
        let (s, folder) = world();
        let name: String = prw_types::hostpath::HostPath::canonical(std::path::Path::new(&folder))
            .unwrap()
            .to_string_lossy()
            .chars()
            .map(|sign| {
                if sign.is_ascii_alphanumeric() {
                    sign
                } else {
                    '-'
                }
            })
            .collect();
        let projects = s.home().join(".claude/projects");
        let write = |path: String| {
            let call = json!({"tool_name": "Write", "tool_input": {"file_path": path, "content": "x"}, "cwd": folder});
            let guard = limits("fix", &folder, &[]);
            prw_apart(&s, &call.to_string(), &["guard", &guard])
        };
        let own = write(format!("{}/{name}/memory/note.md", projects.display()));
        assert_eq!(own.code, 0, "{}", own.err);
        for outside in [
            format!("{}/{name}-other/memory/note.md", projects.display()),
            format!("{}/{name}/note.md", projects.display()),
            format!("{}/settings.json", s.home().join(".claude").display()),
        ] {
            assert!(refused(&write(outside.clone())), "{outside}");
        }
    }

    #[test]
    fn a_handed_rebase_is_lent_to_the_prs_sessions_in_its_worktree_and_to_no_other_command() {
        let w = told_on(github);
        let worktree = w.s.state().join("checkouts/orders-167");
        fs::create_dir_all(&worktree).unwrap();
        let guard = limits("fix", &worktree.to_string_lossy(), &[]);
        let git = |command: &str| bash(&w.s, &guard, &worktree.to_string_lossy(), command);
        let rebase = "git rebase --onto 1111111 2222222";
        assert!(refused(&git(rebase)), "nothing is lent before a hand");

        let hand = format!("rebase it: {rebase}, then push");
        assert_eq!(at(&w, B, &["change", "orders", "167", &hand]).code, 0);
        let lent = git(rebase);
        assert_eq!(lent.code, 0, "{}", lent.err);
        assert!(
            lent.out.contains(r#""permissionDecision":"allow""#),
            "{}",
            lent.out
        );
        assert_eq!(
            git("git rebase --onto 1111111aaaa 2222222").code,
            0,
            "a longer id of the same commit"
        );
        for words in ["git rebase --continue", "git rebase --abort"] {
            assert_eq!(git(words).code, 0, "{words}");
        }
        for words in [
            "git rebase --onto 3333333 2222222",
            "git cherry-pick 1111111",
            "git cherry-pick --continue",
            "git rebase main",
        ] {
            assert!(refused(&git(words)), "{words}");
        }
        let elsewhere = bash(&w.s, &guard, &w.s.home().to_string_lossy(), rebase);
        assert!(refused(&elsewhere), "only in the PR's worktree");
    }

    #[test]
    fn a_handed_cherry_pick_is_lent_with_its_continue_and_abort() {
        let w = told_on(github);
        let worktree = w.s.state().join("checkouts/orders-167");
        fs::create_dir_all(&worktree).unwrap();
        let guard = limits("fix", &worktree.to_string_lossy(), &[]);
        let git = |command: &str| bash(&w.s, &guard, &worktree.to_string_lossy(), command);
        assert_eq!(
            at(
                &w,
                B,
                &["change", "orders", "167", "take git cherry-pick abcdef1."]
            )
            .code,
            0
        );
        for words in [
            "git cherry-pick abcdef1",
            "git cherry-pick --continue",
            "git cherry-pick --abort",
        ] {
            assert_eq!(git(words).code, 0, "{words}");
        }
        assert!(
            refused(&git("git rebase --continue")),
            "a rebase was not handed"
        );
    }

    #[test]
    fn a_read_with_a_pipe_in_its_quoted_pattern_is_one_command_and_a_dollar_in_double_quotes_is_told_apart(
    ) {
        let (s, folder) = world();
        let guard = limits("review", &folder, &[]);
        let run = |command: &str| bash(&s, &guard, &folder, command);
        for allowed in [
            "pr-watch read code orders 'a | b'",
            "pr-watch read code orders \"a | b\"",
        ] {
            let told = run(allowed);
            assert_eq!(told.code, 0, "{allowed}: {}", told.err);
        }
        let piped = run("pr-watch read code orders a | grep y");
        assert_eq!(piped.code, 0, "{}", piped.err);
        let sub = run("pr-watch read code orders $(id)");
        assert!(refused(&sub) && sub.err.contains("$("), "{}", sub.err);
        let dollar = run("pr-watch read code orders \"select($n)\"");
        assert!(refused(&dollar), "{}", dollar.err);
        assert!(
            dollar.err.contains('$') && !dollar.err.contains("$("),
            "{}",
            dollar.err
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_review_reads_the_step_files_of_a_skill_it_lists_through_the_link_and_the_copy_and_nothing_else_of_the_config(
    ) {
        let (s, folder) = world();
        let skills = s.home().join(".claude/skills");
        let copy = s.state().join("skills/prw-pr-review");
        let app = s.root().join("app/prw-pr-review");
        for dir in [&skills, &copy.join("references"), &app.join("references")] {
            fs::create_dir_all(dir).unwrap();
        }
        for step in [
            copy.join("references/pass.md"),
            app.join("references/pass.md"),
        ] {
            fs::write(step, "steps").unwrap();
        }
        fs::write(skills.join("../settings.json"), "{}").unwrap();
        std::os::unix::fs::symlink(&app, skills.join("prw-pr-review")).unwrap();
        let read = [
            format!("{}/prw-pr-review", skills.display()),
            copy.display().to_string(),
        ];
        let guard = json!({"kind": "review", "folders": [folder], "read": read}).to_string();
        let run = |tool: &str, input: serde_json::Value| {
            let call = json!({"tool_name": tool, "tool_input": input, "cwd": folder});
            prw_apart(&s, &call.to_string(), &["guard", &guard])
        };
        let linked = skills.join("prw-pr-review/references/pass.md");
        let copied = copy.join("references/pass.md");
        for path in [&linked, &copied] {
            let path = path.display().to_string();
            let read = run("Read", json!({"file_path": path}));
            assert_eq!(read.code, 0, "{}", read.err);
            let cat = run("Bash", json!({"command": format!("cat {path}")}));
            assert_eq!(cat.code, 0, "{}", cat.err);
        }
        let settings = skills.join("../settings.json").display().to_string();
        let other = skills.join("prw-tests/SKILL.md").display().to_string();
        for outside in [&settings, &other] {
            assert!(
                refused(&run("Read", json!({"file_path": outside}))),
                "{outside}"
            );
            assert!(
                refused(&run("Bash", json!({"command": format!("cat {outside}")}))),
                "{outside}"
            );
        }
        for target in [&copied, &skills.join("prw-tests/SKILL.md")] {
            let write = run(
                "Write",
                json!({"file_path": target.display().to_string(), "content": "x"}),
            );
            assert!(refused(&write), "{}", target.display());
        }
    }
}

#[test]
fn the_docker_socket_spelled_in_full_is_looked_at_by_a_build_session() {
    let (s, folder) = world();
    let home = s.home().to_string_lossy().replace('\\', "/");
    let full = format!("ls -la {home}/.docker/run/docker.sock");
    let build = limits("build", &folder, &[]);
    let said = bash(&s, &build, &folder, &full);
    assert_eq!(said.code, 0, "{}", said.err);
}

#[test]
fn a_build_session_runs_the_team_skills_cloudbeaver_query_and_nothing_else_of_python() {
    let (s, folder) = world();
    let script = "~/.claude/skills/ticket-workflow/cloudbeaver-query.py";
    let home = s.home().to_string_lossy().replace('\\', "/");
    let build = limits("build", &folder, &[]);
    let run = |command: &str| bash(&s, &build, &folder, command);
    for command in [
        format!("python3 -I {script} postgres-jdbc-x \"select 1\""),
        format!("python3 -I {script} postgres-jdbc-x \"select 1\" \"select 2\""),
        format!(
            "python3 -I {home}/.claude/skills/ticket-workflow/cloudbeaver-query.py c \"select 1\""
        ),
    ] {
        let said = run(&command);
        assert_eq!(said.code, 0, "{command}: {}", said.err);
    }
    for command in [
        format!("python3 {script} postgres-jdbc-x \"select 1\""),
        "python3 -I ~/.claude/skills/other/cloudbeaver-query.py c \"select 1\"".to_string(),
        format!("python3 -I {script}"),
        format!("python3 -I {script} c"),
        format!("python3 -I -c {script} c \"select 1\""),
        format!("python3 -I {script} -x c \"select 1\""),
        "python3 -c \"print(1)\"".to_string(),
    ] {
        assert!(refused(&run(&command)), "{command}");
    }
    let review = limits("review", &folder, &[]);
    assert!(refused(&bash(
        &s,
        &review,
        &folder,
        &format!("python3 -I {script} c \"select 1\"")
    )));
}

#[test]
fn a_dollar_in_double_quotes_is_refused_only_where_an_expansion_can_start() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);
    let run = |command: &str| bash(&s, &build, &folder, command);
    for command in [
        r#"grep -E "foo$" x.log"#,
        r#"grep -E "a$ b" x.log"#,
        r#"grep -E "a$)" x.log"#,
    ] {
        let said = run(command);
        assert_eq!(said.code, 0, "{command}: {}", said.err);
    }
    for command in [
        r#"echo "$HOME""#,
        r#"echo "${HOME}""#,
        r#"echo "$(id)""#,
        r#"echo "$1""#,
        r#"echo "$?""#,
        r#"echo "a`id`""#,
        r#"grep -E "a$" "$HOME""#,
    ] {
        assert!(refused(&run(command)), "{command}");
    }
}

#[test]
fn sed_in_place_allows_own_folder_and_refuses_outside_as_info() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);
    fs::write(Path::new(&folder).join("a.txt"), "a\n").unwrap();

    let in_place = bash(&s, &build, &folder, "sed -i '' 's/a/b/' a.txt");
    assert_eq!(in_place.code, 0, "{}", in_place.err);

    let outside = bash(&s, &build, &folder, "sed -i '' 's/a/b/' /etc/passwd");
    assert!(refused(&outside), "{}", outside.err);
    let outside_rec = refusal_record(&s, "sed -i");
    assert_eq!(outside_rec["severity"], "info", "{outside_rec}");

    let print = bash(&s, &build, &folder, "sed -n '1,5p' a.txt");
    assert_eq!(print.code, 0, "{}", print.err);

    let plain = bash(&s, &build, &folder, "sed 's/a/b/' a.txt");
    assert_eq!(plain.code, 0, "{}", plain.err);

    let writes = bash(&s, &build, &folder, "sed 's/a/b/w out' a.txt");
    assert!(refused(&writes), "{}", writes.err);
    assert!(
        writes.err.contains("only p, =, d, q and s"),
        "{}",
        writes.err
    );
    let gap = refusal_record(&s, "sed 's/a/b/w out'");
    assert_eq!(gap["severity"], "info", "{gap}");
}

#[test]
fn build_rm_in_ticket_folder_names_scratchpad_and_is_info() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);
    let ticket = s.home().join(".pr-watch/tickets/API-8154");
    fs::create_dir_all(&ticket).unwrap();
    fs::create_dir_all(Path::new(&folder).join("target/debug")).unwrap();

    let rm_ticket = bash(
        &s,
        &build,
        &folder,
        &format!(
            "rm {}/x.tmp",
            prw_types::hostpath::HostPath::to_slashes(&ticket.to_string_lossy())
        ),
    );
    assert!(refused(&rm_ticket), "{}", rm_ticket.err);
    assert!(rm_ticket.err.contains("scratchpad"), "{}", rm_ticket.err);
    let hint = nothing_to_add(&s, "rm ");
    assert!(hint.contains("scratchpad"), "{hint}");

    let rm_target = bash(&s, &build, &folder, "rm -rf target/debug");
    assert_eq!(rm_target.code, 0, "{}", rm_target.err);
}

#[test]
fn on_claude_code_an_unknown_tool_still_passes() {
    let (s, folder) = world();
    let fix = limits("fix", &folder, &[]);
    let other = hook(
        &s,
        &fix,
        &json!({"tool_name": "WebSearch", "tool_input": {"query": "x"}, "cwd": folder}),
    );
    assert_eq!(other.code, 0, "{}", other.err);
}

mod agy {
    use serde_json::{json, Value};
    use testkit::{Run, Sandbox};

    use crate::common::guardworld::{limits, prw_apart, world};

    fn agy_hook(s: &Sandbox, limits: &str, call: &Value) -> Run {
        prw_apart(s, &call.to_string(), &["guard", "--cli", "agy", limits])
    }

    fn agy_run(s: &Sandbox, limits: &str, folder: &str, command: &str) -> Run {
        agy_hook(
            s,
            limits,
            &json!({
                "cwd": folder,
                "conversationId": "conv-1",
                "toolCall": {"name": "run_command", "args": {"CommandLine": command}},
            }),
        )
    }

    fn allowed(run: &Run) -> bool {
        run.code == 0
            && serde_json::from_str::<Value>(&run.out).is_ok_and(|v| v["decision"] == "allow")
    }

    fn denied(run: &Run) -> Option<String> {
        if run.code != 0 {
            return None;
        }
        let parsed = serde_json::from_str::<Value>(&run.out).ok()?;
        (parsed["decision"] == "deny")
            .then(|| parsed["reason"].as_str().unwrap_or_default().to_string())
    }

    #[test]
    fn the_guard_keeps_an_agy_session_inside_its_kind() {
        let (s, folder) = world();
        let fix = limits("fix", &folder, &[]);
        let review = limits("review", &folder, &[]);

        let push = agy_run(&s, &fix, &folder, "git push origin HEAD");
        let why = denied(&push).expect("push denied");
        assert!(why.contains("ticket-workflow fixes-staged"), "{why}");
        assert!(allowed(&agy_run(&s, &fix, &folder, "git diff HEAD")));
        assert!(allowed(&agy_run(&s, &fix, &folder, "git add a.txt")));
        assert!(denied(&agy_run(&s, &review, &folder, "git add a.txt")).is_some());
        assert!(denied(&agy_run(&s, &fix, &folder, "git commit -m x")).is_some());
        assert!(denied(&agy_run(&s, &fix, &folder, "git -C /etc status")).is_some());
        assert!(allowed(&agy_run(
            &s,
            &fix,
            &folder,
            "ticket-workflow fixes-staged"
        )));
        assert!(denied(&agy_run(&s, &review, &folder, "pr-watch fixes-staged")).is_some());
        assert!(denied(&agy_run(
            &s,
            &review,
            &folder,
            "ticket-workflow fixes-staged"
        ))
        .is_some());
        assert!(denied(&agy_run(&s, &fix, &folder, "ticket-workflow serve")).is_some());
        assert!(allowed(&agy_run(
            &s,
            &review,
            &folder,
            "pr-watch read pr orders 12"
        )));
        assert!(denied(&agy_run(
            &s,
            &review,
            &folder,
            "pr-watch read nothing orders 12"
        ))
        .is_some());
        assert!(denied(&agy_run(&s, &fix, &folder, "gh pr merge 12")).is_some());
        assert!(allowed(&agy_run(
            &s,
            &fix,
            &folder,
            "ticket-workflow read pr orders 12"
        )));
        for ok in ["cat a | grep b", "ls && ls", "ls; ls"] {
            assert!(allowed(&agy_run(&s, &fix, &folder, ok)), "{ok}");
        }
        for bad in ["(ls)", "echo $(ls)", "ls > /etc/out"] {
            assert!(denied(&agy_run(&s, &fix, &folder, bad)).is_some(), "{bad}");
        }

        let inside = format!("{folder}/a.txt");
        let read = |path: &str| {
            agy_hook(
                &s,
                &fix,
                &json!({"cwd": folder, "conversationId": "conv-1", "toolCall": {"name": "read_file", "args": {"Path": path}}}),
            )
        };
        assert!(allowed(&read(&inside)));
        assert!(denied(&read("/etc/hosts")).is_some());

        let write = |path: &str| {
            agy_hook(
                &s,
                &fix,
                &json!({"cwd": folder, "conversationId": "conv-1", "toolCall": {"name": "write_file", "args": {"Path": path}}}),
            )
        };
        assert!(allowed(&write(&format!("{folder}/new.txt"))));
        assert!(denied(&write("/etc/hosts")).is_some());
        assert!(denied(&write("")).is_some());

        let session_agents = format!("{folder}/session-agents/s1/.agents/hooks.json");
        assert!(denied(&write(&session_agents)).is_some());

        let brain = s
            .home()
            .join(".gemini/antigravity-cli/brain/conv-1/scratch/note.txt");
        assert!(allowed(&write(&brain.to_string_lossy())));
        let other_brain = s
            .home()
            .join(".gemini/antigravity-cli/brain/other-conv/scratch/note.txt");
        assert!(denied(&write(&other_brain.to_string_lossy())).is_some());

        let mcp = agy_hook(
            &s,
            &fix,
            &json!({
                "cwd": folder,
                "conversationId": "conv-1",
                "toolCall": {"name": "call_mcp_tool", "args": {"ServerName": "github", "ToolName": "merge_pull_request"}},
            }),
        );
        assert!(denied(&mcp).is_some());

        let ask = agy_hook(
            &s,
            &fix,
            &json!({"cwd": folder, "conversationId": "conv-1", "toolCall": {"name": "ask_question", "args": {}}}),
        );
        assert!(allowed(&ask));

        let task = agy_hook(
            &s,
            &fix,
            &json!({"cwd": folder, "conversationId": "conv-1", "toolCall": {"name": "manage_task", "args": {"Action": "list"}}}),
        );
        assert!(allowed(&task));
    }

    #[test]
    fn on_agy_a_tool_off_the_list_is_refused() {
        let (s, folder) = world();
        let fix = limits("fix", &folder, &[]);
        let run = agy_hook(
            &s,
            &fix,
            &json!({"cwd": folder, "conversationId": "conv-1", "toolCall": {"name": "schedule", "args": {}}}),
        );
        let why = denied(&run).expect("off-list tool denied");
        assert!(
            why.contains("PR Watch's sessions do not use schedule"),
            "{why}"
        );
    }

    #[test]
    fn on_agy_a_refused_schedule_call_logs_as_info() {
        let (s, folder) = world();
        let review = limits("review", &folder, &[]);
        let run = agy_hook(
            &s,
            &review,
            &json!({"cwd": folder, "conversationId": "conv-1", "toolCall": {"name": "schedule", "args": {}}}),
        );
        assert!(denied(&run).is_some());
        let hint = super::nothing_to_add(&s, "schedule");
        assert!(hint.contains("kept off on purpose"), "{hint}");
    }

    #[test]
    fn on_agy_a_helper_tool_passes_only_for_an_orchestrator_row() {
        let (s, folder) = world();
        let plain = limits("fix", &folder, &[]);
        let orch =
            json!({"kind": "fix", "folders": [folder], "jira_keys": [], "orchestrator": true})
                .to_string();
        for tool in ["invoke_subagent", "enter_plan_mode"] {
            let call = json!({"cwd": folder, "conversationId": "conv-1", "toolCall": {"name": tool, "args": {}}});
            assert!(
                denied(&agy_hook(&s, &plain, &call)).is_some(),
                "{tool} refused on plain"
            );
            assert!(
                allowed(&agy_hook(&s, &orch, &call)),
                "{tool} allowed on orchestrator"
            );
        }
        let exit_plan = json!({"cwd": folder, "conversationId": "conv-1", "toolCall": {"name": "exit_plan_mode", "args": {}}});
        assert!(
            allowed(&agy_hook(&s, &plain, &exit_plan)),
            "exit_plan_mode allowed on plain"
        );
    }

    #[test]
    fn a_guard_that_fails_inside_answers_deny_and_exits_0() {
        let (s, folder) = world();
        let fix = limits("fix", &folder, &[]);
        let bad_stdin = s.prw_with(&[], "not json", &["guard", "--cli", "agy", &fix]);
        assert!(
            denied(&bad_stdin).is_some(),
            "out={} err={}",
            bad_stdin.out,
            bad_stdin.err
        );

        let bad_limits = s.prw_with(&[], "{}", &["guard", "--cli", "agy", "not json"]);
        assert!(
            denied(&bad_limits).is_some(),
            "out={} err={}",
            bad_limits.out,
            bad_limits.err
        );

        let bad_kind = s.prw_with(
            &[],
            "{}",
            &["guard", "--cli", "agy", "{\"kind\": \"nothing\"}"],
        );
        assert!(
            denied(&bad_kind).is_some(),
            "out={} err={}",
            bad_kind.out,
            bad_kind.err
        );
    }

    #[test]
    fn a_lent_pass_on_agy_answers_allow() {
        let (s, folder) = world();
        let fix = limits("fix", &folder, &[]);
        let rebase = "git rebase --onto 1111111 2222222";
        assert!(denied(&agy_run(&s, &fix, &folder, rebase)).is_some());
        let state = prw_types::statedir::StateDir::new(s.state());
        let commands = prw_core::lent::wanted(rebase);
        prw_core::lent::Lent::new(&state)
            .set("orders#1", std::path::Path::new(&folder), &commands)
            .unwrap();
        let run = agy_run(&s, &fix, &folder, rebase);
        assert!(allowed(&run), "out={} err={}", run.out, run.err);
        assert!(
            !run.out.contains("hookSpecificOutput"),
            "agy uses decision allow, not Claude hookSpecificOutput: {}",
            run.out
        );
    }
}

#[test]
fn merge_after_is_a_word_of_a_review_and_of_a_work_session() {
    let (s, folder) = world();
    for kind in ["review", "fix", "conflict", "check", "plan", "build"] {
        let bin = if kind == "review" {
            "pr-watch"
        } else {
            "ticket-workflow"
        };
        let said = format!("{bin} merge-after orders 12 PRJ-9");
        let run = bash(&s, &limits(kind, &folder, &[]), &folder, &said);
        assert_eq!(run.code, 0, "{kind}: {}", run.err);
    }
    assert!(refused(&bash(
        &s,
        &limits("watch", &folder, &[]),
        &folder,
        "ticket-workflow merge-after orders 12 PRJ-9"
    )));
}

fn kind_allows_command(kind: Kind, word: &str, form: &str) -> bool {
    if word == "guard" && form == "words" && prw_guard::parse_kind(kind.word()).is_some() {
        return true;
    }
    prw_guard::spec(kind).words.iter().any(|allowed| {
        allowed.name.as_str() == word && (form.is_empty() || allowed.forms.contains(&form))
    })
}

fn assert_prompt_binary(text: &str, binary: &str, other: &str, label: &str) {
    assert!(
        !crate::common::guardworld::has_bare_prw_command(text),
        "{label} names bare prw:\n{text}"
    );
    assert!(
        text.contains(&format!("{binary} ")),
        "{label} does not name {binary}:\n{text}"
    );
    assert!(
        !text.contains(&format!("{other} ")),
        "{label} names {other}:\n{text}"
    );
}

fn guarded_kinds() -> impl Iterator<Item = Kind> {
    Kind::ALL
        .into_iter()
        .filter(|kind| prw_guard::parse_kind(kind.word()).is_some())
}

#[test]
fn each_kind_hooks_permissions_and_first_prompt_name_its_binary() {
    use prw_core::cli::hooks::Hooks;
    use prw_core::cli::pick::Pick;
    use prw_core::cli::Cli;
    use prw_sessions::judge::{PR_MOVES, STEP_MOVES};
    use prw_sessions::options::{Job, Options};
    use prw_types::statedir::StateDir;
    use prw_types::{PrKey, PrNumber};

    assert_eq!(Kind::Review.binary(), "pr-watch");
    let (s, _) = world();
    let state_dir = StateDir::new(s.state());

    for kind in guarded_kinds() {
        let bin = kind.binary();
        let other = if kind == Kind::Review {
            "ticket-workflow"
        } else {
            "pr-watch"
        };
        assert_eq!(
            bin,
            if kind == Kind::Review {
                "pr-watch"
            } else {
                "ticket-workflow"
            }
        );
        assert_eq!(kind.tool().binary(), bin);

        let kw = prw_guard::KindWords(kind);
        let perms = kw.permissions();
        for rule in &perms {
            assert!(
                rule != "Bash" && !rule.starts_with("Bash("),
                "{kind:?}: unexpected bash permission {rule}"
            );
        }
        for skill in prw_guard::spec(kind).skills {
            let name = prw_guard::KindWords::skill_name(skill, prw_core::cli::Cli::Claude);
            assert!(
                perms.iter().any(|rule| rule == &format!("Skill({name})")),
                "{kind:?}: missing Skill({name}) in permissions: {perms:?}"
            );
        }

        let block = kw.block();
        assert_prompt_binary(&block, bin, other, &format!("KindWords({kind:?})"));

        let hooks_bin = Path::new("/app/bin").join(bin);
        let escaped_bin = serde_json::to_string(&hooks_bin.display().to_string()).unwrap();
        let escaped_bin = escaped_bin.trim_matches('"');
        let claude = Hooks::claude_events(&hooks_bin, "s1", Some("guard")).to_string();
        assert!(claude.contains(escaped_bin), "{claude}");
        assert!(!claude.contains(other), "{kind:?}: {claude}");

        let agy = Hooks::agy_file(&hooks_bin, "s1", Some("guard")).to_string();
        assert!(agy.contains(escaped_bin), "{agy}");
        assert!(!agy.contains(other), "{kind:?}: {agy}");

        let job = Job {
            kind,
            repo: "orders",
            pr: "192",
            ticket: "PRJ-1",
            ..Job::default()
        };
        for cli in Cli::ALL {
            let options = Options::of(&job, &state_dir, "s1", &Pick::plain(cli));
            assert_prompt_binary(
                &options.prompt,
                bin,
                other,
                &format!("Options::of({kind:?}, {cli:?})"),
            );
        }
    }

    assert_eq!(Kind::Chat.binary(), "ticket-workflow");
    let pr = PrKey::new("orders".parse().unwrap(), PrNumber::new(192));
    let private = prw_reviews::PrivateReview::first_words(&pr, "gh.example/acme/orders");
    assert_prompt_binary(&private, "pr-watch", "ticket-workflow", "PrivateReview");
    for (_, line) in PR_MOVES.iter().chain(STEP_MOVES.iter()) {
        assert_prompt_binary(line, "ticket-workflow", "pr-watch", "Judge move");
    }
}

fn walk_md(dir: &Path, into: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(dir).expect("skills dir").flatten() {
        let path = entry.path();
        if path.is_dir() {
            if !path.ends_with("prw-writing-std/references") {
                walk_md(&path, into);
            }
        } else if path.extension().is_some_and(|ext| ext == "md") {
            into.push(path);
        }
    }
}

fn collect_skill_commands(
    root: &Path,
) -> std::collections::BTreeMap<String, std::collections::BTreeSet<(String, String, String)>> {
    let mut files = Vec::new();
    walk_md(root, &mut files);
    files.sort();
    let mut by_skill: std::collections::BTreeMap<
        String,
        std::collections::BTreeSet<(String, String, String)>,
    > = std::collections::BTreeMap::new();
    for path in &files {
        let text = fs::read_to_string(path).unwrap();
        assert!(
            !crate::common::guardworld::has_bare_prw_command(&text),
            "{} still names a bare `prw` command",
            path.display()
        );
        let skill = path
            .strip_prefix(root)
            .unwrap()
            .components()
            .next()
            .unwrap()
            .as_os_str()
            .to_string_lossy()
            .into_owned();
        by_skill
            .entry(skill)
            .or_default()
            .extend(crate::common::guardworld::code_commands(&text));
    }
    by_skill
}

#[test]
fn every_skill_command_is_allowed_for_a_kind_that_loads_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills-prw");
    let by_skill = collect_skill_commands(&root);

    let mut shared = std::collections::BTreeMap::<&str, Vec<Kind>>::new();
    for kind in guarded_kinds() {
        for skill in prw_guard::spec(kind).skills {
            shared.entry(skill).or_default().push(kind);
        }
    }

    let pr_watch = testkit::sibling_bin(Path::new(PRW), "pr-watch", "pr-watch");
    let review_sandbox = Sandbox::new(pr_watch.to_str().unwrap());
    let delivery_sandbox = Sandbox::new(PRW);

    for skill in [
        "prw-pr-review",
        "prw-pr-fix",
        "prw-pr-conflict",
        "prw-pr-check",
        "prw-pr-implement",
        "prw-local-work",
        "prw-session-watch",
    ] {
        let kinds = shared.get(skill).expect(skill);
        let cmds = by_skill.get(skill).expect(skill);
        assert!(
            !cmds.is_empty() || skill == "prw-pr-conflict",
            "{skill} has no CLI commands"
        );
        for (bin, word, form) in cmds {
            assert!(
                kinds
                    .iter()
                    .any(|kind| kind.binary() == bin && kind_allows_command(*kind, word, form)),
                "{skill} names `{bin} {word} {form}`, refused for {kinds:?}"
            );
        }
    }

    for skill in ["prw-check-reference", "prw-writing-std"] {
        let kinds = shared.get(skill).expect(skill);
        let cmds = by_skill.get(skill).expect(skill);
        assert!(!cmds.is_empty(), "{skill} has no CLI commands");
        for kind in kinds {
            for (bin, word, form) in cmds.iter().filter(|(bin, _, _)| bin == kind.binary()) {
                assert!(
                    kind_allows_command(*kind, word, form),
                    "{skill} names `{bin} {word} {form}`, refused for {kind:?}"
                );
            }
        }
    }

    for (bin, word, form) in by_skill.get("prw-jira-ticket").expect("prw-jira-ticket") {
        if bin == "pr-watch" {
            assert!(
                kind_allows_command(Kind::Review, word, form),
                "prw-jira-ticket names `pr-watch {word} {form}`, refused for Review"
            );
        } else {
            assert_eq!(bin, "ticket-workflow");
            assert_eq!(delivery_sandbox.prw(&[word, "--help"]).code, 0, "{word}");
        }
    }

    for skill in [
        "prw-ticket-workflow",
        "prw-write-ticket",
        "prw-chat-widgets",
    ] {
        let cmds = by_skill.get(skill).expect(skill);
        assert!(!cmds.is_empty(), "{skill} has no CLI commands");
        for (bin, word, _) in cmds {
            assert_eq!(bin, "ticket-workflow", "{skill} must use ticket-workflow");
            assert_eq!(delivery_sandbox.prw(&[word, "--help"]).code, 0, "{word}");
        }
    }

    assert_eq!(review_sandbox.prw(&["review", "--help"]).code, 0);
}

#[test]
fn two_concurrent_hook_processes_refusing_at_once_lose_no_week_count() {
    let (s, folder) = world();
    assert_eq!(s.prw(&["errors", "--json"]).code, 0);
    let review = limits("review", &folder, &[]);
    let call =
        json!({"tool_name": "Bash", "tool_input": {"command": "yq ."}, "cwd": folder}).to_string();
    std::thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| {
                for _ in 0..5 {
                    let out = s.prw_with(
                        &[("PRW_NOW", "2026-12-16T12:00:00Z")],
                        &call,
                        &["guard", &review],
                    );
                    assert!(refused(&out), "{}", out.err);
                }
            });
        }
    });
    let listed = s.prw(&["errors", "--json"]).json();
    let week = listed["errors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["message"].as_str() == Some("Steps the guard refused, week of 2026-12-14"))
        .expect("week record");
    assert_eq!(week["severity"], "info");
    assert_eq!(week["count"], 10);
    let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
    let raw: String = prw_store::keep::Keep::on(&db)
        .serve_get("guard-week:2026-12-14")
        .unwrap()
        .unwrap();
    let stats: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(stats["total"], 10);
    assert_eq!(stats["missing"]["yq"], 10);
}

struct DocSource {
    skill: String,
    rel_dir: std::path::PathBuf,
    text: String,
}

fn collect_skill_docs(root: &Path, skill: &str) -> Vec<DocSource> {
    let base = root.join(skill);
    let mut docs = Vec::new();
    let skill_md = base.join("SKILL.md");
    if let Ok(text) = fs::read_to_string(&skill_md) {
        docs.push(DocSource {
            skill: skill.to_string(),
            rel_dir: std::path::PathBuf::new(),
            text,
        });
    }
    let refs_dir = base.join("references");
    if refs_dir.is_dir() {
        collect_md_tree(
            &refs_dir,
            &std::path::PathBuf::from("references"),
            skill,
            &mut docs,
        );
    }
    docs
}

fn collect_md_tree(dir: &Path, rel: &Path, skill: &str, docs: &mut Vec<DocSource>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let next_rel = rel.join(&name);
        if path.is_dir() {
            collect_md_tree(&path, &next_rel, skill, docs);
        } else if path.extension().and_then(|e| e.to_str()) == Some("md") {
            if let Ok(text) = fs::read_to_string(&path) {
                docs.push(DocSource {
                    skill: skill.to_string(),
                    rel_dir: rel.to_path_buf(),
                    text,
                });
            }
        }
    }
}

fn clean_path_token(raw: &str) -> &str {
    raw.trim_start_matches(['`', '\'', '"', ',', ';', '('])
        .trim_end_matches(['`', '\'', '"', ',', ';', ')', '.', ':'])
}

fn normalize_dots(path: &Path) -> Option<std::path::PathBuf> {
    let mut out = std::path::PathBuf::new();
    for comp in path.components() {
        match comp {
            std::path::Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            std::path::Component::CurDir => {}
            other => out.push(other),
        }
    }
    Some(out)
}

fn push_skill_roots(
    skill: &str,
    sub: &str,
    home: &Path,
    state: &prw_types::statedir::StateDir,
    targets: &mut Vec<std::path::PathBuf>,
) {
    if prw_types::paths::SESSION_ONLY.contains(&skill) {
        targets.push(state.session_skills().join("skills").join(skill).join(sub));
        targets.push(state.join("skills").join(skill).join(sub));
    } else {
        targets.push(home.join(".claude/skills").join(skill).join(sub));
        targets.push(state.join("skills").join(skill).join(sub));
    }
}

fn extract_readable_paths(
    doc: &DocSource,
    skills_root: &Path,
    home: &Path,
    state: &prw_types::statedir::StateDir,
) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for line in doc.text.lines() {
        let mut search_from = 0usize;
        while let Some(pos) = line[search_from..].find('`') {
            let start = search_from + pos + 1;
            let Some(end_rel) = line[start..].find('`') else {
                break;
            };
            let span = &line[start..start + end_rel];
            let before = &line[..search_from + pos];
            search_from = start + end_rel + 1;
            let negated = before.ends_with("(not ") || before.ends_with("not ");
            if negated {
                continue;
            }
            let tok = clean_path_token(span);
            if tok.contains('*') || tok.contains('<') || tok.contains('{') || tok.contains("...") {
                continue;
            }
            if tok == "TEAM.md" && doc.skill.is_empty() {
                out.push(home.join(".claude/skills/ticket-workflow/TEAM.md"));
            } else if let Some(rest) = tok.strip_prefix("~/.claude/skills/") {
                out.push(home.join(".claude/skills").join(rest));
            } else if let Some(rest) = tok.strip_prefix("~/.pr-watch/skills/") {
                out.push(state.join("skills").join(rest));
            } else if let Some(rest) = tok.strip_prefix("~/.pr-watch/session-skills/") {
                out.push(state.session_skills().join(rest));
            } else if let Some(rest) = tok.strip_prefix("~/.pr-watch/tickets/") {
                out.push(state.tickets().join(rest));
            } else if let Some(rest) = tok.strip_prefix("~/") {
                let package_cache = rest.starts_with(".m2")
                    || rest.starts_with(".nuget")
                    || rest.starts_with(".gradle")
                    || rest.starts_with(".cargo")
                    || rest.starts_with("go/pkg/mod");
                let forbidden_or_example = rest.starts_with(".pr-watch/checkouts")
                    || rest.starts_with(".config/")
                    || rest.starts_with(".claude/projects")
                    || rest == "Workspace";
                if !package_cache && !forbidden_or_example {
                    out.push(home.join(rest));
                }
            } else if !doc.skill.is_empty() && tok.starts_with("references/") {
                push_skill_roots(&doc.skill, tok, home, state, &mut out);
            } else if !doc.skill.is_empty() && tok.starts_with("../") {
                let candidate = Path::new(&doc.skill).join(&doc.rel_dir).join(tok);
                if let Some(norm) = normalize_dots(&candidate) {
                    let mut comps = norm.components();
                    if let Some(std::path::Component::Normal(target_skill)) = comps.next() {
                        let rest: std::path::PathBuf = comps.collect();
                        let s_name = target_skill.to_string_lossy();
                        let r_str = rest.to_string_lossy();
                        if doc.rel_dir.as_os_str().is_empty()
                            || s_name.as_ref() != doc.skill
                            || skills_root.join(&norm).exists()
                        {
                            push_skill_roots(&s_name, &r_str, home, state, &mut out);
                        } else {
                            let from_root = Path::new(&doc.skill).join(tok);
                            if let Some(sibling) = normalize_dots(&from_root) {
                                let mut s_comps = sibling.components();
                                if let Some(std::path::Component::Normal(sib_skill)) =
                                    s_comps.next()
                                {
                                    let sib_rest: std::path::PathBuf = s_comps.collect();
                                    push_skill_roots(
                                        &sib_skill.to_string_lossy(),
                                        &sib_rest.to_string_lossy(),
                                        home,
                                        state,
                                        &mut out,
                                    );
                                }
                            } else {
                                push_skill_roots(&doc.skill, &r_str, home, state, &mut out);
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

fn test_outside_root() -> &'static str {
    if cfg!(windows) {
        "C:/prw-test-read-check"
    } else {
        "/var/prw-test-read-check"
    }
}

fn find_unreadable_paths(
    kind: Kind,
    s: &Sandbox,
    skills_root: &Path,
    extra_docs: &[DocSource],
) -> Vec<String> {
    use prw_adapters::notify::HostNotifier;
    use prw_adapters::programs::HostPrograms;
    use prw_adapters::provider::HostProvider;
    use prw_adapters::session::sessionhost::SessionHost;
    use prw_guard::{Frame, KindWords};
    use prw_sessions::launch::Launcher;
    use prw_types::statedir::StateDir;
    use std::collections::BTreeSet;

    let root = test_outside_root();
    let test_home = std::path::PathBuf::from(format!("{root}/home"));
    let state_dir = StateDir::new(format!("{root}/state"));
    let folder = format!("{root}/work");
    let tickets_root = format!("{root}/tickets");
    let sessions = SessionHost::new(&state_dir);
    let launcher = Launcher::of(
        &state_dir,
        &sessions,
        &HostPrograms,
        &HostProvider,
        &HostNotifier,
    );
    let on_ticket = kind.on_ticket() && matches!(kind, Kind::Plan | Kind::Build | Kind::Local);
    let mut read = launcher.read_folders(kind, on_ticket);
    let mut folders = vec![folder.clone()];
    let ticket_work = state_dir.tickets().join("PRJ-1");
    if on_ticket {
        folders.push(ticket_work.display().to_string());
    } else if matches!(kind, Kind::Fix) {
        read.push(ticket_work.display().to_string());
    }
    let lim = json!({
        "kind": kind.word(),
        "folders": folders,
        "read": read,
        "jira_keys": ["PRJ-1"],
        "tickets_dir": if matches!(kind, Kind::Review) {
            tickets_root
        } else {
            String::new()
        },
        "prw": kind.binary(),
    })
    .to_string();

    let mut docs = Vec::new();
    for skill in prw_guard::spec(kind).skills {
        docs.extend(collect_skill_docs(skills_root, skill));
    }
    if let Some(frame) = Frame::of_kind(kind) {
        docs.push(DocSource {
            skill: String::new(),
            rel_dir: std::path::PathBuf::new(),
            text: frame.text_in(&state_dir),
        });
    }
    docs.push(DocSource {
        skill: String::new(),
        rel_dir: std::path::PathBuf::new(),
        text: KindWords(kind).block(),
    });
    docs.extend(extra_docs.iter().map(|d| DocSource {
        skill: d.skill.clone(),
        rel_dir: d.rel_dir.clone(),
        text: d.text.clone(),
    }));

    let mut unique = BTreeSet::new();
    for doc in &docs {
        for path in extract_readable_paths(doc, skills_root, &test_home, &state_dir) {
            unique.insert(prw_types::hostpath::HostPath::to_slashes(
                &path.to_string_lossy(),
            ));
        }
    }

    let home_str = test_home.to_string_lossy().into_owned();
    let mut failures = Vec::new();
    for p_str in unique {
        let call = json!({
            "tool_name": "Read",
            "tool_input": {"file_path": p_str},
            "cwd": folder,
        })
        .to_string();
        let out = s.prw_with(
            &[("HOME", &home_str), ("USERPROFILE", &home_str)],
            &call,
            &["guard", &lim],
        );
        if refused(&out) {
            failures.push(format!("{} {}: {}", kind.word(), p_str, out.err.trim()));
        }
    }
    failures
}

#[test]
fn read_folders_cover_every_path_each_kind_is_told_to_read() {
    let skills_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills-prw");
    let review_bin = testkit::sibling_bin(Path::new(PRW), "pr-watch", "pr-watch");
    for kind in guarded_kinds() {
        let s = if kind == Kind::Review {
            Sandbox::new(review_bin.to_str().unwrap())
        } else {
            Sandbox::new(PRW)
        };
        let failures = find_unreadable_paths(kind, &s, &skills_root, &[]);
        assert!(
            failures.is_empty(),
            "read-folder gaps for {}:\n{}",
            kind.word(),
            failures.join("\n")
        );
    }
}

#[test]
fn planted_skill_path_outside_read_folders_fails_read_check() {
    let skills_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills-prw");
    let review_bin = testkit::sibling_bin(Path::new(PRW), "pr-watch", "pr-watch");
    let s = Sandbox::new(review_bin.to_str().unwrap());
    let planted = vec![DocSource {
        skill: "prw-pr-review".into(),
        rel_dir: std::path::PathBuf::new(),
        text: "Read `~/.claude/skills/unlisted-skill/secret.md` and `../unlisted-skill/SKILL.md`."
            .into(),
    }];
    let failures = find_unreadable_paths(Kind::Review, &s, &skills_root, &planted);
    assert!(
        failures
            .iter()
            .any(|f| f.contains("unlisted-skill/secret.md")),
        "missing expected failure on explicit unlisted path: {failures:#?}"
    );
    assert!(
        failures
            .iter()
            .any(|f| f.contains("unlisted-skill/SKILL.md")),
        "missing expected failure on relative unlisted path: {failures:#?}"
    );
}
