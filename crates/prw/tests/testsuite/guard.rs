//! Sessions in prw, part 2 end to end: `prw guard <limits>` is the PreToolUse hook of a session (the tool call's JSON on
//! stdin; exit 2 and one line on stderr refuse it), the kind's word table gives the first prompt's block and the
//! permission rules, and a heavy build waits while the computer is loaded (`prw mac-waits`).
use std::fs;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use testkit::Sandbox;

use crate::common::guardworld::{bash, hook, limits, refused, world, KINDS};
use crate::common::PRW;

fn words(s: &Sandbox, kind: &str) -> Value {
    s.prw(&["guard", "words", kind, "--json"]).json()
}

#[test]
fn a_session_may_list_its_own_words_and_run_no_other_guard_call() {
    let (s, folder) = world();
    for kind in KINDS {
        let own = limits(kind, &folder, &[]);
        for call in [
            format!("prw guard words {kind}"),
            format!("prw guard words {kind} --json"),
        ] {
            let said = bash(&s, &own, &folder, &call);
            assert_eq!(said.code, 0, "{kind}: {call}: {}", said.err);
        }
        for call in [
            format!("prw guard {own}"),
            "prw guard words nothing".to_string(),
            "prw guard".to_string(),
        ] {
            assert!(refused(&bash(&s, &own, &folder, &call)), "{kind}: {call}");
        }
    }
    let review = limits("review", &folder, &[]);
    assert!(refused(&bash(&s, &review, &folder, "prw guard words fix")));
}

#[test]
fn the_guard_keeps_a_session_inside_its_kind() {
    let (s, folder) = world();
    let fix = limits("fix", &folder, &[]);
    let review = limits("review", &folder, &[]);
    let chat = limits("chat", &folder, &[]);

    // git: PR Watch pushes, a session reads
    let push = bash(&s, &fix, &folder, "git push origin HEAD");
    assert!(refused(&push), "{}", push.err);
    assert!(push.err.contains("prw fixes-staged"), "{}", push.err);
    assert_eq!(bash(&s, &fix, &folder, "git diff HEAD").code, 0);
    assert_eq!(bash(&s, &fix, &folder, "git add a.txt").code, 0);
    assert!(refused(&bash(&s, &review, &folder, "git add a.txt")));
    assert!(refused(&bash(&s, &fix, &folder, "git commit -m x")));
    assert!(refused(&bash(&s, &fix, &folder, "git -C /etc status")));
    assert!(refused(&bash(&s, &fix, &folder, "git diff --output=x")));

    // prw: only the words of the kind's table
    assert_eq!(bash(&s, &fix, &folder, "prw fixes-staged").code, 0);
    assert!(refused(&bash(&s, &review, &folder, "prw fixes-staged")));
    assert!(refused(&bash(&s, &fix, &folder, "prw serve")));
    assert!(refused(&bash(
        &s,
        &fix,
        &folder,
        "prw fixes-staged --state-dir /x"
    )));
    assert_eq!(bash(&s, &chat, &folder, "prw read pr orders 12").code, 0);
    assert!(refused(&bash(
        &s,
        &chat,
        &folder,
        "prw read nothing orders 12"
    )));

    // one plain command per call
    for command in [
        "cat a | grep b",
        "ls && ls",
        "ls; ls",
        "echo $(ls)",
        "echo `ls`",
        "ls > out",
    ] {
        assert!(refused(&bash(&s, &fix, &folder, command)), "{command}");
    }

    // gh: reads only
    assert_eq!(bash(&s, &fix, &folder, "gh pr view 12").code, 0);
    assert!(refused(&bash(&s, &fix, &folder, "gh pr merge 12")));
    // no kind edits a PR: PR Watch does, on `prw pr-edit`
    for kind in [
        "review", "fix", "conflict", "check", "plan", "build", "chat", "watch",
    ] {
        let edit = bash(
            &s,
            &limits(kind, &folder, &[]),
            &folder,
            "gh pr edit 12 --title x",
        );
        assert!(refused(&edit), "{kind}");
        assert!(edit.err.contains("prw pr-edit"), "{kind}: {}", edit.err);
    }
    assert!(refused(&bash(
        &s,
        &fix,
        &folder,
        "gh api -X POST repos/o/r/merges"
    )));

    // files: only inside the folders
    let inside = format!("{folder}/a.txt");
    let read = |path: &str| {
        hook(
            &s,
            &fix,
            json!({"tool_name": "Read", "tool_input": {"file_path": path}, "cwd": folder}),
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
            json!({"tool_name": "Write", "tool_input": {"file_path": path}, "cwd": folder}),
        )
    };
    assert_eq!(write(&format!("{folder}/new.txt")).code, 0);
    assert!(refused(&write("/etc/hosts")));
    assert!(refused(&bash(&s, &fix, &folder, "cat /etc/hosts")));

    // a merge or a Jira write through a tool
    let merge = hook(
        &s,
        &fix,
        json!({"tool_name": "mcp__github__merge_pull_request", "tool_input": {}}),
    );
    assert!(refused(&merge));

    // a call it cannot read is refused
    assert!(refused(&s.prw_with(&[], "not json", &["guard", &fix])));
    assert!(refused(&s.prw_with(
        &[],
        "{}",
        &["guard", "{\"kind\": \"nothing\"}"]
    )));
}

