use crate::common::traced;
use prw_dev::guard::{Guard, RULES};
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};

fn bash(cmd: &str) -> Value {
    json!({"tool_name": "Bash", "tool_input": {"command": cmd}})
}

#[test]
fn stash_pop_is_refused_and_a_named_push_or_list_is_allowed() {
    assert!(Guard::refusal(&bash("git stash pop")).is_some());
    assert!(Guard::refusal(&bash("git -C x stash")).is_some());
    assert!(Guard::refusal(&bash("git stash push -u")).is_some());
    assert!(Guard::refusal(&bash("git stash push -m x")).is_none());
    assert!(Guard::refusal(&bash("git stash list")).is_none());
    assert!(Guard::refusal(&bash("git commit -m 'never git stash pop'")).is_none());
}

#[test]
fn pkill_that_matches_itself_is_refused() {
    assert!(Guard::refusal(&bash("pkill -f board-window/target/release/prw-dev")).is_some());
    let home = std::env::var("HOME").unwrap();
    assert!(Guard::refusal(&bash(&format!(
        "pkill -f '{home}/Workspace/pr-watch/dev/[b]oard-window/target/release/prw-dev'"
    )))
    .is_none());
}

#[test]
fn a_pkill_that_names_no_absolute_folder_is_refused() {
    let home = std::env::var("HOME").unwrap();
    assert!(Guard::refusal(&bash("pkill -f '[n]extest run --no-fail-fast'")).is_some());
    assert!(Guard::refusal(&bash(&format!(
        "pkill -f '{home}/Workspace/pr-watch-work.noindex/x/[t]arget'"
    )))
    .is_none());
    assert!(Guard::refusal(&bash("pgrep -f '[n]extest'")).is_none());
}

