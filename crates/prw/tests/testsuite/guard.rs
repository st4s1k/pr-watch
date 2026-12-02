use std::fs;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

use prw_core::session::Kind;
use serde_json::{json, Value};
use testkit::{Run, Sandbox};

use crate::common::guardworld::{bash, hook, limits, refused, world, KINDS};
use crate::common::{session_id, PRW};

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
fn a_plan_session_may_list_a_commits_ci_runs_and_not_rerun_one() {
    let (s, folder) = world();
    let plan = limits("plan", &folder, &[]);
    let list = bash(
        &s,
        &plan,
        &folder,
        "gh run list --commit 597d9eb8 --json conclusion",
    );
    assert_eq!(list.code, 0, "{}", list.err);
    assert!(refused(&bash(&s, &plan, &folder, "gh run rerun 12")));
}

#[test]
fn a_build_session_may_watch_a_ci_run_and_a_review_session_may_not() {
    let (s, folder) = world();
    let call = "gh run watch 1 -R github.example.com/acme/orders --exit-status";
    let build = limits("build", &folder, &[]);
    let watched = bash(&s, &build, &folder, call);
    assert_eq!(watched.code, 0, "{}", watched.err);
    let review = limits("review", &folder, &[]);
    assert!(refused(&bash(&s, &review, &folder, call)));
}

#[test]
fn a_plan_session_may_read_a_prs_diff_and_not_open_its_page() {
    let (s, folder) = world();
    let plan = limits("plan", &folder, &[]);
    let diff = bash(
        &s,
        &plan,
        &folder,
        "gh pr diff 221 -R github.example.com/acme/orders",
    );
    assert_eq!(diff.code, 0, "{}", diff.err);
    assert!(refused(&bash(&s, &plan, &folder, "gh pr diff 221 --web")));
}

#[test]
fn a_plan_session_may_read_its_remotes_and_not_change_them() {
    let (s, folder) = world();
    let plan = limits("plan", &folder, &[]);
    for read in ["git remote", "git remote -v", "git remote get-url origin"] {
        let out = bash(&s, &plan, &folder, read);
        assert_eq!(out.code, 0, "{read}: {}", out.err);
    }
    let dir = &folder;
    let named = bash(
        &s,
        &plan,
        &folder,
        &format!("git -C {dir} remote get-url origin"),
    );
    assert_eq!(named.code, 0, "{}", named.err);
    for write in [
        "git remote add x https://example.com/x.git",
        "git remote set-url origin https://example.com/x.git",
        "git remote remove origin",
        "git remote update",
    ] {
        assert!(refused(&bash(&s, &plan, &folder, write)), "{write}");
    }
}