#[test]
fn a_session_writes_to_jira_only_on_its_ticket_family() {
    let (s, folder) = world();
    let plan = limits("plan", &folder, &["API-1", "API-2"]);
    assert_eq!(
        bash(&s, &plan, &folder, "prw jira comment API-1 note.md").code,
        0
    );
    assert_eq!(
        bash(&s, &plan, &folder, "prw jira transition API-2 31").code,
        0
    );
    assert!(refused(&bash(
        &s,
        &plan,
        &folder,
        "prw jira comment API-9 note.md"
    )));
    assert!(refused(&bash(
        &s,
        &plan,
        &folder,
        "prw jira create body.md"
    )));
    assert!(refused(&bash(
        &s,
        &plan,
        &folder,
        "prw jira description API-1 put b.md"
    )));
    let fix = limits("fix", &folder, &["API-1"]);
    assert!(refused(&bash(
        &s,
        &fix,
        &folder,
        "prw jira comment API-1 note.md"
    )));
    let jira = hook(
        &s,
        &fix,
        json!({"tool_name": "mcp__atlassian__createJiraIssue", "tool_input": {}}),
    );
    assert!(refused(&jira));
}

/// `prw <word> --help` writes nothing: prw answers it before any action, so the guard asks for no Jira key.
#[test]
fn a_session_may_ask_any_of_its_words_for_help() {
    let (s, folder) = world();
    let build = limits("build", &folder, &["API-1", "API-2"]);
    for call in [
        "prw jira qa --help",
        "prw jira comment --help",
        "prw jira transition --help",
    ] {
        let said = bash(&s, &build, &folder, call);
        assert_eq!(said.code, 0, "{call}: {}", said.err);
    }
    assert_eq!(refusal_records(&s), 0, "a help call leaves no record");

    for call in [
        "prw jira qa qa.md",
        "prw jira qa API-9 qa.md",
        // after `--` it is a path, not the flag: prw would post
        "prw jira comment API-9 note.md -- --help",
        "prw nonsense --help",
    ] {
        let said = bash(&s, &build, &folder, call);
        assert!(refused(&said), "{call}: {}", said.err);
    }
}

#[test]
fn a_jira_refusal_names_each_key_once_the_ticket_first() {
    let (s, folder) = world();
    let keys = s.home().join("build.keys");
    fs::write(&keys, "API-2\nSBK-1\nSBK-3\n").expect("the keys file");
    let build = json!({
        "kind": "build", "folders": [folder], "jira_keys": ["API-1"], "keys_file": keys,
    })
    .to_string();
    let said = bash(&s, &build, &folder, "prw jira qa API-9 qa.md");
    assert!(refused(&said), "{}", said.err);
    assert!(
        said.err
            .contains("only on API-1, API-2, API-3, not on API-9"),
        "{}",
        said.err
    );
}