#[test]
fn a_pgrep_is_never_refused_by_pkill_self() {
    assert!(Guard::refusal(&bash(r#"pgrep -fl "[w]atchdog""#)).is_none());
    assert!(Guard::refusal(&bash("pgrep -fl watchdog")).is_none());
    assert!(Guard::refusal(&bash(r#"pgrep -fl "[w]atchdog" || echo watchdog down"#)).is_none());
    let said = Guard::refusal(&bash("pkill -f watchdog")).unwrap();
    assert!(said.starts_with("pkill-self"), "{said}");
    let home = std::env::var("HOME").unwrap();
    assert!(Guard::refusal(&bash(&format!("pkill -f '{home}/[w]atchdog'"))).is_none());
}

#[test]
fn the_airport_check_is_refused_and_the_curl_line_allowed() {
    assert!(Guard::refusal(&bash("networksetup -getairportnetwork en0")).is_some());
    assert!(Guard::refusal(&bash(
        "curl -sS -m 8 -o /dev/null -w \"%{http_code}\" https://h/api/v3/"
    ))
    .is_none());
}

#[test]
fn a_wide_glob_over_the_workspace_is_refused() {
    let home = std::env::var("HOME").unwrap();
    let wide = json!({"tool_name": "Glob", "tool_input": {"path": format!("{home}/Workspace/"), "pattern": "**/cargo-check*.log"}});
    assert!(Guard::refusal(&wide).is_some());
    let narrow = json!({"tool_name": "Glob", "tool_input": {"path": format!("{home}/Workspace/pr-watch/dev/sessions"), "pattern": "**/*.log"}});
    assert!(Guard::refusal(&narrow).is_none());
    assert!(Guard::refusal(&bash("ls ~/Workspace/**/x.log")).is_some());
}

#[test]
fn a_wide_glob_over_the_builds_volume_is_refused() {
    let wide = json!({"tool_name": "Glob", "tool_input": {"path": "/Volumes/prw-work/", "pattern": "**/*.log"}});
    assert!(Guard::refusal(&wide).is_some());
    let narrow = json!({"tool_name": "Glob", "tool_input": {"path": "/Volumes/prw-work/pr-watch-work.noindex/dev/src", "pattern": "**/*.rs"}});
    assert!(Guard::refusal(&narrow).is_none());
}

#[test]
fn an_edit_of_a_queue_file_is_refused() {
    let edit = |p: &str| json!({"tool_name": "Edit", "tool_input": {"file_path": p}});
    let said = Guard::refusal(&edit("/x/pr-watch/dev/queue/tools/a.json")).unwrap();
    for verb in [
        "queuedir replace ",
        "replace-part",
        "drop-part",
        "queue-add",
    ] {
        assert!(said.contains(verb), "{verb} missing in {said}");
    }
    assert!(Guard::refusal(&edit("/x/pr-watch/dev/README.md")).is_none());
}

#[test]
fn an_agent_without_a_model_is_refused() {
    let agent = |i: Value| json!({"tool_name": "Agent", "tool_input": i});
    assert!(Guard::refusal(&agent(json!({"subagent_type": "general-purpose"}))).is_some());
    assert!(Guard::refusal(&agent(json!({"prompt": "x"}))).is_some());
    assert!(Guard::refusal(&agent(json!({"subagent_type": "work", "model": "sonnet"}))).is_none());
    assert!(Guard::refusal(&agent(json!({"subagent_type": "fork"}))).is_none());
    assert!(
        Guard::refusal(&agent(
            json!({"subagent_type": "item", "model": "opus", "effort": "high"})
        ))
        .is_none(),
        "the item agent runs on the Settings' plan model"
    );
}

#[test]
fn a_general_purpose_or_plan_agent_is_sent_to_the_work_agent_whose_file_caps_turns() {
    let agent = |i: Value| json!({"tool_name": "Agent", "tool_input": i});
    for kind in [None, Some("general-purpose"), Some("Plan")] {
        for turns in [None, Some(20)] {
            let mut input = json!({"model": "sonnet"});
            if let Some(k) = kind {
                input["subagent_type"] = json!(k);
            }
            if let Some(t) = turns {
                input["max_turns"] = json!(t);
            }
            let said = Guard::refusal(&agent(input)).unwrap();
            assert!(
                said.starts_with("agent-turns:"),
                "{kind:?} {turns:?}: {said}"
            );
            assert!(
                said.contains("subagent_type work") && said.contains("60"),
                "{kind:?} {turns:?}: {said}"
            );
        }
    }
    for kind in ["work", "build", "dig", "item", "mockup", "fork", "Explore"] {
        assert!(
            Guard::refusal(&agent(json!({
                "subagent_type": kind,
                "model": "sonnet"
            })))
            .is_none(),
            "{kind}"
        );
    }
    let denied = agent(json!({"subagent_type": "general-purpose", "model": "sonnet"}));
    let ((), lines) = traced("agent-turns-verdict", || {
        Guard::checked(&denied);
    });
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].name, "hook");
    assert_eq!(lines[0].fields.get("rule"), Some(&json!("agent-turns")));
}

#[test]
fn an_agent_at_max_runs_only_on_fable() {
    let agent = |i: Value| json!({"tool_name": "Agent", "tool_input": i});
    let said = Guard::refusal(&agent(
        json!({"subagent_type": "dig", "model": "opus", "effort": "max"}),
    ))
    .unwrap();
    assert!(
        said.contains("Fable at high")
            && said.contains("Research that would need max")
            && said.contains("Opus at xhigh"),
        "{said}"
    );
    assert!(said.contains("DECISIONS \"The dev chat's agents run on Sonnet; a plan that needs max runs on Fable at high, and research on Opus at xhigh\""), "{said}");
    assert!(Guard::refusal(&agent(json!({"subagent_type": "mockup", "effort": "max"}))).is_some());
    assert!(Guard::refusal(&agent(
        json!({"subagent_type": "dig", "model": "fable", "effort": "max"})
    ))
    .is_none());
    assert!(Guard::refusal(&agent(
        json!({"subagent_type": "dig", "model": "opus", "effort": "high"})
    ))
    .is_none());
    assert!(Guard::refusal(&agent(json!({"subagent_type": "fork", "effort": "max"}))).is_none());
}

#[test]
fn the_binary_exits_2_with_the_reason_and_lists_its_rules() {
    let exe = env!("CARGO_BIN_EXE_dev-guard");
    let mut child = Command::new(exe)
        .env("PR_WATCH_TOOLS", env!("CARGO_TARGET_TMPDIR"))
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(bash("git stash pop").to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("stash"));
    let list = Command::new(exe).arg("--list").output().unwrap();
    let printed = String::from_utf8_lossy(&list.stdout);
    let names: Vec<&str> = printed
        .lines()
        .filter_map(|line| line.split_once(": ").map(|(name, _)| name))
        .collect();
    let rules: Vec<&str> = RULES.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, rules);
    assert!(!printed.contains("build-load"));
    for gone in [
        "quiz-decisions",
        "quiz-away",
        "quiz-png",
        "quiz-words",
        "relative-link",
        "worker-quiz",
    ] {
        assert!(!printed.contains(gone), "{gone} is back");
    }
}

#[test]
fn a_bare_stdin_script_is_refused_and_a_fed_one_allowed() {
    assert!(Guard::refusal(&bash("cd x; python3 - 2>/dev/null; cat > /tmp/a.md")).is_some());
    assert!(Guard::refusal(&bash("node -")).is_some());
    assert!(Guard::refusal(&bash("python3 - <<'EOF'\nprint(1)\nEOF")).is_none());
    assert!(Guard::refusal(&bash("cat a.py | python3 -")).is_none());
    assert!(Guard::refusal(&bash("grep -n - file")).is_none());
}

#[test]
fn an_rm_with_a_glob_needs_nullglob() {
    let bash = |c: &str| json!({"tool_name": "Bash", "tool_input": {"command": c}});
    let past = r#"for f in $(find . -name '*.md'); do n=$(basename $f .md); rm -f "$f" images/"$n"-*; done"#;
    assert!(Guard::refusal(&bash(past)).unwrap().contains("nullglob"));
    assert!(Guard::refusal(&bash(&format!("setopt nullglob; {past}"))).is_none());
    assert!(Guard::refusal(&bash("rm -f images/a-*(N)")).is_none());
    assert!(Guard::refusal(&bash("rm -f a.md b.md")).is_none());
    assert!(Guard::refusal(&bash("grep -r 'x*' . | wc -l")).is_none());
    assert!(Guard::refusal(&bash("rm -f out/*")).is_none());
    assert!(Guard::refusal(&bash("rm -f out/*; ./gen out")).is_none());
    assert!(Guard::refusal(&bash("rm -f out/* && ./gen out"))
        .unwrap()
        .contains("nullglob"));
    assert!(Guard::refusal(&bash("cat > note.md <<'EOF'\nrm -f a* b*\nEOF")).is_none());
}

#[test]
fn a_pipe_into_tail_or_head_whose_exit_is_used_is_refused() {
    let past_and = "prw writing check /tmp/x.md 2>&1 | tail -3 && cat /tmp/x.md >> decisions/a.md";
    let past_status = r#"dev/board-window/target/release/prw-dev run usage --gate 2>&1 | tail -3; echo "exit $?""#;
    assert!(Guard::refusal(&bash(past_and))
        .unwrap()
        .contains("pipe-exit"));
    assert!(Guard::refusal(&bash(past_status))
        .unwrap()
        .contains("pipe-exit"));
    assert!(Guard::refusal(&bash("make test | head -5 || echo failed")).is_some());
    assert!(Guard::refusal(&bash("cargo check 2>&1 | grep error | head -40 && echo ok")).is_some());
    assert!(Guard::refusal(&bash("prw writing check /tmp/x.md 2>&1 | tail -3\necho $?")).is_some());
    assert!(Guard::refusal(&bash("git log --oneline | head -3; date")).is_none());
    assert!(Guard::refusal(&bash("git fetch -q origin main 2>&1 | tail -2; git status")).is_none());
    assert!(Guard::refusal(&bash(r#"cmd > /dev/null 2>&1; echo "exit $?""#)).is_none());
    assert!(Guard::refusal(&bash("tail -5 file && echo ok")).is_none());
    assert!(Guard::refusal(&bash(
        "gh run view 1 --log-failed 2>&1 | tail -n 60 || true"
    ))
    .is_none());
    assert!(Guard::refusal(&bash(
        "cargo check 2>&1 | head -40; cargo fmt --check; echo fmt $?"
    ))
    .is_none());
    assert!(Guard::refusal(&bash("git status --short | head && git checkout -B x")).is_none());
    assert!(Guard::refusal(&bash("rg -n foo src/ | head -n 40 && echo ok")).is_none());
    assert!(Guard::refusal(&bash(
        "git -C /r tag --contains abc | head -3 && git -C /r tag --contains def | head -3"
    ))
    .is_none());
    assert!(Guard::refusal(&bash("grep -rn foo . | head -n 30 || echo none")).is_none());
    assert!(Guard::refusal(&bash(
        "jq -r '.[]' a.json 2>/dev/null | head -n 60 || head -c 800 a.json"
    ))
    .is_none());
    assert!(Guard::refusal(&bash(
        "lsof +D /tmp/dir 2>/dev/null | head -n 40 && echo ok"
    ))
    .is_none());
    assert!(Guard::refusal(&bash("git ls-remote origin | head -n 30 && echo ok")).is_none());
    assert!(Guard::refusal(&bash(
        "tmux has-session -t s 2>/dev/null && tmux capture-pane -pt s | tail -n 12 || echo done"
    ))
    .is_none());
    assert!(Guard::refusal(&bash(
        "dev/board-window/target/release/prw-dev run progress --json | head -c 2000 && echo ok"
    ))
    .is_none());
    assert!(Guard::refusal(&bash(
        "dev/board-window/target/release/prw-dev run status | tail -n 15 && echo ok"
    ))
    .is_none());
    assert!(Guard::refusal(&bash(
        "prw-dev run next bugs 2>/dev/null | head -20 || true; tail -3 a.log"
    ))
    .is_none());
    assert!(Guard::refusal(&bash("found=$(grep -rl foo . | head -1 || true)")).is_none());
    assert!(Guard::refusal(&bash("df -h / | tail -1 && cargo nextest run")).is_none());
    assert!(Guard::refusal(&bash("du -sh target | tail -1 && echo ok")).is_none());
    assert!(Guard::refusal(&bash("git worktree list | head -50 && git count-objects")).is_none());
    assert!(Guard::refusal(&bash(
        "set -o pipefail; cargo check 2>&1 | tail -20 && echo ok"
    ))
    .is_none());
    assert!(Guard::refusal(&bash(
        "setopt pipefail; cargo check 2>&1 | tail -20 && echo ok"
    ))
    .is_none());
    assert!(Guard::refusal(&bash(
        "git worktree add -b x /tmp/x origin/main 2>&1 | tail -2 && echo ok"
    ))
    .is_some());
    assert!(Guard::refusal(&bash(
        "s=$(find raw/Users -type d -name samples | head -1) && cp $s/* samples/"
    ))
    .is_none());
    assert!(Guard::refusal(&bash("(git status --short | head -5) && echo ok")).is_none());
    assert!(Guard::refusal(&bash("s=$(cargo test 2>&1 | tail -5) && echo ok")).is_some());
    assert!(Guard::refusal(&bash(
        "git log --oneline $(git merge-base a origin/main)..a | head -8 && echo ok"
    ))
    .is_none());
    assert!(Guard::refusal(&bash(
        "tail -n 30 a.json 2>/dev/null || tail -n 30 b.json 2>/dev/null || find . -name a.json"
    ))
    .is_none());
    assert!(Guard::refusal(&bash("git stash list | head -5 && git diff HEAD")).is_none());
    assert!(Guard::refusal(&bash(
        "t=$(git merge-tree --write-tree origin/main origin/x | head -n 1) && echo $t"
    ))
    .is_none());
    assert!(Guard::refusal(&bash("pbpaste | head -n 3 && pbpaste | wc -l")).is_none());
    assert!(Guard::refusal(&bash("sips -g pixelHeight a.png | tail -1 && echo ok")).is_none());
}

#[test]
fn a_forced_worktree_removal_is_refused_and_a_plain_one_allowed() {
    let past = "git worktree remove --force ../pr-watch-work.noindex/pipe-exit";
    let said = Guard::refusal(&bash(past)).unwrap();
    assert!(
        said.contains("worktree-force")
            && said.contains("prw-dev run target-sweep drop <path>")
            && said.contains("files left"),
        "{said}"
    );
    assert!(Guard::refusal(&bash("git worktree remove -f ../x")).is_some());
    assert!(Guard::refusal(&bash("git -C /r worktree remove ../x --force")).is_some());
    assert!(Guard::refusal(&bash(
        "git worktree remove ../pr-watch-work.noindex/pipe-exit"
    ))
    .is_none());
    assert!(Guard::refusal(&bash("git worktree add -f ../x b")).is_none());
    assert!(Guard::refusal(&bash(
        "git branch -d x && git commit -m 'no git worktree remove --force'"
    ))
    .is_none());
}

#[test]
fn an_edit_in_the_new_queue_place_is_refused() {
    let home = std::env::var("HOME").unwrap();
    for path in [
        format!("{home}/.pr-watch-dev/queue/tools/x.json"),
        "/clone/dev/queue/tools/x.json".to_string(),
    ] {
        let hook = json!({"tool_name": "Edit", "tool_input": {"file_path": path}});
        assert!(
            Guard::refusal(&hook).is_some_and(|why| why.starts_with("queue-edit")),
            "{path}"
        );
    }
}

fn agy(name: &str, args: &Value) -> Value {
    json!({"toolCall": {"name": name, "args": args}})
}

#[test]
fn agy_payload_shape_refuses_same_calls_as_claude() {
    let home = std::env::var("HOME").unwrap();
    assert_eq!(
        Guard::refusal(&bash("git stash pop")),
        Guard::refusal(&agy(
            "run_command",
            &json!({"CommandLine": "git stash pop"})
        ))
    );
    assert_eq!(
        Guard::refusal(
            &json!({"tool_name": "Glob", "tool_input": {"path": format!("{home}/Workspace/"), "pattern": "**/*"}})
        ),
        Guard::refusal(&agy(
            "find_by_name",
            &json!({"SearchDirectory": format!("{home}/Workspace/"), "Pattern": "**/*"})
        ))
    );
    assert_eq!(
        Guard::refusal(
            &json!({"tool_name": "Edit", "tool_input": {"file_path": "/clone/dev/queue/tools/x.json"}})
        ),
        Guard::refusal(&agy(
            "edit_file",
            &json!({"Path": "/clone/dev/queue/tools/x.json"})
        ))
    );
    assert_eq!(
        Guard::refusal(
            &json!({"tool_name": "Write", "tool_input": {"file_path": "/clone/dev/queue/tools/x.json"}})
        ),
        Guard::refusal(&agy(
            "write_file",
            &json!({"Path": "/clone/dev/queue/tools/x.json"})
        ))
    );
    assert_eq!(
        Guard::refusal(
            &json!({"tool_name": "Agent", "tool_input": {"subagent_type": "general-purpose"}})
        ),
        Guard::refusal(&agy(
            "invoke_subagent",
            &json!({"TypeName": "general-purpose"})
        ))
    );
}

#[test]
fn dev_guard_prints_json_and_exits_zero_for_agy() {
    let bin = env!("CARGO_BIN_EXE_dev-guard");
    let run = |payload: Value| {
        let mut child = Command::new(bin)
            .env("PR_WATCH_TOOLS", env!("CARGO_TARGET_TMPDIR"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(payload.to_string().as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    };
    let deny = run(agy("run_command", &json!({"CommandLine": "git stash pop"})));
    assert_eq!(deny.status.code(), Some(0));
    let out: Value = serde_json::from_slice(&deny.stdout).unwrap();
    assert_eq!(out["decision"], "deny");
    assert!(out["reason"].as_str().is_some_and(|r| r.contains("stash")));

    let allow = run(agy("run_command", &json!({"CommandLine": "git status"})));
    assert_eq!(allow.status.code(), Some(0));
    let out: Value = serde_json::from_slice(&allow.stdout).unwrap();
    assert_eq!(out["decision"], "allow");
}

#[test]
fn a_guard_verdict_writes_a_hook_span_with_its_rule() {
    let mut denied = bash("git stash pop");
    denied["session_id"] = json!("s1");
    let ((), lines) = traced("guard-verdict", || {
        Guard::checked(&denied);
        Guard::checked(&bash("git status"));
    });
    let fields: Vec<Value> = lines
        .iter()
        .map(|line| {
            assert_eq!(line.name, "hook");
            Value::Object(line.fields.clone())
        })
        .collect();
    assert_eq!(
        fields,
        [
            json!({"hook": "guard", "tool": "Bash", "sid": "s1", "verdict": "deny", "rule": "stash"}),
            json!({"hook": "guard", "tool": "Bash", "verdict": "allow"}),
        ]
    );
}

#[test]
fn a_hook_span_adds_under_2_ms_to_the_guard() {
    let hook = bash("git status");
    let runs = || {
        let start = std::time::Instant::now();
        for _ in 0..200 {
            assert_eq!(Guard::checked(&hook), None);
        }
        start.elapsed() / 200
    };
    runs();
    let bare = runs();
    let (with_span, lines) = traced("guard-cost", runs);
    assert_eq!(lines.len(), 200);
    let added = with_span.saturating_sub(bare);
    println!("a hook span adds {added:?}");
    assert!(added.as_micros() < 2000, "{added:?}");
}

#[test]
fn a_wait_loop_without_a_time_limit_is_refused() {
    let until = "until grep -q done push.log; do sleep 10; done";
    let said = Guard::refusal(&bash(until)).unwrap();
    assert!(
        said.starts_with("wait-loop:")
            && said.contains("timeout 170 zsh -c 'until <check>; do sleep 10; done'"),
        "{said}"
    );
    assert!(Guard::refusal(&bash("while ! test -f done.flag; do sleep 5; done")).is_some());
    assert!(Guard::refusal(&bash(
        "timeout 170 zsh -c 'until grep -q done push.log; do sleep 10; done'"
    ))
    .is_none());
    assert!(Guard::refusal(&bash(
        "timeout 170 zsh -c 'while ! test -f done.flag; do sleep 5; done'"
    ))
    .is_none());
    assert!(Guard::refusal(&bash("for i in {1..17}; do sleep 10; done")).is_none());
    assert!(Guard::refusal(&bash("while read -r line; do echo \"$line\"; done")).is_none());
    assert!(Guard::refusal(&bash(".claude/skills/mode/watch.sh 600")).is_none());
    let bg =
        json!({"tool_name": "Bash", "tool_input": {"command": until, "run_in_background": true}});
    assert!(Guard::refusal(&bg).is_some_and(|why| why.starts_with("wait-loop:")));
    assert!(Guard::refusal(&bash(
        "end=$(( $(date +%s) + 1200 )); while [ $(date +%s) -lt $end ]; do sleep 20; done"
    ))
    .is_none());
    assert!(Guard::refusal(&bash(
        "end=$(( $(date +%s) + 1200 )); until test -f ok; do [ $(date '+%s') -ge $end ] && exit 0; sleep 20; done"
    ))
    .is_none());
    assert!(Guard::refusal(&bash("while [ $SECONDS -lt 170 ]; do sleep 10; done")).is_none());
    assert!(Guard::refusal(&bash(
        "while kill -0 12345; do echo \"$(date +%H:%M)\"; sleep 10; done"
    ))
    .is_some_and(|why| why.starts_with("wait-loop:")));
}

#[test]
fn a_wait_loop_inside_timeout_shell_command_is_allowed() {
    for cmd in [
        "timeout 580 zsh -c 'sleep 5; while pgrep -f \"cargo nextes[t]\" >/dev/null; do sleep 10; done'",
        "timeout 5400 zsh -c 'q=queue.log; until grep -q done $q; do sleep 20; done'",
        "timeout 1800 bash -c \"n=0; until test -f ok; do sleep 5; done\"",
    ] {
        assert!(Guard::refusal(&bash(cmd)).is_none(), "{cmd}");
    }
    assert!(Guard::refusal(&bash(
        "timeout 10 zsh -c 'echo hi'; while true; do sleep 5; done"
    ))
    .is_some_and(|why| why.starts_with("wait-loop:")));
}

#[test]
fn a_heredoc_body_does_not_trigger_wait_loop() {
    let md_heredoc = "cat > item.md <<'EOF'\nwhile the window is not seen, events do not wake it\nno sleep, done\nEOF";
    assert!(Guard::refusal(&bash(md_heredoc)).is_none());

    let py_then_for = "cat > tot.py <<'E'\nwhile time.time() < 540:\n    time.sleep(0.4)\nE\nfor i in 1 2 3; do sleep 10; done";
    assert!(Guard::refusal(&bash(py_then_for)).is_none());

    let tabbed = "cat <<-EOF\n\twhile true; do sleep 1; done\n\tEOF";
    assert!(Guard::refusal(&bash(tabbed)).is_none());

    let after = "cat > a.txt <<'EOF'\nhello\nEOF\nuntil test -f ok; do sleep 5; done";
    assert!(Guard::refusal(&bash(after)).is_some_and(|why| why.starts_with("wait-loop:")));

    let herestring = "grep -q x <<< \"foo\"\nuntil test -f ok; do sleep 5; done";
    assert!(Guard::refusal(&bash(herestring)).is_some_and(|why| why.starts_with("wait-loop:")));
}

#[test]
fn a_long_sleep_poll_is_refused() {
    for cmd in [
        "sleep 30",
        "sleep 60 && tail -20 /tmp/claude-1",
        "sleep 30.5",
        "sleep 1m",
        "for i in 1 2 3; do sleep 45; done",
        "FOO=1 sleep 30",
    ] {
        let said = Guard::refusal(&bash(cmd)).unwrap();
        assert!(said.starts_with("sleep-poll:"), "{cmd}: {said}");
    }
    for cmd in [
        "sleep 29",
        "sleep 0.5",
        "sleep 10",
        "timeout 170 zsh -c 'until test -f ok; do sleep 30; done'",
        "cat <<'EOF'\nsleep 60\nEOF",
        "git commit -m 'no sleep 60'",
        "grep 'sleep 60' a.sh",
    ] {
        assert!(Guard::refusal(&bash(cmd)).is_none(), "{cmd}");
    }
    assert!(Guard::refusal(&bash("until test -f ok; do sleep 60; done"))
        .is_some_and(|why| why.starts_with("wait-loop:")));
}

#[test]
fn command_wrappers_paths_and_backslash_prefixes_do_not_bypass_guard() {
    for cmd in [
        r"\git stash pop",
        "/usr/bin/git stash pop",
        "env git stash pop",
        "env -i FOO=1 /usr/bin/git stash pop",
        "command git stash pop",
        "command -p git stash pop",
        "exec git stash pop",
        "exec -a g /usr/bin/git stash pop",
        "nohup git stash pop",
        "nohup env command /usr/bin/git worktree remove --force ../x",
        "FOO=1 git stash pop",
        r"\pkill -f watchdog",
        "/usr/bin/pkill -f watchdog",
        "env pkill -f watchdog",
        "nohup /bin/sleep 30",
        "env sleep 45",
        r"\sleep 30",
    ] {
        assert!(Guard::refusal(&bash(cmd)).is_some(), "bypassed: {cmd}");
    }
    assert!(Guard::refusal(&bash("command -v git")).is_none());
}

#[test]
fn two_token_git_global_flags_do_not_bypass_guard() {
    for cmd in [
        "git --git-dir /x/repo stash pop",
        "git --work-tree /x/repo stash pop",
        "git --namespace foo stash pop",
        "git --super-prefix bar/ stash pop",
        "git --config-env foo=BAR stash pop",
        "git --git-dir /x/repo worktree remove --force ../y",
        "git --work-tree /x/repo worktree remove -f ../y",
        "git --git-dir status push | tail -1 && echo ok",
        "git --work-tree status commit -m x | head -1 && echo ok",
        "git --namespace status push | tail -1 && echo ok",
        "git --super-prefix status push | tail -1 && echo ok",
        "git --config-env status push | tail -1 && echo ok",
        "git --git-dir /x/repo push | tail -1 && echo ok",
        "git --work-tree /x/repo commit -m x | tail -1 && echo ok",
    ] {
        assert!(Guard::refusal(&bash(cmd)).is_some(), "bypassed: {cmd}");
    }
    assert!(Guard::refusal(&bash("git --git-dir /x/repo status | head -5 && echo ok")).is_none());
}

#[test]
fn queue_edit_refuses_all_write_tools_and_shell_redirects() {
    let queue_path = "/Users/u/.pr-watch-dev/queue/tools/x.json";
    for (tool, key) in [
        ("Edit", "file_path"),
        ("Write", "file_path"),
        ("MultiEdit", "file_path"),
        ("NotebookEdit", "notebook_path"),
        ("edit_file", "Path"),
        ("write_file", "Path"),
        ("write_to_file", "TargetFile"),
        ("replace_file_content", "TargetFile"),
        ("multi_replace_file_content", "TargetFile"),
        ("sed_file", "Path"),
    ] {
        let claude = json!({"tool_name": tool, "tool_input": {key: queue_path}});
        assert!(
            Guard::refusal(&claude).is_some_and(|why| why.starts_with("queue-edit:")),
            "claude tool {tool} ({key}) bypassed queue-edit"
        );
        let agy_call = agy(tool, &json!({key: queue_path}));
        assert!(
            Guard::refusal(&agy_call).is_some_and(|why| why.starts_with("queue-edit:")),
            "agy tool {tool} ({key}) bypassed queue-edit"
        );
    }
    for cmd in [
        "echo '{}' > ~/.pr-watch-dev/queue/tools/x.json",
        "echo '{}' >> ~/.pr-watch-dev/queue/items/x.md",
        "echo '{}' >| ~/.pr-watch-dev/queue/tools/x.json",
        "cat > dev/queue/tools/x.json <<'EOF'\n{}\nEOF",
        "echo '{}' | tee ~/.pr-watch-dev/queue/tools/x.json",
        "sed -i '' 's/a/b/' ~/.pr-watch-dev/queue/items/x.md",
        "q=~/.pr-watch-dev/queue/tools/x.json; echo '{}' > \"$q\"",
        "cp /x/a.json ~/.pr-watch-dev/queue/tools/x.json",
        "mv /x/a.json ~/.pr-watch-dev/queue/tools/x.json",
        "rm ~/.pr-watch-dev/queue/tools/x.json",
    ] {
        assert!(
            Guard::refusal(&bash(cmd)).is_some_and(|why| why.starts_with("queue-edit:")),
            "shell write bypassed queue-edit: {cmd}"
        );
    }
    for allowed in [
        "cat ~/.pr-watch-dev/queue/tools/x.json",
        "cat ~/.pr-watch-dev/queue/tools/x.json > /x/copy.json",
        "cp ~/.pr-watch-dev/queue/tools/x.json /x/copy.json",
        "prw-dev run queuedir replace tools x /x/new.md",
        "cat > notes.md <<'EOF'\necho hi > ~/.pr-watch-dev/queue/tools/x.json\nEOF",
    ] {
        assert!(
            Guard::refusal(&bash(allowed)).is_none(),
            "legitimate command refused: {allowed}"
        );
    }
}