#[test]
fn the_guard_keeps_a_session_inside_its_kind() {
    let (s, folder) = world();
    let fix = limits("fix", &folder, &[]);
    let review = limits("review", &folder, &[]);

    let push = bash(&s, &fix, &folder, "git push origin HEAD");
    assert!(refused(&push), "{}", push.err);
    assert!(push.err.contains("prw fixes-staged"), "{}", push.err);
    assert_eq!(bash(&s, &fix, &folder, "git diff HEAD").code, 0);
    assert_eq!(bash(&s, &fix, &folder, "git add a.txt").code, 0);
    assert!(refused(&bash(&s, &review, &folder, "git add a.txt")));
    assert!(refused(&bash(&s, &fix, &folder, "git commit -m x")));
    assert!(refused(&bash(&s, &fix, &folder, "git -C /etc status")));
    assert!(refused(&bash(&s, &fix, &folder, "git diff --output=x")));

    assert_eq!(bash(&s, &fix, &folder, "prw fixes-staged").code, 0);
    assert!(refused(&bash(&s, &review, &folder, "prw fixes-staged")));
    assert!(refused(&bash(&s, &fix, &folder, "prw serve")));
    assert!(refused(&bash(
        &s,
        &fix,
        &folder,
        "prw fixes-staged --state-dir /x"
    )));
    assert_eq!(bash(&s, &review, &folder, "prw read pr orders 12").code, 0);
    assert!(refused(&bash(
        &s,
        &review,
        &folder,
        "prw read nothing orders 12"
    )));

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

    assert_eq!(bash(&s, &fix, &folder, "gh pr view 12").code, 0);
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
        assert!(edit.err.contains("prw pr-edit"), "{kind}: {}", edit.err);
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

    let merge = hook(
        &s,
        &fix,
        json!({"tool_name": "mcp__github__merge_pull_request", "tool_input": {}}),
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
    let run = hook(&s, &chat, call);
    assert_eq!(
        run.code, 0,
        "a chat that started before the update still has this hook: its call passes, whatever it is: {}",
        run.err
    );
    assert!(run.err.is_empty() && run.out.is_empty(), "{}", run.err);
    let odd = hook(
        &s,
        &limits("odd", &folder, &[]),
        json!({"tool_name": "Bash", "tool_input": {"command": "ls"}, "cwd": folder}),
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
fn a_session_that_reads_a_ticket_is_told_which_call_prints_its_description() {
    let (s, _folder) = world();
    for kind in ["review", "fix"] {
        let block = words(&s, kind)["block"]
            .as_str()
            .expect("block")
            .to_string();
        let line = block
            .lines()
            .find(|line| line.starts_with("- `prw jira description`:"))
            .expect("the description word");
        assert!(
            line.contains("`prw jira text <KEY>...` prints the description and comments"),
            "{kind}: {line}"
        );
        assert!(
            line.contains("`description <KEY> get <file>`"),
            "{kind}: {line}"
        );
    }
}

#[test]
fn a_session_writes_to_jira_only_on_its_ticket_family() {
    let (s, folder) = world();
    let plan = limits("plan", &folder, &["PRJ-1", "PRJ-2"]);
    assert_eq!(
        bash(&s, &plan, &folder, "prw jira comment PRJ-1 note.md").code,
        0
    );
    assert_eq!(
        bash(&s, &plan, &folder, "prw jira transition PRJ-2 31").code,
        0
    );
    assert!(refused(&bash(
        &s,
        &plan,
        &folder,
        "prw jira comment PRJ-9 note.md"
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
        "prw jira description PRJ-1 put b.md"
    )));
    let fix = limits("fix", &folder, &["PRJ-1"]);
    assert!(refused(&bash(
        &s,
        &fix,
        &folder,
        "prw jira comment PRJ-1 note.md"
    )));
    let jira = hook(
        &s,
        &fix,
        json!({"tool_name": "mcp__atlassian__createJiraIssue", "tool_input": {}}),
    );
    assert!(refused(&jira));
}

#[test]
fn a_review_session_may_search_jira_and_not_comment() {
    let (s, folder) = world();
    let review = limits("review", &folder, &["PRJ-1"]);
    let search = bash(&s, &review, &folder, "prw jira search OPR-068");
    assert_eq!(search.code, 0, "{}", search.err);
    assert!(refused(&bash(
        &s,
        &review,
        &folder,
        "prw jira comment PRJ-1 note.md"
    )));
}

#[test]
fn a_session_may_ask_any_of_its_words_for_help() {
    let (s, folder) = world();
    let build = limits("build", &folder, &["PRJ-1", "PRJ-2"]);
    for call in [
        "prw jira qa --help",
        "prw jira comment --help",
        "prw jira transition --help",
        "prw jira comment",
        "prw jira qa",
    ] {
        let said = bash(&s, &build, &folder, call);
        assert_eq!(said.code, 0, "{call}: {}", said.err);
    }
    assert_eq!(refusal_records(&s), 0, "a help call leaves no record");

    for call in [
        "prw jira qa qa.md",
        "prw jira qa PRJ-9 qa.md",
        "prw jira row PRJ-9 orders#1 row.md",
        "prw jira comment PRJ-9 note.md -- --help",
        "prw nonsense --help",
    ] {
        let said = bash(&s, &build, &folder, call);
        assert!(refused(&said), "{call}: {}", said.err);
    }
}

#[test]
fn a_session_may_ask_prw_for_its_usage_with_no_word() {
    let (s, folder) = world();
    for kind in ["build", "review"] {
        let plan = limits(kind, &folder, &["PRJ-1"]);
        for call in ["prw help", "prw --help", "prw -h"] {
            let said = bash(&s, &plan, &folder, call);
            assert_eq!(said.code, 0, "{kind} {call}: {}", said.err);
        }
    }
    let build = limits("build", &folder, &["PRJ-1"]);
    let said = bash(&s, &build, &folder, "prw helpx");
    assert!(refused(&said), "{}", said.err);
    assert!(said.err.contains("Your words: step, ask"), "{}", said.err);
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
    let said = bash(&s, &build, &folder, "prw jira qa PRJ-9 qa.md");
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
            rules.contains("Bash(pgrep:*)")
                && rules.contains("Bash(ps:*)")
                && rules.contains("Bash(bash -n:*)")
                && rules.contains("Bash(kubectl kustomize:*)"),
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
        s.prw_with(
            &[("TMPDIR", "/var/empty")],
            &call.to_string(),
            &["guard", &limits],
        )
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
fn a_review_saves_a_job_log_only_into_its_own_scratchpad() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);
    let pad = |session: &str| format!("/tmp/claude-1000/-proj/{session}/scratchpad/x.log");
    let run = |command: &str| {
        let call = json!({"tool_name": "Bash", "tool_input": {"command": command},
            "cwd": folder, "session_id": "s1"});
        s.prw_with(
            &[("TMPDIR", "/var/empty")],
            &call.to_string(),
            &["guard", &review],
        )
    };
    let own = run(&format!("prw read job orders 671598 {}", pad("s1")));
    assert_eq!(own.code, 0, "{}", own.err);
    assert!(refused(&run(&format!(
        "prw read job orders 671598 {}",
        pad("s2")
    ))));
    assert!(refused(&run("prw read job orders 671598 x.log")));
    assert!(refused(&run("prw read job orders 671598")));
    let redirect = run(&format!(
        "gh api repos/acme/orders/actions/jobs/671598/logs > {}",
        pad("s1")
    ));
    assert!(refused(&redirect), "{}", redirect.err);
    assert!(redirect.err.contains("prw read job"), "{}", redirect.err);
}

#[test]
fn a_review_saves_a_pr_file_only_into_its_own_scratchpad() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);
    let pad = |session: &str| format!("/tmp/claude-1000/-proj/{session}/scratchpad/a.png");
    let run = |command: &str| {
        let call = json!({"tool_name": "Bash", "tool_input": {"command": command},
            "cwd": folder, "session_id": "s1"});
        s.prw_with(
            &[("TMPDIR", "/var/empty")],
            &call.to_string(),
            &["guard", &review],
        )
    };
    let own = run(&format!("prw read save orders 7 docs/a.png {}", pad("s1")));
    assert_eq!(own.code, 0, "{}", own.err);
    assert!(refused(&run(&format!(
        "prw read save orders 7 docs/a.png {}",
        pad("s2")
    ))));
    assert!(refused(&run("prw read save orders 7 docs/a.png a.png")));
    assert!(refused(&run("prw read save orders 7 docs/a.png")));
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
    let command = "prw ask PRJ-1 \"Which flag?\" --recommended \"A nullable one\" --why \"Orders may have none\" \"Where is it stored?\"";
    for kind in ["plan", "build"] {
        let run = bash(&s, &limits(kind, &folder, &["PRJ-1"]), &folder, command);
        assert_eq!(run.code, 0, "{kind}: {}", run.err);
    }
}