/// A form the guard allows after `prw read` that prw does not answer is a refusal nobody can see until a pass hits it.
#[test]
fn every_read_form_a_kind_may_run_is_one_prw_read_answers() {
    let (s, _) = world();
    let usage = s.prw(&["read", "no-such-form"]).err;
    let answered: Vec<&str> = usage
        .split_once("prw read")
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
                    "{kind}: prw read {form} is allowed but prw does not answer it: {usage}"
                );
            }
        }
    }
}

/// Claude Code names a skill of the session-only plugin `prw:<name>`; a bare `Skill(prw-pr-fix)` rule does not match it,
/// and a session in don't-ask mode is refused (2026-11-08). A skill of the user's own keeps its name.
#[test]
fn a_session_only_skill_is_allowed_by_its_plugin_name() {
    let (s, _) = world();
    for (kind, skill) in [
        ("fix", "prw-pr-fix"),
        ("conflict", "prw-pr-conflict"),
        ("check", "prw-pr-check"),
        ("plan", "prw-pr-implement"),
        ("build", "prw-pr-implement"),
    ] {
        let table = words(&s, kind);
        let rules = table["permissions"].to_string();
        assert!(
            rules.contains(&format!("Skill(prw:{skill})")),
            "{kind}: {rules}"
        );
        assert!(
            !rules.contains(&format!("Skill({skill})")),
            "{kind}: {rules}"
        );
        assert!(rules.contains("Skill(prw-writing-std)"), "{kind}: {rules}");
    }
}

/// A shipped skill is `prw-<name>`; the plain name is your own small skill that loads it, so a session may call both.
/// The session-only ones have no small skill: only their plugin name is allowed.
#[test]
fn a_shipped_skill_is_allowed_by_its_prw_name_and_by_your_small_skill_of_the_plain_name() {
    let (s, _) = world();
    let review = words(&s, "review")["skills"].to_string();
    for name in ["prw-pr-review", "pr-review"] {
        assert!(review.contains(&format!("\"{name}\"")), "{review}");
    }
    let fix = words(&s, "fix");
    let skills = fix["skills"].to_string();
    assert!(skills.contains("\"prw:prw-pr-fix\""), "{skills}");
    assert!(!skills.contains("\"pr-fix\"") && !skills.contains("\"prw-pr-fix\""));
    let rules = fix["permissions"].to_string();
    assert!(
        rules.contains("Skill(tests)") && rules.contains("Skill(prw-tests)"),
        "{rules}"
    );
}

#[test]
fn the_word_block_lists_exactly_the_kinds_table() {
    let (s, _) = world();
    for kind in KINDS {
        let table = words(&s, kind);
        let names: Vec<String> = table["words"]
            .as_array()
            .expect("words")
            .iter()
            .flat_map(|word| {
                let name = word["name"].as_str().unwrap().to_string();
                let forms = word["forms"].as_array().unwrap();
                if forms.is_empty() {
                    vec![format!("prw {name}")]
                } else {
                    forms
                        .iter()
                        .map(|form| match form.as_str().unwrap() {
                            "" => format!("prw {name}"),
                            form => format!("prw {name} {form}"),
                        })
                        .collect()
                }
            })
            .collect();
        assert!(!names.is_empty(), "{kind} has no words");
        let block = table["block"].as_str().expect("a block");
        let listed: Vec<&str> = block
            .lines()
            .filter_map(|line| line.strip_prefix("- `"))
            .filter_map(|line| line.split_once('`').map(|(command, _)| command))
            .collect();
        let mut asked: Vec<&str> = names.iter().map(String::as_str).collect();
        asked.sort_unstable();
        let mut seen = listed.clone();
        seen.sort_unstable();
        assert_eq!(asked, seen, "{kind}");
        assert!(
            block
                .trim_end()
                .ends_with("one plain command per call, no pipe, && or $(…)."),
            "{kind}: {block}"
        );
        for skill in table["skills"].as_array().unwrap() {
            let rule = format!("Skill({})", skill.as_str().unwrap());
            assert!(
                table["permissions"].to_string().contains(&rule),
                "{kind}: {rule}"
            );
        }
        for name in &names {
            let rule = format!("Bash({name}");
            assert!(
                table["permissions"].to_string().contains(&rule),
                "{kind}: {rule}"
            );
        }
    }
    for kind in KINDS {
        let rules = words(&s, kind)["permissions"].to_string();
        assert!(
            rules.contains("Bash(pgrep:*)") && rules.contains("Bash(bash -n:*)"),
            "{kind}"
        );
    }
    assert!(words(&s, "build")["permissions"]
        .to_string()
        .contains("Bash(git update-index:*)"));
    let fix = words(&s, "fix")["block"].to_string();
    let review = words(&s, "review")["block"].to_string();
    assert!(fix.contains("prw fixes-staged") && !review.contains("prw fixes-staged"));
    assert!(s.prw(&["guard", "words", "nothing"]).code != 0);
}

#[test]
fn a_heavy_build_waits_while_the_computer_is_loaded() {
    let (s, folder) = world();
    let fix = limits("fix", &folder, &[]);
    let call = json!({"tool_name": "Bash", "tool_input": {"command": "cargo test"}, "cwd": folder});

    // not loaded: no wait, no mark
    let quick = s.prw_with(&[("PRW_LOAD", "0.1")], &call.to_string(), &["guard", &fix]);
    assert_eq!(quick.code, 0);
    assert!(s.prw(&["mac-waits", "--json"]).json()["waits"]
        .as_array()
        .unwrap()
        .is_empty());

    // loaded: it waits, leaves a mark, and goes on at the limit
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
    assert!(s.prw(&["mac-waits", "--json"]).json()["waits"]
        .as_array()
        .unwrap()
        .is_empty());

    // a command that is no build does not wait: it ends by itself, well inside a cap (the load is 9999, the limit 600 s)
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
        // TMPDIR elsewhere: the sandbox's home is in the temp folder, which every session may write in
        let call = json!({"tool_name": "Write", "tool_input": {"file_path": path}, "cwd": folder});
        s.prw_with(
            &[("TMPDIR", "/var/empty")],
            &call.to_string(),
            &["guard", &limits(kind)],
        )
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
        // TMPDIR elsewhere: the sandbox's home is in the temp folder, which every session may write in
        let call = json!({"tool_name": "Edit", "tool_input": {"file_path": path}, "cwd": folder});
        s.prw_with(
            &[("TMPDIR", "/var/empty")],
            &call.to_string(),
            &["guard", &limits],
        )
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
            // TMPDIR elsewhere: the sandbox's home is in the temp folder, which every session may use
            let call = json!({"tool_name": tool, "tool_input": {"file_path": path},
                "cwd": folder, "session_id": "s1"});
            s.prw_with(
                &[("TMPDIR", "/var/empty")],
                &call.to_string(),
                &["guard", &limits],
            )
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
    let pad = |session: &str| format!("/tmp/claude-1000/-proj/{session}/scratchpad/body.md");
    for kind in KINDS {
        let limits = limits(kind, &folder, &[]);
        let run = |path: &str| {
            let call = json!({"tool_name": "Write", "tool_input": {"file_path": path},
                "cwd": folder, "session_id": "s1"});
            s.prw_with(
                &[("TMPDIR", "/var/empty")],
                &call.to_string(),
                &["guard", &limits],
            )
        };
        assert_eq!(run(&pad("s1")).code, 0, "{kind}");
        assert!(refused(&run(&pad("s2"))), "{kind}");
        assert!(
            refused(&run("/tmp/claude-1000/-proj/s1/other/body.md")),
            "{kind}"
        );
    }
}