#[test]
fn prw_yield_is_a_word_of_the_plan_and_build_kinds_only() {
    let (s, folder) = world();
    for kind in KINDS {
        let run = bash(
            &s,
            &limits(kind, &folder, &[]),
            &folder,
            "prw yield PRJ-1 \"why\"",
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
fn a_refused_mv_is_told_to_use_git_mv_by_the_kind_that_may() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);
    let told = bash(&s, &build, &folder, "mv a.txt b.txt");
    assert!(refused(&told));
    assert!(told.err.contains("Use git mv."), "{}", told.err);
    assert!(
        told.err.contains("git reads and git add, rm, mv"),
        "{}",
        told.err
    );
    let review = limits("review", &folder, &[]);
    let told = bash(&s, &review, &folder, "mv a.txt b.txt");
    assert!(refused(&told));
    assert!(!told.err.contains("git mv"), "{}", told.err);
    assert!(!told.err.contains("git reads and"), "{}", told.err);
}

#[test]
fn a_refused_rm_or_mv_says_a_new_file_is_git_added_first() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);
    for command in ["mv a.txt b.txt", "rm a.txt"] {
        let told = bash(&s, &build, &folder, command);
        assert!(refused(&told));
        assert!(
            told.err.contains("A new file is git added first."),
            "{}",
            told.err
        );
    }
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
fn a_session_may_look_at_one_process_with_ps_o_and_p_only() {
    let (s, folder) = world();
    for kind in ["build", "review"] {
        let limits = limits(kind, &folder, &[]);
        let run = |command: &str| bash(&s, &limits, &folder, command);
        let before = refusal_records(&s);
        for command in [
            "ps -o etime= -p 38063",
            "ps -o pid=,lstart=,stat= -p 1",
            "ps -ww -o command= -p 1,2",
            "ps -ax -O etime",
        ] {
            let said = run(command);
            assert_eq!(said.code, 0, "{kind}: {command}: {}", said.err);
        }
        assert_eq!(
            refusal_records(&s),
            before,
            "an allowed step leaves no record"
        );
        for command in [
            "ps -E -p 1",
            "ps eww -p 1",
            "ps -e",
            "ps -U root",
            "ps -o etime= -p x",
            "ps -o etime= -p",
            "ps -o 'etime=$x' -p 1",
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
        for command in [
            "bash register/refresh.sh check".to_string(),
            format!("bash {folder}/register/refresh.sh"),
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

#[test]
fn a_session_renders_local_manifests_with_kubectl_kustomize_in_its_folder() {
    let (s, folder) = world();
    let plan = limits("plan", &folder, &[]);
    let run = |command: &str| bash(&s, &plan, &folder, command);
    assert_eq!(run("kubectl kustomize").code, 0);
    assert_eq!(
        run("kubectl kustomize accounts-bootstrap/overlays/holodeck").code,
        0
    );
    assert_eq!(run(&format!("kubectl kustomize {folder}/overlays")).code, 0);
    for command in [
        "kubectl get pods",
        "kubectl apply -f a.yaml",
        "kubectl kustomize -o out.yaml dir",
        "kubectl kustomize --enable-helm dir",
        "kubectl kustomize --enable-alpha-plugins dir",
        "kubectl kustomize ../other",
        "kubectl kustomize /etc",
        "kubectl kustomize https://example.com/repo",
        "kubectl kustomize git::https://example.com/repo",
        "kubectl kustomize a b",
        "kubectl",
    ] {
        let out = run(command);
        assert!(
            refused(&out)
                && out
                    .err
                    .contains("kubectl runs only as kubectl kustomize [<dir>] in your folder"),
            "{command}: code={} err={}",
            out.code,
            out.err
        );
    }
}

#[test]
fn a_session_reads_line_ranges_with_sed_n_print_only() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);
    let run = |command: &str| bash(&s, &build, &folder, command);
    for command in [
        "sed -n 195,300p a.txt".to_string(),
        "sed -n 5p a.txt".to_string(),
        "sed -n '/foo/p' a.txt".to_string(),
        "sed -n '2,$p' a.txt".to_string(),
        format!("sed -n 1,3p {folder}/a.txt"),
    ] {
        assert_eq!(run(&command).code, 0, "{command}");
    }
    for command in [
        "sed -i s/a/b/ a.txt",
        "sed --in-place 1p a.txt",
        "sed -n 1p -i a.txt",
        "sed -n '1w out' a.txt",
        "sed -n '1,2w out' a.txt",
        "sed -n 1e a.txt",
        "sed -n '1r x' a.txt",
        "sed -n 1p;1w_out a.txt",
        "sed -n '/a\\/,/w x/p' a.txt",
        "sed -n 1p",
        "sed -n 1p /etc/passwd",
        "sed s/a/b/ a.txt",
        "sed -e 1p a.txt",
    ] {
        assert!(refused(&run(command)), "{command}");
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

fn nothing_to_add(s: &Sandbox, step: &str) -> String {
    let record = refusal_record(s, step);
    assert_eq!(record["severity"], "info", "{record}");
    let hint = record["fixHint"].as_str().unwrap_or_default().to_string();
    assert!(hint.contains("nothing is to add"), "{hint}");
    assert!(!hint.contains("lacks it"), "{hint}");
    hint
}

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

#[test]
fn a_prw_read_form_it_does_not_take_is_info_with_nothing_to_add() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);

    let wrong = bash(&s, &review, &folder, "prw read foo x");
    assert!(refused(&wrong), "{}", wrong.err);
    assert!(wrong.err.contains("prw read takes"), "{}", wrong.err);
    let hint = nothing_to_add(&s, "prw read foo");
    assert!(hint.contains("prw read takes"), "{hint}");
    assert_eq!(refusal_records(&s), 1);
}

fn review_says(s: &Sandbox, folder: &str, command: &str) -> Run {
    let run = s.prw(&["state", "list", "pr", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let id = session_id(Kind::Review, "", "orders", "12");
    let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
    db.execute(
        "INSERT OR IGNORE INTO sessions (id, kind, key, pr, job, host, claude, since, state)
         VALUES (?1, 'review', '', 'orders#12', '', '', '', 1, 'live')",
        [id],
    )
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
        ("ls", "prw read ls docs-repo"),
        ("show", "prw read show docs-repo a.md"),
        ("grep", "prw read grep -n x docs-repo"),
        ("diff", "prw read diff docs-repo abc"),
        ("permalink", "prw read permalink docs-repo a.md 3-4"),
    ] {
        let said = review_says(&s, &folder, call);
        assert!(refused(&said), "{form}: {}", said.err);
        let line = format!("prw read {form} is under refs: prw read refs {form} ");
        assert!(said.err.contains(&line), "{form}: {}", said.err);
    }
    let bare = review_says(&s, &folder, "prw read grep maxAllowedStake");
    assert!(refused(&bare), "{}", bare.err);
    assert!(bare.err.contains("prw read refs grep "), "{}", bare.err);
    nothing_to_add(&s, "prw read ls");
}

#[test]
fn a_refs_form_on_the_sessions_own_repo_names_its_checkout() {
    let (s, folder) = world();
    for (form, call) in [
        ("ls", "prw read ls orders"),
        ("show", "prw read show orders a.md"),
        ("grep", "prw read grep -n x orders"),
        ("diff", "prw read diff orders abc"),
        ("permalink", "prw read permalink orders a.md 3-4"),
    ] {
        let said = review_says(&s, &folder, call);
        assert!(refused(&said), "{form}: {}", said.err);
        for part in [
            "orders is your own repo. Read it in your checkout",
            "prw read code orders <pattern>",
        ] {
            assert!(said.err.contains(part), "{form}: {}", said.err);
        }
        assert!(!said.err.contains("prw read refs"), "{form}: {}", said.err);
    }
}

#[test]
fn a_grep_pattern_that_looks_like_the_own_repo_is_not_its_repo() {
    let (s, folder) = world();
    for call in [
        "prw read grep -C 3 orders",
        "prw read grep -e foo -e orders",
        "prw read grep orders",
    ] {
        let said = review_says(&s, &folder, call);
        assert!(refused(&said), "{call}: {}", said.err);
        assert!(
            said.err
                .contains("prw read grep is under refs: prw read refs grep "),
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
        "prw read ls orders-service",
        "prw read ls acme/orders-service",
    ] {
        let said = review_says(&s, &folder, call);
        assert!(refused(&said), "{call}: {}", said.err);
        assert!(
            said.err
                .contains("is your own repo. Read it in your checkout"),
            "{call}: {}",
            said.err
        );
        assert!(!said.err.contains("prw read refs"), "{call}: {}", said.err);
    }
}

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

#[test]
fn a_step_refused_for_a_dollar_in_double_quotes_is_info_with_nothing_to_add() {
    let (s, folder) = world();
    let fix = limits("fix", &folder, &[]);

    let single = bash(&s, &fix, &folder, "grep -nE 'Skipped: [0-9]+$' build.log");
    assert_eq!(single.code, 0, "{}", single.err);
    assert_eq!(refusal_records(&s), 0, "an allowed step leaves no record");

    let double = bash(&s, &fix, &folder, r#"grep -nE "Skipped: $N" build.log"#);
    assert!(refused(&double), "{}", double.err);
    assert!(double.err.contains("use single quotes"), "{}", double.err);
    let hint = nothing_to_add(&s, "grep -nE");
    assert!(hint.contains("only its quotes were refused"), "{hint}");
    assert!(hint.contains("use single quotes"), "{hint}");
    assert_eq!(refusal_records(&s), 1);

    let pipe = bash(&s, &fix, &folder, "cat build.log | wc -l");
    assert!(refused(&pipe), "{}", pipe.err);
    nothing_to_add(&s, "cat build.log");
}

#[test]
fn a_step_refused_for_its_shell_form_is_info_and_a_step_no_list_has_a_warning() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);

    let pipe = bash(&s, &review, &folder, "prw read code orders a|b");
    assert!(refused(&pipe), "{}", pipe.err);
    assert!(
        pipe.err.contains("one plain command per call"),
        "{}",
        pipe.err
    );
    let hint = nothing_to_add(&s, "prw read code orders a|b");
    assert!(hint.contains("shell form"), "{hint}");

    let open = bash(&s, &review, &folder, "prw read code orders 'a");
    assert!(refused(&open), "{}", open.err);
    assert!(open.err.contains("a quote is not closed"), "{}", open.err);
    let hint = nothing_to_add(&s, "prw read code orders 'a");
    assert!(hint.contains("shell form"), "{hint}");

    let quoted = bash(&s, &review, &folder, "prw read code orders 'a|b'");
    assert_eq!(quoted.code, 0, "{}", quoted.err);

    let curl = bash(&s, &review, &folder, "curl x");
    assert!(refused(&curl), "{}", curl.err);
    let gap = refusal_record(&s, "curl x");
    assert_eq!(gap["severity"], "warning", "{gap}");
    assert!(gap["fixHint"]
        .as_str()
        .unwrap_or_default()
        .contains("lacks it"));
}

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

#[test]
fn a_fix_session_takes_a_file_as_origin_main_has_it_and_a_build_session_does_not() {
    let (s, folder) = world();
    let fix = limits("fix", &folder, &[]);
    let run = |command: &str| bash(&s, &fix, &folder, command);
    for command in [
        "git checkout origin/main -- a.sh",
        "git restore --source origin/main a.sh",
    ] {
        let out = run(command);
        assert_eq!(out.code, 0, "{command}: {}", out.err);
    }
    for command in [
        "git checkout origin/main",
        "git checkout origin/main --",
        "git checkout origin/main -- ../x.sh",
        "git checkout origin/main -- /etc/hosts",
        "git restore --source origin/main",
        "git restore --source origin/main ../x.sh",
        "git restore --source main a.sh",
    ] {
        assert!(refused(&run(command)), "{command}");
    }
    let build = limits("build", &folder, &[]);
    for command in [
        "git checkout origin/main -- a.sh",
        "git restore --source origin/main a.sh",
    ] {
        assert!(refused(&bash(&s, &build, &folder, command)), "{command}");
    }
}

#[test]
fn a_conflict_session_takes_one_side_of_a_file_and_a_build_session_does_not() {
    let (s, folder) = world();
    let conflict = limits("conflict", &folder, &[]);
    let run = |command: &str| bash(&s, &conflict, &folder, command);
    assert_eq!(run("git checkout --ours -- a.java").code, 0);
    assert_eq!(run("git checkout --theirs -- a.java").code, 0);
    for command in [
        "git checkout --ours -- ../x",
        "git checkout --theirs -- /etc/hosts",
        "git checkout --ours a.java",
    ] {
        let out = run(command);
        assert!(refused(&out), "{command}");
        assert!(out.err.contains("--theirs -- <path>"), "{}", out.err);
    }
    let build = limits("build", &folder, &[]);
    let out = bash(&s, &build, &folder, "git checkout --ours -- a.java");
    assert!(refused(&out), "{}", out.err);
    assert!(!out.err.contains("--theirs"), "{}", out.err);
}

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

#[test]
fn a_refused_git_option_that_writes_a_file_is_info() {
    let (s, folder) = world();
    let show = bash(
        &s,
        &limits("fix", &folder, &[]),
        &folder,
        "git show HEAD~1:a.sh --output=old.sh",
    );
    assert!(refused(&show), "{}", show.err);
    assert!(
        show.err
            .contains("--output=old.sh can write a file or run a command"),
        "{}",
        show.err
    );
    let hint = nothing_to_add(&s, "A fix session: a step was refused: git show");
    assert!(hint.contains("kept off on purpose"), "{hint}");
}

#[test]
fn a_refused_ticket_start_names_the_tickets_chat_and_is_info() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);

    let start = bash(&s, &build, &folder, "prw ticket-start API-1");
    assert!(refused(&start), "{}", start.err);
    assert!(
        start.err.contains(
            "prw ticket-start runs only in API-1's chat, when the user asks. Ask there with prw chat"
        ),
        "{}",
        start.err
    );
    let hint = nothing_to_add(&s, "prw ticket-start");
    assert!(hint.contains("kept off on purpose"), "{hint}");

    let nope = bash(&s, &build, &folder, "prw nope");
    assert!(refused(&nope), "{}", nope.err);
    assert!(
        nope.err
            .contains("prw nope is not a word of a build session. Your words: "),
        "{}",
        nope.err
    );
    let gap = refusal_record(&s, "prw nope");
    assert_eq!(gap["severity"], "warning", "{gap}");
}

#[test]
fn a_bare_form_of_a_review_word_names_the_full_word_and_is_info() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);

    let bare = bash(&s, &review, &folder, "prw heartbeat orders 301 --step 3");
    assert!(refused(&bare), "{}", bare.err);
    assert!(
        bare.err.contains("prw review heartbeat <repo> <pr>"),
        "{}",
        bare.err
    );
    let record = refusal_record(&s, "prw heartbeat");
    assert_eq!(record["severity"], "info", "{record}");
}