#[test]
fn a_session_reads_its_own_scratchpad_and_not_a_siblings() {
    let (s, folder) = world();
    let pad = |session: &str| format!("/tmp/claude-1000/-proj/{session}/scratchpad/fixture.sql");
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
            s.prw_with(
                &[("TMPDIR", "/var/empty")],
                &call.to_string(),
                &["guard", &limits],
            )
        };
        for tool in ["Read", "Bash"] {
            assert_eq!(run(tool, &pad("s1")).code, 0, "{kind} {tool}");
            assert!(refused(&run(tool, &pad("s2"))), "{kind} {tool}");
        }
    }
}

#[test]
fn a_plan_and_a_build_session_may_ask_a_round_with_its_flags() {
    let (s, folder) = world();
    let command = "prw ask API-1 \"Which flag?\" --recommended \"A nullable one\" --why \"Orders may have none\" \"Where is it stored?\"";
    for kind in ["plan", "build"] {
        let run = bash(&s, &limits(kind, &folder, &["API-1"]), &folder, command);
        assert_eq!(run.code, 0, "{kind}: {}", run.err);
    }
}

#[test]
fn prw_own_is_a_word_of_the_plan_and_build_kinds_only() {
    let (s, folder) = world();
    for kind in KINDS {
        let run = bash(
            &s,
            &limits(kind, &folder, &[]),
            &folder,
            "prw own API-1 \"why\"",
        );
        if kind == "plan" || kind == "build" {
            assert_eq!(run.code, 0, "{kind}: {}", run.err);
        } else {
            assert!(refused(&run), "{kind}: {}", run.err);
        }
    }
}

#[test]
fn a_review_may_search_the_tickets_folder_and_read_a_repo_it_watches() {
    let (s, folder) = world();
    fs::create_dir_all(s.home().join("t/X")).expect("a ticket folder");
    fs::create_dir_all(s.home().join("t-beside")).expect("a folder beside it");
    let limits = json!({"kind": "review", "folders": [folder], "tickets_dir": "~/t"}).to_string();
    // TMPDIR elsewhere: the sandbox's home is in the temp folder, which every session may use
    let run = |command: &str| {
        let call = json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": folder});
        s.prw_with(
            &[("TMPDIR", "/var/empty")],
            &call.to_string(),
            &["guard", &limits],
        )
    };
    for command in [
        "grep -rn x ~/t",
        "rg x ~/t/X",
        "find ~/t -name WORK.md",
        "gh repo view owner/repo",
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
        s.prw_with(
            &[("TMPDIR", "/var/empty")],
            &call.to_string(),
            &["guard", &limits],
        )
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
        s.prw_with(
            &[("TMPDIR", "/var/empty")],
            &call.to_string(),
            &["guard", &limits],
        )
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
fn a_build_session_makes_a_script_executable_in_its_folder_and_nothing_else() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);
    let run = |command: &str| bash(&s, &build, &folder, command);
    assert_eq!(run("git update-index --chmod=+x a.txt").code, 0);
    assert_eq!(
        run(&format!("git -C {folder} update-index --chmod=+x a.txt")).code,
        0
    );
    for command in [
        "git update-index --chmod=-x a.txt",
        "git update-index --cacheinfo 100755,abc,a.txt",
        "git update-index --index-info",
        "git update-index --assume-unchanged a.txt",
        "git update-index --add a.txt",
        "git update-index a.txt",
        "git update-index --chmod=+x",
        "git update-index --chmod=+x ../x.sh",
        "git update-index --chmod=+x /etc/hosts",
        "git -C /etc update-index --chmod=+x a.txt",
    ] {
        assert!(refused(&run(command)), "{command}");
    }
    let review = limits("review", &folder, &[]);
    assert!(refused(&bash(
        &s,
        &review,
        &folder,
        "git update-index --chmod=+x a.txt"
    )));
}

#[test]
fn a_session_may_list_processes_with_pgrep_f_l_a_only() {
    let (s, folder) = world();
    for kind in ["build", "review"] {
        let limits = limits(kind, &folder, &[]);
        let run = |command: &str| bash(&s, &limits, &folder, command);
        for command in [
            "pgrep -f plexus.classworlds.launcher.Launcher",
            "pgrep -fl x",
            "pgrep -fla x",
            "pgrep -f -l x",
        ] {
            assert_eq!(run(command).code, 0, "{kind}: {command}");
        }
        for command in [
            "pgrep",
            "pgrep -fl",
            "pgrep -u me x",
            "pgrep -x x",
            "pgrep -n x",
            "pgrep -P 1 x",
            "pgrep -9 x",
            "pgrep -fl x y",
            "pgrep -fl x | xargs kill",
            "while pgrep x; do sleep 1; done",
        ] {
            assert!(refused(&run(command)), "{kind}: {command}");
        }
    }
}

#[test]
fn a_session_checks_a_scripts_syntax_with_bash_n_in_its_folder() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);
    let run = |command: &str| bash(&s, &build, &folder, command);
    assert_eq!(run("bash -n a.txt").code, 0);
    assert_eq!(run(&format!("bash -n {folder}/a.txt")).code, 0);
    for command in [
        "bash a.txt",
        "bash -c ls",
        "bash -x a.txt",
        "bash -n",
        "bash -n a.txt b.txt",
        "bash -n ../x.sh",
        "bash -n /etc/profile",
        "bash",
    ] {
        assert!(refused(&run(command)), "{command}");
    }
}