#[test]
fn a_search_pattern_is_not_a_path_and_a_file_outside_stays_refused() {
    let (s, folder) = world();
    let run = |command: &str| {
        let call = json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": folder});
        s.prw_with(
            &[("TMPDIR", "/var/empty")],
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
        s.prw_with(
            &[("TMPDIR", "/var/empty")],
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
        "usage: prw libfile <path> [<entry>]",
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
    assert!(root.err.contains("prw libfile"), "{}", root.err);
    let guess = run(
        "review",
        "Bash",
        json!({"command": "cat ~/.m2/repository/a/b/1.2/b-1.2.pom"}),
    );
    assert!(refused(&guess), "{}", guess.err);
    assert!(guess.err.contains("prw libfile"), "{}", guess.err);
    let escape = run(
        "review",
        "Bash",
        json!({"command": "cat ~/.m2/repository/../nope/x.pom"}),
    );
    assert!(!escape.err.contains("prw libfile"), "{}", escape.err);
    let tool = run("review", "Read", json!({"file_path": pom}));
    assert!(refused(&tool), "{}", tool.err);
    assert!(tool.err.contains("prw libfile"), "{}", tool.err);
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
    assert!(!elsewhere.err.contains("prw libfile"), "{}", elsewhere.err);
    let watch = run("watch", "Read", json!({"file_path": pom}));
    assert!(refused(&watch), "{}", watch.err);
    assert!(!watch.err.contains("prw libfile"), "{}", watch.err);
}

#[test]
fn a_read_refused_in_a_package_cache_is_info_in_errors() {
    let (s, folder) = world();
    let dir = s.home().join(".m2/repository/common-cloudevents/1.0");
    let other = s.home().join("other/c.pom");
    fs::create_dir_all(&dir).unwrap();
    fs::create_dir_all(other.parent().unwrap()).unwrap();
    fs::write(&other, "x").unwrap();

    let run = |kind: &str, command: &str| {
        let call = json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": folder});
        s.prw_with(
            &[("TMPDIR", "/var/empty")],
            &call.to_string(),
            &["guard", &limits(kind, &folder, &[])],
        )
    };
    let cache = run("fix", r#"find ~/.m2/repository -type d -name "1.*""#);
    assert!(refused(&cache), "{}", cache.err);
    assert!(cache.err.contains("prw libfile"), "{}", cache.err);
    let hint = nothing_to_add(&s, "find ~/.m2/repository");
    assert!(hint.contains("prw libfile"), "{hint}");

    let plain = run("fix", "cat ~/other/c.pom");
    assert!(refused(&plain), "{}", plain.err);
    let gap = refusal_record(&s, "cat ~/other/c.pom");
    assert_eq!(gap["severity"], "warning", "{gap}");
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
        s.prw_with(
            &[("TMPDIR", "/var/empty")],
            &call.to_string(),
            &["guard", &limits(kind, &folder, &[])],
        )
    };
    let found = run(
        "review",
        &format!(r#"find {} -name "Typed*""#, ref_dir.display()),
    );
    assert!(refused(&found), "{}", found.err);
    assert!(found.err.contains("prw read refs"), "{}", found.err);
    let hint = nothing_to_add(&s, &format!("find {}", ref_dir.display()));
    assert!(hint.contains("prw read refs"), "{hint}");

    let tag = run(
        "review",
        &format!("git -C {} tag --sort=-creatordate", ref_dir.display()),
    );
    assert!(refused(&tag), "{}", tag.err);
    assert!(tag.err.contains("prw read refs"), "{}", tag.err);
    assert!(tag.err.contains("repos/<owner>/<repo>/tags"), "{}", tag.err);
    let hint = nothing_to_add(&s, &format!("git -C {} tag", ref_dir.display()));
    assert!(hint.contains("prw read refs"), "{hint}");

    let other = run("review", &format!("find {} -name x", beside.display()));
    assert!(refused(&other), "{}", other.err);
    assert!(!other.err.contains("prw read refs"), "{}", other.err);
    let gap = refusal_record(&s, &format!("find {}", beside.display()));
    assert_eq!(gap["severity"], "warning", "{gap}");
}

mod guard_gh_api {
    use crate::common::guardworld::{bash, limits, refused, world, KINDS};

    #[test]
    fn a_get_and_a_search_are_reads_and_every_other_gh_api_call_is_refused() {
        let (s, folder) = world();
        for kind in KINDS.iter().filter(|kind| **kind != "conflict") {
            let limits = limits(kind, &folder, &[]);
            let run = |command: &str| bash(&s, &limits, &folder, command);
            for command in [
                "gh api repos/o/r/pulls",
                "gh api -X GET repos/o/r/pulls",
                "gh api -XGET repos/o/r/pulls",
                "gh api --method GET repos/o/r/pulls",
                "gh api --method=GET repos/o/r/pulls",
                "gh api -X get repos/o/r/pulls",
                "gh api -X GET repos/o/r/pulls -f per_page=5",
                "gh api --method GET search/code -F q=x",
                "gh api search/code -f q=x",
                "gh api search/issues -f q=repo:o/r",
            ] {
                let said = run(command);
                assert_eq!(said.code, 0, "{kind}: {command}: {}", said.err);
            }
            for command in [
                "gh api -X POST repos/o/r/merges",
                "gh api -XPOST repos/o/r/merges",
                "gh api --method POST repos/o/r/merges",
                "gh api --method=DELETE repos/o/r/git/refs/heads/x",
                "gh api -X PUT repos/o/r/pulls/1/merge",
                "gh api -X",
                "gh api --method",
                "gh api repos/o/r/issues -f title=x",
                "gh api repos/o/r/issues -F title=x",
                "gh api repos/o/r/issues -ftitle=x",
                "gh api repos/o/r/issues --field=title=x",
                "gh api --input body.json repos/o/r/issues",
                "gh api -X GET --input body.json repos/o/r/issues",
                "gh api search/code -X POST -f q=x",
                "gh api search/code --input body.json",
                "gh api graphql -f query=mutation{x}",
                "gh api -X GET graphql -f query=mutation{x}",
            ] {
                assert!(refused(&run(command)), "{kind}: {command}");
            }
        }
    }
}

mod guard_own_output {
    use std::fs;

    use serde_json::json;

    use crate::common::guardworld::{limits, refused, world, KINDS};

    fn tasks(session: &str) -> String {
        format!("/tmp/claude-1000/-proj/{session}/tasks/b1.output")
    }

    #[test]
    fn a_session_reads_its_own_saved_output_with_bash_and_not_a_siblings() {
        let (s, folder) = world();
        let claude = s.home().join(".claude");
        fs::create_dir_all(claude.join("projects/p/s1/tool-results")).expect("its tool-results");
        let own = claude.join("projects/p/s1/tool-results/big.txt");
        let sibling = claude.join("projects/p/s2/tool-results/big.txt");
        for kind in KINDS {
            let limits = limits(kind, &folder, &[]);
            let run = |command: &str| {
                let call = json!({"tool_name": "Bash", "tool_input": {"command": command},
                "cwd": folder, "session_id": "s1"});
                s.prw_with(
                    &[("TMPDIR", "/var/empty")],
                    &call.to_string(),
                    &["guard", &limits],
                )
            };
            for command in [
                format!("cat {}", own.display()),
                format!("head -n 5 {}", own.display()),
                format!("grep -n error {}", own.display()),
                format!("rg error {}", own.display()),
                format!("cat {}", tasks("s1")),
                format!("tail -n 20 {}", tasks("s1")),
                format!("grep -c error {}", tasks("s1")),
            ] {
                let said = run(&command);
                assert_eq!(said.code, 0, "{kind}: {command}: {}", said.err);
            }
            for command in [
                format!("cat {}", sibling.display()),
                format!("grep error {}", tasks("s2")),
                format!("cat {}", claude.join("settings.json").display()),
                format!("cat {}", claude.join("projects/p/s1/other.txt").display()),
                "cat /tmp/claude-1000/-proj/s1/other/b1.output".to_string(),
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
                let call = json!({"tool_name": name, "tool_input": {"file_path": tasks(session)},
                "cwd": folder, "session_id": "s1"});
                s.prw_with(
                    &[("TMPDIR", "/var/empty")],
                    &call.to_string(),
                    &["guard", &limits],
                )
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
    use crate::common::guardworld::{bash, limits, refused, world};
    use crate::common::World;

    fn github(w: &World) {
        let fields = json!({"headRefOid": "abc1234def5678", "reviewThreads": {"nodes": [thread("PRRT_me", "me", "rename it")]}});
        let prs = [(167, node(167, "me", "ORD-5 Add the thing", fields))];
        w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
        ]})
        .to_string(),
    );
    }

    #[test]
    fn a_session_writes_in_the_memory_folder_of_its_start_folder_and_nowhere_else_under_the_config()
    {
        let (s, folder) = world();
        let name: String = std::fs::canonicalize(&folder)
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
        let apart = tempfile_free(&s);
        let write = |path: String| {
            let call = json!({"tool_name": "Write", "tool_input": {"file_path": path, "content": "x"}, "cwd": folder});
            let guard = limits("fix", &folder, &[]);
            s.prw_with(
                &[("TMPDIR", apart.as_str())],
                &call.to_string(),
                &["guard", &guard],
            )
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

    fn tempfile_free(s: &testkit::Sandbox) -> String {
        let apart = s.root().join("apart");
        fs::create_dir_all(&apart).unwrap();
        apart.to_string_lossy().into_owned()
    }

    #[test]
    fn a_gh_api_read_with_a_pipe_in_its_quoted_filter_is_one_command_and_a_dollar_in_double_quotes_is_told_apart(
    ) {
        let (s, folder) = world();
        let guard = limits("review", &folder, &[]);
        let run = |command: &str| bash(&s, &guard, &folder, command);
        for allowed in [
            "gh api repos/o/r/pulls/1/comments --jq '.[] | .id'",
            "gh api repos/o/r/pulls/1/comments --jq \".[] | .id\"",
        ] {
            let told = run(allowed);
            assert_eq!(told.code, 0, "{allowed}: {}", told.err);
        }
        let piped = run("gh api repos/o/r/pulls/1/comments | grep y");
        assert!(
            refused(&piped) && piped.err.contains("no pipe"),
            "{}",
            piped.err
        );
        let dollar = run("gh api x --jq \".[] | select(.id == $n)\"");
        assert!(refused(&dollar), "{}", dollar.err);
        assert!(
            dollar.err.contains('$') && !dollar.err.contains("no pipe"),
            "{}",
            dollar.err
        );
    }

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
        let apart = tempfile_free(&s);
        let run = |tool: &str, input: serde_json::Value| {
            let call = json!({"tool_name": tool, "tool_input": input, "cwd": folder});
            s.prw_with(
                &[("TMPDIR", apart.as_str())],
                &call.to_string(),
                &["guard", &guard],
            )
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

mod guard_error_words {
    #[test]
    fn the_guards_errors_keep_their_words() {
        use prw_guard::Error;
        assert_eq!(Error::Refused("a line".into()).to_string(), "a line");
        assert_eq!(Error::KeptOff("kept off").to_string(), "kept off");
        assert_eq!(
            Error::Expands.to_string(),
            "a $ or backtick inside double quotes is expanded by the shell: use single quotes"
        );
        let unread = Error::from(std::io::Error::other("closed"));
        assert_eq!(unread.to_string(), "it could not read this call (closed)");
        let bad = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
        let said = bad.to_string();
        assert_eq!(
            Error::Call(bad).to_string(),
            format!("it could not read this call ({said})")
        );
        let bad = serde_json::from_str::<serde_json::Value>("[").unwrap_err();
        let said = bad.to_string();
        assert_eq!(
            Error::Limits(bad).to_string(),
            format!("its limits cannot be read ({said})")
        );
        let none = Error::NoKind {
            kind: "odd".into(),
            names: "a, b".into(),
        };
        assert_eq!(none.to_string(), "odd is no kind of session (a, b)");
    }
}

#[test]
fn a_build_session_checks_docker_and_looks_at_the_maven_settings_and_sockets() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);
    for command in [
        "docker info",
        "docker version",
        "docker info --format \"{{.ServerVersion}}\"",
        "ls ~/.m2/settings.xml /var/run/docker.sock ~/.docker/run/docker.sock",
        "stat /var/run/docker.sock",
    ] {
        let said = bash(&s, &build, &folder, command);
        assert_eq!(said.code, 0, "{command}: {}", said.err);
    }
    for command in [
        "docker run alpine",
        "docker ps",
        "docker info --format",
        "cat /var/run/docker.sock",
    ] {
        assert!(refused(&bash(&s, &build, &folder, command)), "{command}");
    }
    let review = limits("review", &folder, &[]);
    for command in ["docker info", "ls /var/run/docker.sock"] {
        assert!(refused(&bash(&s, &review, &folder, command)), "{command}");
    }
}

#[test]
fn a_build_session_looks_at_local_docker_images_and_changes_none() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);
    for command in [
        "docker image inspect apicurio/apicurio-registry:3.2.3 quay.io/apicurio/apicurio-registry:3.2.3 --format '{{.RepoTags}} {{.Id}} {{.Architecture}} {{.Created}} {{.RepoDigests}}'",
        "docker image inspect alpine",
        "docker image inspect -f '{{.Id}}' alpine",
        "docker inspect alpine",
        "docker inspect --format '{{.Architecture}}' alpine redis",
    ] {
        let said = bash(&s, &build, &folder, command);
        assert_eq!(said.code, 0, "{command}: {}", said.err);
    }
    for command in [
        "docker image rm alpine",
        "docker image inspect",
        "docker image inspect --format",
        "docker inspect",
        "docker run alpine",
    ] {
        assert!(refused(&bash(&s, &build, &folder, command)), "{command}");
    }
}

#[test]
fn the_docker_socket_spelled_in_full_is_looked_at_by_a_build_session() {
    let (s, folder) = world();
    let home = s.home().display().to_string();
    let full = format!("ls -la {home}/.docker/run/docker.sock");
    let build = limits("build", &folder, &[]);
    let said = bash(&s, &build, &folder, &full);
    assert_eq!(said.code, 0, "{}", said.err);
}

#[test]
fn a_build_session_runs_the_team_skills_cloudbeaver_query_and_nothing_else_of_python() {
    let (s, folder) = world();
    let script = "~/.claude/skills/ticket-workflow/cloudbeaver-query.py";
    let home = s.home().display().to_string();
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
fn a_build_session_removes_its_own_target_output_and_nothing_else() {
    let (s, folder) = world();
    for kind in ["build", "fix", "conflict", "check"] {
        let session = limits(kind, &folder, &[]);
        let run = |command: &str| bash(&s, &session, &folder, command);
        for command in [
            "rm -rf target/surefire-reports",
            "rm -r target/a target/b",
            "rm -f target/x.log",
            "rm -rf svc/target/classes",
        ] {
            let said = run(command);
            assert_eq!(said.code, 0, "{kind} {command}: {}", said.err);
        }
        for command in [
            "rm -rf ../x",
            "rm -rf src",
            "rm -rf target/../src",
            "rm -rf target",
            "rm -rf /etc/target/x",
            "rm target/x.log",
            "rm -rf",
            "rm -rf target/a src",
            "rm -rfv target/a",
        ] {
            assert!(refused(&run(command)), "{kind} {command}");
        }
    }
    let review = limits("review", &folder, &[]);
    assert!(refused(&bash(
        &s,
        &review,
        &folder,
        "rm -rf target/surefire-reports"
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
fn a_build_kind_may_wait_for_another_build_but_not_sleep() {
    let (s, folder) = world();
    for kind in KINDS {
        let limits = limits(kind, &folder, &[]);
        let run = bash(&s, &limits, &folder, "prw wait-build");
        let background = hook(
            &s,
            &limits,
            json!({"tool_name": "Bash", "tool_input": {"command": "prw wait-build", "run_in_background": true}, "cwd": folder}),
        );
        if ["fix", "conflict", "check", "build"].contains(&kind) {
            assert_eq!(run.code, 0, "{kind}: {}", run.err);
            assert_eq!(background.code, 0, "{kind} background: {}", background.err);
        } else {
            assert!(refused(&run), "{kind}: {}", run.err);
        }
    }
    let sleep = hook(
        &s,
        &limits("build", &folder, &[]),
        json!({"tool_name": "Bash", "tool_input": {"command": "sleep 180", "run_in_background": true}, "cwd": folder}),
    );
    assert!(refused(&sleep), "{}", sleep.err);
}

#[test]
fn a_review_session_permissions_include_git_range_diff() {
    let (s, _) = world();
    let permissions: Vec<String> = words(&s, "review")["permissions"]
        .as_array()
        .expect("permissions")
        .iter()
        .filter_map(|v| v.as_str().map(String::from))
        .collect();
    assert!(
        permissions.contains(&"Bash(git range-diff:*)".to_string()),
        "{permissions:?}"
    );
}

#[test]
fn plan_and_build_sessions_may_run_prw_decision_while_review_cannot() {
    let (s, folder) = world();
    for kind in ["plan", "build"] {
        let said = bash(
            &s,
            &limits(kind, &folder, &[]),
            &folder,
            r#"prw decision API-5964 "Follow the story""#,
        );
        assert_eq!(said.code, 0, "{kind}: {}", said.err);
    }
    let review = bash(
        &s,
        &limits("review", &folder, &[]),
        &folder,
        r#"prw decision API-5964 "Follow the story""#,
    );
    assert!(refused(&review), "{}", review.err);
}

#[test]
fn sed_in_place_names_edit_tool_and_is_info() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);
    fs::write(Path::new(&folder).join("a.txt"), "a\n").unwrap();

    let in_place = bash(&s, &build, &folder, "sed -i '' 's/a/b/' a.txt");
    assert!(refused(&in_place), "{}", in_place.err);
    assert!(in_place.err.contains("Edit tool"), "{}", in_place.err);
    let hint = nothing_to_add(&s, "sed -i");
    assert!(hint.contains("Edit tool"), "{hint}");

    let print = bash(&s, &build, &folder, "sed -n '1,5p' a.txt");
    assert_eq!(print.code, 0, "{}", print.err);

    let plain = bash(&s, &build, &folder, "sed 's/a/b/' a.txt");
    assert!(refused(&plain), "{}", plain.err);
    assert!(plain.err.contains("sed -n 'N,Mp'"), "{}", plain.err);
    let gap = refusal_record(&s, "sed 's/a/b/'");
    assert_eq!(gap["severity"], "warning", "{gap}");
}

#[test]
fn build_rm_in_ticket_folder_names_scratchpad_and_is_info() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);
    let ticket = s.home().join(".pr-watch/tickets/API-5992");
    fs::create_dir_all(&ticket).unwrap();
    fs::create_dir_all(Path::new(&folder).join("target/debug")).unwrap();

    let rm_ticket = bash(
        &s,
        &build,
        &folder,
        &format!("rm {}/x.tmp", ticket.display()),
    );
    assert!(refused(&rm_ticket), "{}", rm_ticket.err);
    assert!(rm_ticket.err.contains("scratchpad"), "{}", rm_ticket.err);
    let hint = nothing_to_add(&s, "rm ");
    assert!(hint.contains("scratchpad"), "{hint}");

    let rm_target = bash(&s, &build, &folder, "rm -rf target/debug");
    assert_eq!(rm_target.code, 0, "{}", rm_target.err);
}