/// The names on a kind's skills list, as its session calls them, without the plugin's prefix.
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
    // the launch opens the folder of each skill the kind lists
    let read: Vec<String> = listed_skills(&s, "review")
        .iter()
        .map(|skill| format!("~/.claude/skills/{skill}"))
        .collect();
    let limits = json!({"kind": "review", "folders": [folder], "read": read}).to_string();
    let run = |tool: &str, file: &str| {
        let path = format!("{}/{file}", skills.display());
        let call = json!({"tool_name": tool, "tool_input": {"file_path": path}, "cwd": folder});
        s.prw_with(
            &[("TMPDIR", "/var/empty")],
            &call.to_string(),
            &["guard", &limits],
        )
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

/// The markdown files of a shipped skill, its step files too.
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

/// A skill a kind's own skill names for a step that kind never reaches: a plan session shares prw-pr-implement with
/// the build session and stops before its Test step.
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
        // a kind's own skill is the first on its list; the shared ones also speak to other kinds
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

fn refusal_records(s: &Sandbox) -> usize {
    let listed = s.prw(&["errors", "--json"]).json();
    listed["errors"].as_array().map_or(0, Vec::len)
}

#[test]
fn a_fix_sessions_old_word_passes_the_guard_so_prw_names_the_new_one() {
    let (s, folder) = world();
    let fix = limits("fix", &folder, &[]);
    let review = limits("review", &folder, &[]);
    const NEW: &str = "use prw settled <id> <outcome>: fixed, no-code, no-change or not-mine";

    for (old, rest, says) in [
        (
            "comment",
            r#"t1 fixed "Guard added" --reply "Fixed in the next push""#,
            format!("{NEW}, or prw your-call <id> <why>"),
        ),
        ("change-done", r#"h1 "done""#, NEW.to_string()),
        ("not-mine", r#"t1 "another PR's""#, NEW.to_string()),
    ] {
        let call = format!("prw {old} orders 195 {rest}");
        let passed = bash(&s, &fix, &folder, &call);
        assert_eq!(passed.code, 0, "{old}: {}", passed.err);
        let answer = s.prw(&[old, "orders", "195", "t1", "fixed"]);
        assert_ne!(answer.code, 0, "{old} does nothing");
        assert_eq!(answer.err.trim(), format!("prw: {says}"), "{old}");
    }
    assert_eq!(refusal_records(&s), 0, "an old word leaves no record");

    // a word that was never the kind's is refused as before, with the list and a record
    let other = bash(&s, &review, &folder, "prw comment orders 195 t1 fixed");
    assert!(refused(&other), "{}", other.err);
    assert!(
        other.err.contains("not a word of a review session"),
        "{}",
        other.err
    );
    let nonsense = bash(&s, &fix, &folder, "prw nonsense");
    assert!(refused(&nonsense), "{}", nonsense.err);
    assert!(
        nonsense.err.contains("Your words: ack, settled"),
        "{}",
        nonsense.err
    );
    assert_eq!(refusal_records(&s), 2);
}

/// The Errors record whose message names `step`.
fn refusal_record(s: &Sandbox, step: &str) -> Value {
    let listed = s.prw(&["errors", "--json"]).json();
    let records = listed["errors"].as_array().expect("the records").clone();
    let found = records.into_iter().find(|record| {
        record["message"]
            .as_str()
            .is_some_and(|message| message.contains(step))
    });
    found.unwrap_or_else(|| panic!("no record of {step}"))
}

/// The record of a refused step with nothing to add to a list: info, and its hint says so.
fn nothing_to_add(s: &Sandbox, step: &str) -> String {
    let record = refusal_record(s, step);
    assert_eq!(record["severity"], "info", "{record}");
    let hint = record["fixHint"].as_str().unwrap_or_default().to_string();
    assert!(hint.contains("nothing is to add"), "{hint}");
    assert!(!hint.contains("lacks it"), "{hint}");
    hint
}

/// A step kept off on purpose is no gap in the list: info, nothing to add. A step the list lacks stays a warning.
#[test]
fn a_refused_git_grep_is_info_with_nothing_to_add_and_a_step_the_list_lacks_a_warning() {
    let (s, folder) = world();
    let conflict = limits("conflict", &folder, &[]);

    let grep = bash(&s, &conflict, &folder, r#"git grep -l -i "x" -- "*.java""#);
    assert!(refused(&grep), "{}", grep.err);
    assert!(grep.err.contains("Grep tool"), "{}", grep.err);
    assert!(!grep.err.contains("PR Watch does git grep"), "{}", grep.err);
    let hint = nothing_to_add(&s, "git grep");
    assert!(hint.contains("Grep tool"), "{hint}");

    let stash = bash(&s, &conflict, &folder, "git stash");
    assert!(refused(&stash), "{}", stash.err);
    let gap = refusal_record(&s, "git stash");
    assert_eq!(gap["severity"], "warning", "{gap}");
    let hint = gap["fixHint"].as_str().unwrap_or_default();
    assert!(hint.contains("lacks it"), "{hint}");
}

/// PR Watch edits a PR, so `gh pr edit` is kept off for every kind: its record asks for nothing.
#[test]
fn a_refused_gh_pr_edit_is_info_with_nothing_to_add() {
    let (s, folder) = world();
    let fix = limits("fix", &folder, &[]);

    let edit = bash(&s, &fix, &folder, "gh pr edit 196 --body-file body.md");
    assert!(refused(&edit), "{}", edit.err);
    assert!(edit.err.contains("prw pr-edit"), "{}", edit.err);
    let hint = nothing_to_add(&s, "gh pr edit");
    assert!(hint.contains("prw pr-edit"), "{hint}");
    assert_eq!(refusal_records(&s), 1);
}

/// The step is on the list and only its quotes were refused: info. In single quotes it runs and leaves no record.
#[test]
fn a_step_refused_for_a_dollar_in_double_quotes_is_info_with_nothing_to_add() {
    let (s, folder) = world();
    let fix = limits("fix", &folder, &[]);

    let single = bash(&s, &fix, &folder, "grep -nE 'Skipped: [0-9]+$' build.log");
    assert_eq!(single.code, 0, "{}", single.err);
    assert_eq!(refusal_records(&s), 0, "an allowed step leaves no record");

    let double = bash(
        &s,
        &fix,
        &folder,
        r#"grep -nE "Skipped: [0-9]+$" build.log"#,
    );
    assert!(refused(&double), "{}", double.err);
    assert!(double.err.contains("use single quotes"), "{}", double.err);
    let hint = nothing_to_add(&s, "grep -nE");
    assert!(hint.contains("only its quotes were refused"), "{hint}");
    assert!(hint.contains("use single quotes"), "{hint}");
    assert_eq!(refusal_records(&s), 1);

    // a pipe is still a step the list lacks
    let pipe = bash(&s, &fix, &folder, "cat build.log | wc -l");
    assert!(refused(&pipe), "{}", pipe.err);
    let gap = refusal_record(&s, "cat build.log");
    assert_eq!(gap["severity"], "warning", "{gap}");
}

/// PR Watch fetches origin, so `git fetch` is kept off for every kind: the session hears what to read, and its
/// record asks for nothing.
#[test]
fn a_refused_git_fetch_is_info_and_names_the_read_of_origin_main() {
    let (s, folder) = world();
    for kind in ["plan", "build", "fix"] {
        let fetch = bash(
            &s,
            &limits(kind, &folder, &[]),
            &folder,
            "git fetch origin main",
        );
        assert!(refused(&fetch), "{kind}: {}", fetch.err);
        assert!(
            fetch.err.contains("PR Watch fetched origin"),
            "{kind}: {}",
            fetch.err
        );
        assert!(
            fetch.err.contains("git show origin/main:<path>"),
            "{kind}: {}",
            fetch.err
        );
        assert!(
            fetch.err.contains("git log origin/main"),
            "{kind}: {}",
            fetch.err
        );
        let hint = nothing_to_add(
            &s,
            &format!("A {kind} session: a step was refused: git fetch"),
        );
        assert!(hint.contains("kept off on purpose"), "{hint}");
    }
    assert_eq!(refusal_records(&s), 3, "one record per kind");
}

/// A fix session puts a file back as HEAD has it, in its own folder; any other checkout stays refused.
#[test]
fn a_fix_session_puts_a_file_back_as_head_has_it_in_its_folder_and_nothing_else() {
    let (s, folder) = world();
    let fix = limits("fix", &folder, &[]);
    let run = |command: &str| bash(&s, &fix, &folder, command);
    assert_eq!(run("git checkout HEAD -- a.sh").code, 0);
    assert_eq!(
        run(&format!("git -C {folder} checkout HEAD -- a.sh b.sh")).code,
        0
    );
    assert_eq!(run("git restore a.sh").code, 0);
    for command in [
        "git checkout main",
        "git checkout -b other",
        "git checkout HEAD",
        "git checkout HEAD --",
        "git checkout origin/main -- a.sh",
        "git checkout HEAD -- ../x.sh",
        "git checkout HEAD -- /etc/hosts",
        "git -C /etc checkout HEAD -- a.sh",
        "git restore",
        "git restore --source=main a.sh",
        "git restore --staged a.sh",
        "git restore ../x.sh",
    ] {
        assert!(refused(&run(command)), "{command}");
    }
    let review = limits("review", &folder, &[]);
    assert!(refused(&bash(
        &s,
        &review,
        &folder,
        "git checkout HEAD -- a.sh"
    )));
}

/// A refused `cp` is kept off on purpose: info, with the line that names the Read and Write tools.
#[test]
fn a_refused_cp_is_info_and_names_the_scratchpad() {
    let (s, folder) = world();
    let cp = bash(
        &s,
        &limits("fix", &folder, &[]),
        &folder,
        "cp a.sh /tmp/x/a.sh",
    );
    assert!(refused(&cp), "{}", cp.err);
    assert!(cp.err.contains("Read and Write tools"), "{}", cp.err);
    let hint = nothing_to_add(&s, "A fix session: a step was refused: cp");
    assert!(hint.contains("kept off on purpose"), "{hint}");
}
