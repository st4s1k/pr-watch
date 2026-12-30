use std::path::Path;

use prw_core::cli::Cli;
use prw_types::{ConversationId, System};
use serde_json::json;

use crate::error::{Fault, Reason};
use crate::refused::Refused;
use crate::world::{
    agy_hook, bash, bash_placed, hook, limits, nothing_to_add, raw_hook, raw_hook_panicking,
    records, refusal_record, refusal_records, refused, week_records, world,
};
use crate::Error;

#[test]
fn a_refused_git_grep_o_is_info_with_week_count() {
    let (s, folder) = world();
    let conflict = limits("conflict", &folder, &[]);

    let grep_o = bash(&s, &conflict, &folder, "git grep -O vim x");
    assert!(refused(&grep_o), "{}", grep_o.err);
    assert!(grep_o.err.contains("-O"), "{}", grep_o.err);
    let rec = refusal_record(&s, "git grep");
    assert_eq!(rec.severity, "info");
    assert_eq!(rec.reason, "missing git grep -O");

    let stash = bash(&s, &conflict, &folder, "git stash");
    assert!(refused(&stash), "{}", stash.err);
    let gap = refusal_record(&s, "git stash");
    assert_eq!(gap.severity, "info");
    assert_eq!(gap.reason, "unproved");
}

#[test]
fn a_prw_read_form_it_does_not_take_is_info_with_nothing_to_add() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);

    let wrong = bash(&s, &review, &folder, "pr-watch read foo x");
    assert!(refused(&wrong), "{}", wrong.err);
    assert!(wrong.err.contains("pr-watch read takes"), "{}", wrong.err);
    let step = nothing_to_add(&s, "pr-watch read foo");
    assert!(
        step.answer.contains("pr-watch read takes"),
        "{}",
        step.answer
    );
    assert_eq!(refusal_records(&s), 1);
}

#[test]
fn a_refused_read_of_claudes_shared_temp_folder_is_info() {
    let (s, folder) = world();
    let root = prw_core::cli::claude::Claude::own_temp_root();
    let parent = root.parent().unwrap().to_path_buf();
    let fix = json!({"kind": "fix", "folders": [folder, parent], "jira_keys": []}).to_string();
    let root_cmd = crate::world::bash_path(&root.to_string_lossy());
    let find = format!("find {root_cmd}");
    let ls = format!("ls {root_cmd}/other/scratchpad");
    for command in [&format!("{find} -maxdepth 4 -name '*.md'"), &ls] {
        let read = bash(&s, &fix, &folder, command);
        assert!(refused(&read), "{command}: {}", read.err);
        assert!(
            read.err.contains("read only your own scratchpad"),
            "{command}: {}",
            read.err
        );
    }
    let step = nothing_to_add(&s, &find);
    assert_eq!(step.reason, "kept off");
}

#[test]
fn a_refused_gh_is_info_and_names_pr_watch_read_words() {
    let (s, folder) = world();
    for kind in ["build", "fix"] {
        let view = bash(&s, &limits(kind, &folder, &[]), &folder, "gh pr view 12");
        assert!(refused(&view), "{kind}: {}", view.err);
        assert!(
            view.err
                .contains("gh stays off. Read GitHub with PR Watch's read words"),
            "{kind}: {}",
            view.err
        );
    }
    let step = nothing_to_add(&s, "gh pr view 12");
    assert_eq!(step.reason, "kept off");
    assert!(step.answer.contains("read words"), "{}", step.answer);
    assert_eq!(refusal_records(&s), 2);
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
    let step = nothing_to_add(&s, "grep -nE");
    assert_eq!(step.reason, "quotes");
    assert!(step.answer.contains("use single quotes"), "{}", step.answer);
    assert_eq!(refusal_records(&s), 1);

    let subshell = bash(&s, &fix, &folder, "(cat build.log)");
    assert!(refused(&subshell), "{}", subshell.err);
    nothing_to_add(&s, "(cat build.log)");
}

#[test]
fn a_step_refused_for_its_shell_form_is_info_and_a_step_no_list_has_a_warning() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);

    let subshell = bash(&s, &review, &folder, "(ls)");
    assert!(refused(&subshell), "{}", subshell.err);
    assert!(subshell.err.contains("subshell"), "{}", subshell.err);
    let step = nothing_to_add(&s, "(ls)");
    assert_eq!(step.reason, "shell");

    let open = bash(&s, &review, &folder, "pr-watch read code orders 'a");
    assert!(refused(&open), "{}", open.err);
    assert!(open.err.contains("a quote is not closed"), "{}", open.err);
    let step = nothing_to_add(&s, "pr-watch read code orders 'a");
    assert_eq!(step.reason, "shell");

    let quoted = bash(&s, &review, &folder, "pr-watch read code orders 'a|b'");
    assert_eq!(quoted.code, 0, "{}", quoted.err);

    let jq = bash(&s, &review, &folder, "jq x");
    assert!(refused(&jq), "{}", jq.err);
    let gap = refusal_record(&s, "jq x");
    assert_eq!(gap.severity, "info");
    assert_eq!(gap.reason, "missing jq");
}

#[test]
fn a_refused_curl_is_info_and_names_pr_watch_read_words() {
    let (s, folder) = world();
    for kind in ["plan", "review"] {
        let curl = bash(
            &s,
            &limits(kind, &folder, &[]),
            &folder,
            "curl -s -m 15 https://example.com/api/v1/query",
        );
        assert!(refused(&curl), "{kind}: {}", curl.err);
        assert!(curl.err.contains("read words"), "{kind}: {}", curl.err);
    }
    let step = nothing_to_add(&s, "curl -s");
    assert!(step.answer.contains("read words"), "{}", step.answer);
    assert_eq!(refusal_records(&s), 2);
}

#[test]
fn a_refused_mkdir_outside_own_folders_is_info() {
    let (s, folder) = world();
    let outside = bash(
        &s,
        &limits("build", &folder, &[]),
        &folder,
        "mkdir -p /etc/readiness/x",
    );
    assert!(refused(&outside), "build: {}", outside.err);
    let review = bash(
        &s,
        &crate::world::limits_full(&s, "review"),
        &folder,
        &format!("mkdir -p {}/docs/readiness/x", crate::world::read_dir()),
    );
    assert!(refused(&review), "review: {}", review.err);
    let rec = refusal_record(&s, "mkdir -p");
    assert_eq!(rec.severity, "info");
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
        let step = nothing_to_add(&s, &format!("{kind} session: git fetch"));
        assert_eq!(step.reason, "kept off");
    }
    assert_eq!(refusal_records(&s), 3, "one record per kind");
}

#[test]
fn a_refused_cp_in_part_4_is_info() {
    let (s, folder) = world();
    let outside = crate::world::outside_dir();
    let cp = bash(
        &s,
        &limits("fix", &folder, &[]),
        &folder,
        &format!("cp a.sh {outside}/x/a.sh"),
    );
    assert!(refused(&cp), "{}", cp.err);
    let rec = refusal_record(&s, "fix session: cp");
    assert_eq!(rec.severity, "info");
}

#[test]
fn a_refused_git_option_that_writes_a_file_is_info() {
    let (s, folder) = world();
    let outside = crate::world::outside_dir();
    let show = bash(
        &s,
        &limits("fix", &folder, &[]),
        &folder,
        &format!("git show HEAD~1:a.sh --output={outside}/old.sh"),
    );
    assert!(refused(&show), "{}", show.err);
    assert!(show.err.contains("outside"), "{}", show.err);
    let rec = refusal_record(&s, "fix session: git show");
    assert_eq!(rec.severity, "info");

    let unlisted = bash(
        &s,
        &limits("fix", &folder, &[]),
        &folder,
        "git show HEAD~1:a.sh --ext-diff",
    );
    assert!(refused(&unlisted), "{}", unlisted.err);
    assert!(unlisted.err.contains("--ext-diff"), "{}", unlisted.err);
    let weeks = week_records(&s);
    assert_eq!(weeks.len(), 1, "{weeks:?}");
    let detail = weeks[0]["detail"].as_str().unwrap_or_default();
    assert!(detail.contains("git show --ext-diff 1"), "{detail}");
}

#[test]
fn a_refused_ticket_start_names_the_tickets_chat_and_is_info() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);

    let start = bash(&s, &build, &folder, "ticket-workflow ticket-start API-1");
    assert!(refused(&start), "{}", start.err);
    assert!(
        start.err.contains(
            "ticket-workflow ticket-start runs only in API-1's chat, when the user asks. Ask there with ticket-workflow chat"
        ),
        "{}",
        start.err
    );
    let step = nothing_to_add(&s, "ticket-workflow ticket-start");
    assert_eq!(step.reason, "kept off");

    let nope = bash(&s, &build, &folder, "ticket-workflow nope");
    assert!(refused(&nope), "{}", nope.err);
    assert!(
        nope.err
            .contains("ticket-workflow nope is not a word of a build session. Your words: "),
        "{}",
        nope.err
    );
    let gap = refusal_record(&s, "ticket-workflow nope");
    assert_eq!(gap.severity, "info");
}

#[test]
fn a_bare_form_of_a_review_word_names_the_full_word_and_is_info() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);

    let bare = bash(
        &s,
        &review,
        &folder,
        "pr-watch heartbeat orders 301 --step 3",
    );
    assert!(refused(&bare), "{}", bare.err);
    assert!(
        bare.err.contains("pr-watch review heartbeat <repo> <pr>"),
        "{}",
        bare.err
    );
    let record = refusal_record(&s, "pr-watch heartbeat");
    assert_eq!(record.severity, "info");
}

#[test]
fn a_refused_agy_helper_tool_is_info_with_nothing_to_add() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);
    let call = json!({
        "cwd": folder,
        "conversationId": "conv-1",
        "toolCall": {"name": "enter_plan_mode", "args": {}}
    });

    let denied = agy_hook(&s, &review, &call);
    assert!(refused(&denied), "{}", denied.err);
    let step = nothing_to_add(&s, "enter_plan_mode");
    assert_eq!(step.reason, "kept off");
    assert_eq!(refusal_records(&s), 1);
}

#[test]
fn agy_exit_plan_mode_passes_with_no_refusal_record() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);
    let call = json!({
        "cwd": folder,
        "conversationId": "conv-1",
        "toolCall": {"name": "exit_plan_mode", "args": {}}
    });

    let passed = agy_hook(&s, &review, &call);
    assert_eq!(passed.code, 0, "{}", passed.err);
    assert_eq!(refusal_records(&s), 0);
}

#[test]
fn agy_manage_task_passes_with_no_refusal_record() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);
    let call = json!({
        "cwd": folder,
        "conversationId": "conv-1",
        "toolCall": {"name": "manage_task", "args": {"Action": "list"}}
    });

    let passed = agy_hook(&s, &review, &call);
    assert_eq!(passed.code, 0, "{}", passed.err);
    assert_eq!(refusal_records(&s), 0);
}

#[test]
fn a_refused_prw_read_job_or_save_names_the_scratchpad_and_is_info() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);

    for allowed in [
        "pr-watch read job auth 708335 708335.log",
        "pr-watch read save auth 10 src/a.rs a.rs",
    ] {
        let out = hook(
            &s,
            &review,
            &json!({
                "tool_name": "Bash",
                "tool_input": {"command": allowed},
                "cwd": folder,
                "session_id": "sess-1"
            }),
        );
        assert_eq!(out.code, 0, "{allowed}: {}", out.err);
    }

    let job = hook(
        &s,
        &review,
        &json!({
            "tool_name": "Bash",
            "tool_input": {"command": "pr-watch read job auth 708335 /etc/708335.log"},
            "cwd": folder,
            "session_id": "sess-1"
        }),
    );
    assert!(refused(&job), "{}", job.err);
    assert!(job.err.contains("outside your folders"), "{}", job.err);
    nothing_to_add(&s, "pr-watch read job auth 708335 /etc/708335.log");

    let other_pad = crate::world::bash_path(
        &crate::world::World::scratchpad_for(Cli::Claude, Path::new(&folder), "sess-2")
            .join("a.rs")
            .to_string_lossy(),
    );
    let save = hook(
        &s,
        &review,
        &json!({
            "tool_name": "Bash",
            "tool_input": {"command": format!("pr-watch read save auth 10 src/a.rs {other_pad}")},
            "cwd": folder,
            "session_id": "sess-1"
        }),
    );
    assert!(refused(&save), "{}", save.err);
    assert!(save.err.contains("outside your folders"), "{}", save.err);
    nothing_to_add(&s, "pr-watch read save auth 10 src/a.rs");

    let missing = bash(&s, &review, &folder, "pr-watch read job auth 708335");
    assert!(refused(&missing), "{}", missing.err);
    assert!(
        missing.err.contains("folders or scratchpad"),
        "{}",
        missing.err
    );
    nothing_to_add(&s, "pr-watch read job auth 708335");
}

#[test]
fn on_agy_a_refused_search_web_call_logs_as_info() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);
    let call = |name: &str| json!({"toolCall": {"name": name, "args": {"query": "x"}}});

    let search = agy_hook(&s, &review, &call("search_web"));
    assert!(refused(&search), "{}", search.err);
    let step = nothing_to_add(&s, "search_web");
    assert_eq!(step.reason, "kept off");

    let unknown = agy_hook(&s, &review, &call("nope_tool"));
    assert!(refused(&unknown), "{}", unknown.err);
    let gap = refusal_record(&s, "nope_tool");
    assert_eq!(gap.severity, "info");
}

#[test]
fn on_agy_a_refused_schedule_or_update_steps_call_logs_as_info() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);
    for name in ["schedule", "update_steps"] {
        let call = json!({
            "cwd": folder,
            "conversationId": "conv-1",
            "toolCall": {"name": name, "args": {}}
        });

        let kept_off = agy_hook(&s, &review, &call);
        assert!(refused(&kept_off), "{}", kept_off.err);
        assert!(
            kept_off
                .err
                .contains(&format!("PR Watch's sessions do not use {name}")),
            "{}",
            kept_off.err
        );
        let step = nothing_to_add(&s, name);
        assert_eq!(step.reason, "kept off");
    }
}

#[test]
fn a_refused_python3_script_run_is_info_and_names_the_allowed_forms() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);

    let run = bash(&s, &build, &folder, "python3 tools/x.py");
    assert!(refused(&run), "{}", run.err);
    assert!(run.err.contains("python3 runs only as"), "{}", run.err);
    nothing_to_add(&s, "python3 tools/x.py");
}

#[test]
fn a_refused_python3_in_a_review_session_logs_as_info() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);

    for (command, needle) in [
        ("python3 -c 'print(\"ok\")'", "python3 -c"),
        ("python3 -m pytest", "python3 -m pytest"),
    ] {
        let run = bash(&s, &review, &folder, command);
        assert!(refused(&run), "{command}: {}", run.err);
        let step = nothing_to_add(&s, needle);
        assert_eq!(step.reason, "kept off", "{command}");
    }
}

#[test]
fn a_refused_dotnet_in_a_review_session_logs_as_info() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);

    let run = bash(&s, &review, &folder, "dotnet --version");
    assert!(refused(&run), "{}", run.err);
    let step = nothing_to_add(&s, "dotnet --version");
    assert_eq!(step.reason, "kept off");
}

#[test]
fn docker_ps_and_info_pass_in_build_and_review_and_run_stays_refused() {
    let (s, folder) = world();
    for kind in ["build", "review"] {
        let lim = limits(kind, &folder, &[]);
        for ok in [r#"docker ps --format "{{.Names}}""#, "docker info"] {
            let res = bash(&s, &lim, &folder, ok);
            assert_eq!(res.code, 0, "{kind} {ok}: {}", res.err);
        }
        let run = bash(&s, &lim, &folder, "docker run alpine");
        assert!(refused(&run), "{kind}: {}", run.err);
    }
}

#[test]
fn a_refused_helm_is_info_and_names_the_charts_files() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);

    let helm = bash(
        &s,
        &build,
        &folder,
        "helm template orders helm --show-only templates/job.yaml",
    );
    assert!(refused(&helm), "{}", helm.err);
    assert!(
        helm.err.contains("Read the chart's own files"),
        "{}",
        helm.err
    );
    nothing_to_add(&s, "helm template");
}

#[test]
fn a_read_of_every_ticket_checkout_is_info_and_names_the_own_folder() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);

    let ls = bash_placed(&s, &build, &folder, "ls /x/.pr-watch/checkouts/tickets/");
    assert!(refused(&ls), "{}", ls.err);
    assert!(ls.err.contains("work in your own folder"), "{}", ls.err);
    let own = prw_types::hostpath::HostPath::canonical(Path::new(&folder)).unwrap();
    assert!(ls.err.contains(own.to_str().unwrap()), "{}", ls.err);
    nothing_to_add(&s, "checkouts/tickets");
}

#[test]
fn a_search_of_every_ticket_note_is_info_and_names_the_own_ticket_folder() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);

    let rg = bash_placed(
        &s,
        &build,
        &folder,
        "rg -n 'API-[0-9]+' -g '*.md' /x/.pr-watch/tickets",
    );
    assert!(refused(&rg), "{}", rg.err);
    assert!(rg.err.contains("your own ticket's folder"), "{}", rg.err);
    nothing_to_add(&s, "rg -n");
}

#[test]
fn a_read_of_a_watched_repos_clone_names_read_code_and_is_info() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);

    let ls = bash_placed(
        &s,
        &build,
        &folder,
        "ls /x/Workspace/team-repo-auth/.github/workflows",
    );
    assert!(refused(&ls), "{}", ls.err);
    let show = "ticket-workflow read code acme/team-repo-auth show <path>";
    assert!(ls.err.contains(show), "{}", ls.err);
    assert!(
        ls.err
            .contains("ticket-workflow read code acme/team-repo-auth <pattern>"),
        "{}",
        ls.err
    );
    let step = nothing_to_add(&s, "team-repo-auth");
    assert_eq!(step.reason, "kept off");
}

#[test]
fn a_refused_cd_is_info_and_names_the_full_path_and_git_c() {
    let (s, folder) = world();
    for kind in ["plan", "build"] {
        let run = bash(&s, &limits(kind, &folder, &[]), &folder, "cd sub");
        assert!(refused(&run), "{kind}: {}", run.err);
        assert!(run.err.contains("full path"), "{kind}: {}", run.err);
        assert!(run.err.contains("git -C <folder>"), "{kind}: {}", run.err);
    }
    let step = nothing_to_add(&s, "cd sub");
    assert_eq!(step.reason, "kept off");
}

#[test]
fn file_shellcheck_and_git_hash_object_pass_with_w3() {
    let (s, folder) = world();
    for (kind, command) in [
        ("plan", "file a.txt"),
        ("build", "shellcheck a.txt"),
        ("build", "git hash-object a.txt"),
        ("review", "file a.txt"),
        ("review", "git hash-object a.txt"),
    ] {
        let run = bash(&s, &limits(kind, &folder, &[]), &folder, command);
        assert_eq!(run.code, 0, "{kind} {command}: {}", run.err);
    }
    assert_eq!(refusal_records(&s), 0);
}

#[test]
fn a_refused_git_option_before_the_command_is_info_with_nothing_to_add() {
    let (s, folder) = world();
    let fix = limits("fix", &folder, &[]);

    for command in [
        "git -c core.quotepath=off status --porcelain --branch",
        "git --git-dir=.git status",
    ] {
        let run = bash(&s, &fix, &folder, command);
        assert!(refused(&run), "{command}: {}", run.err);
        assert!(run.err.contains("git's own options"), "{}", run.err);
        let step = nothing_to_add(&s, command);
        assert_eq!(step.reason, "kept off");
    }
}

#[test]
fn sqlite3_is_refused_by_the_guard() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);

    let run = bash(&s, &build, &folder, "sqlite3 pr-watch.db 'SELECT 1'");
    assert!(refused(&run), "{}", run.err);
    assert!(run.err.contains("sqlite3 stays off"), "{}", run.err);
    let step = nothing_to_add(&s, "sqlite3 pr-watch.db");
    assert_eq!(step.reason, "kept off");
}

#[test]
fn writes_to_state_dir_outside_work_folders_are_refused() {
    let (s, folder) = world();
    let state_root = s.state_dir.join("").to_string_lossy().into_owned();
    let permissive = json!({
        "kind": "build",
        "folders": [folder, state_root],
        "jira_keys": []
    })
    .to_string();

    for blocked in [
        s.state_dir.db().to_string_lossy().into_owned(),
        s.state_dir.config().to_string_lossy().into_owned(),
        s.state_dir
            .checkouts()
            .join("../pr-watch.db")
            .to_string_lossy()
            .into_owned(),
    ] {
        let out = hook(
            &s,
            &permissive,
            &json!({"tool_name": "Write", "tool_input": {"file_path": blocked}, "cwd": folder}),
        );
        assert!(refused(&out), "{blocked}: {}", out.err);
        assert!(out.err.contains("state folder"), "{blocked}: {}", out.err);
    }

    for allowed in [
        s.state_dir.checkouts().join("r/a.rs"),
        s.state_dir.tickets().join("T-1/notes.md"),
        s.state_dir.join("chats/c/a.txt"),
    ] {
        let out = hook(
            &s,
            &permissive,
            &json!({"tool_name": "Edit", "tool_input": {"file_path": allowed}, "cwd": folder}),
        );
        assert_eq!(out.code, 0, "{}: {}", allowed.display(), out.err);
    }
}

#[test]
fn a_session_writes_its_findings_in_its_own_jobs_folder_only() {
    let (s, folder) = world();
    let own = s.state_dir.join("jobs").join("review-mine-1");
    let limits = json!({
        "kind": "review",
        "folders": [own.to_string_lossy()],
        "jira_keys": []
    })
    .to_string();

    let findings = hook(
        &s,
        &limits,
        &json!({"tool_name": "Write", "tool_input": {"file_path": own.join("findings.json")}, "cwd": folder}),
    );
    assert_eq!(findings.code, 0, "{}", findings.err);

    let other = s
        .state_dir
        .join("jobs")
        .join("review-other-2")
        .join("findings.json");
    let refused_write = hook(
        &s,
        &limits,
        &json!({"tool_name": "Write", "tool_input": {"file_path": other}, "cwd": folder}),
    );
    assert!(refused(&refused_write), "{}", refused_write.err);
    assert!(
        refused_write.err.contains("state folder"),
        "{}",
        refused_write.err
    );
}

#[test]
fn a_refused_write_to_a_read_only_folder_is_info() {
    let (s, folder) = world();
    let ticket_dir = format!(
        "{}/.pr-watch/tickets/team-repo-7652",
        crate::world::outside_dir()
    );
    let fix = json!({
        "kind": "fix",
        "folders": [folder],
        "read": [ticket_dir],
        "jira_keys": []
    })
    .to_string();

    let target = format!("{ticket_dir}/run-golden.md");
    let out = hook(
        &s,
        &fix,
        &json!({"tool_name": "Write", "tool_input": {"file_path": target}, "cwd": folder}),
    );
    assert!(refused(&out), "{}", out.err);
    assert!(out.err.contains("read-only"), "{}", out.err);
    let step = nothing_to_add(&s, "fix session: Write");
    assert_eq!(step.reason, "kept off");
}

#[test]
fn a_refused_read_of_a_disallowed_skill_is_info() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);

    let out = hook(
        &s,
        &review,
        &json!({
            "tool_name": "Read",
            "tool_input": {"file_path": "~/.claude/skills/ticket-workflow/SKILL.md"},
            "cwd": folder
        }),
    );
    assert!(refused(&out), "{}", out.err);
    assert!(out.err.contains("outside your folders"), "{}", out.err);
    let step = nothing_to_add(&s, "review session: Read");
    assert_eq!(step.reason, "kept off");
}

#[test]
fn a_refused_wrong_binary_call_is_info_with_nothing_to_add() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);
    let review = limits("review", &folder, &[]);

    let prw_in_build = bash(&s, &build, &folder, "prw jira text team-repo-7519");
    assert!(refused(&prw_in_build), "{}", prw_in_build.err);
    assert!(
        prw_in_build
            .err
            .contains("run `ticket-workflow`, not `prw`, in a build session"),
        "{}",
        prw_in_build.err
    );
    let step = nothing_to_add(&s, "prw jira text");
    assert_eq!(step.reason, "use instead");

    let tw_in_review = bash(&s, &review, &folder, "ticket-workflow --help");
    assert!(refused(&tw_in_review), "{}", tw_in_review.err);
    assert!(
        tw_in_review
            .err
            .contains("run `pr-watch`, not `ticket-workflow`, in a review session"),
        "{}",
        tw_in_review.err
    );
    let step = nothing_to_add(&s, "ticket-workflow --help");
    assert_eq!(step.reason, "use instead");
    assert_eq!(refusal_records(&s), 2);
}

#[test]
fn writes_under_git_are_refused_as_info() {
    let (s, folder) = world();
    let denied = [
        format!("{folder}/.git"),
        format!("{folder}/.git/hooks/pre-push"),
        format!("{folder}/.git/config"),
        format!("{folder}/sub/.git/config"),
        format!("{folder}/src/../.git/config"),
        format!("{folder}/.GIT/config"),
    ];
    let allowed = [
        format!("{folder}/.gitignore"),
        format!("{folder}/.gitattributes"),
        format!("{folder}/.github/workflows/x.yml"),
        format!("{folder}/src/a.rs"),
    ];
    let review = limits("review", &folder, &[]);
    let first = hook(
        &s,
        &review,
        &json!({"tool_name": "Write", "tool_input": {"file_path": &denied[1]}, "cwd": folder}),
    );
    assert!(refused(&first), "{}", first.err);
    assert!(first.err.contains(".git"), "{}", first.err);
    let step = nothing_to_add(&s, "review session: Write");
    assert!(step.answer.contains(".git"), "{}", step.answer);

    for kind in crate::kinds::guarded() {
        let own = limits(kind.word(), &folder, &[]);
        for path in &denied {
            for tool in ["Write", "Edit"] {
                let out = crate::world::check_for(
                    Cli::Claude,
                    &s,
                    &own,
                    &json!({"tool_name": tool, "tool_input": {"file_path": path}, "cwd": folder}),
                );
                assert!(refused(&out), "{} {tool} {path}: {}", kind.word(), out.err);
                assert!(out.err.contains(".git"), "{path}: {}", out.err);
            }
            for tool in ["write_file", "edit_file"] {
                let out = crate::world::check_for(
                    Cli::Agy,
                    &s,
                    &own,
                    &json!({"toolCall": {"name": tool, "args": {"Path": path}}, "cwd": folder}),
                );
                assert!(refused(&out), "{} {tool} {path}: {}", kind.word(), out.err);
                assert!(out.err.contains(".git"), "{path}: {}", out.err);
            }
        }
        for path in &allowed {
            for tool in ["Write", "Edit"] {
                let out = crate::world::check_for(
                    Cli::Claude,
                    &s,
                    &own,
                    &json!({"tool_name": tool, "tool_input": {"file_path": path}, "cwd": folder}),
                );
                assert_eq!(out.code, 0, "{} {tool} {path}: {}", kind.word(), out.err);
            }
            for tool in ["write_file", "edit_file"] {
                let out = crate::world::check_for(
                    Cli::Agy,
                    &s,
                    &own,
                    &json!({"toolCall": {"name": tool, "args": {"Path": path}}, "cwd": folder}),
                );
                assert_eq!(out.code, 0, "{} {tool} {path}: {}", kind.word(), out.err);
            }
        }
    }
}

#[test]
fn writes_to_agent_settings_and_hook_files_are_refused_as_info() {
    let (s, folder) = world();
    let denied = [
        format!("{folder}/.agents/hooks.json"),
        format!("{folder}/.agents/plugins.json"),
        format!("{folder}/.agents/skills.json"),
        format!("{folder}/.agents/agents.json"),
        format!("{folder}/.agents/rules.json"),
        format!("{folder}/.agents/mcp.json"),
        format!("{folder}/.agents/mcp_config.json"),
        format!("{folder}/.agents/agents/a.md"),
        format!("{folder}/.agents/plugins/p/x.json"),
        format!("{folder}/.claude/settings.json"),
        format!("{folder}/.claude/settings.local.json"),
        format!("{folder}/.claude/hooks/x.sh"),
        format!("{folder}/.claude/skills/x/SKILL.md"),
        format!("{folder}/.claude/agents/a.md"),
        format!("{folder}/.claude/commands/c.md"),
        format!("{folder}/.agents/skills/s/SKILL.md"),
        format!("{folder}/.mcp.json"),
        format!("{folder}/.antigravity-plugin/plugin.json"),
        format!("{folder}/.claude-plugin/plugin.json"),
        format!("{folder}/.gemini/settings.json"),
        format!("{folder}/sub/.claude/settings.json"),
        format!("{folder}/src/../.claude/settings.json"),
        format!("{folder}/.CLAUDE/settings.json"),
    ];
    let allowed = [
        format!("{folder}/.claude/CLAUDE.md"),
        format!("{folder}/.agents/notes.md"),
        format!("{folder}/settings.json"),
        format!("{folder}/src/settings.json"),
    ];

    for kind in crate::kinds::guarded() {
        let own = limits(kind.word(), &folder, &[]);
        for path in &denied {
            for tool in ["Write", "Edit"] {
                let out = crate::world::check_for(
                    Cli::Claude,
                    &s,
                    &own,
                    &json!({"tool_name": tool, "tool_input": {"file_path": path}, "cwd": folder}),
                );
                assert!(refused(&out), "{} {tool} {path}: {}", kind.word(), out.err);
                assert!(
                    out.err.contains("read by the agent CLI"),
                    "{path}: {}",
                    out.err
                );
            }
            for tool in ["write_file", "edit_file"] {
                let out = crate::world::check_for(
                    Cli::Agy,
                    &s,
                    &own,
                    &json!({"toolCall": {"name": tool, "args": {"Path": path}}, "cwd": folder}),
                );
                assert!(refused(&out), "{} {tool} {path}: {}", kind.word(), out.err);
                assert!(
                    out.err.contains("read by the agent CLI"),
                    "{path}: {}",
                    out.err
                );
            }
        }
        for path in &allowed {
            for tool in ["Write", "Edit"] {
                let out = crate::world::check_for(
                    Cli::Claude,
                    &s,
                    &own,
                    &json!({"tool_name": tool, "tool_input": {"file_path": path}, "cwd": folder}),
                );
                assert_eq!(out.code, 0, "{} {tool} {path}: {}", kind.word(), out.err);
            }
            for tool in ["write_file", "edit_file"] {
                let out = crate::world::check_for(
                    Cli::Agy,
                    &s,
                    &own,
                    &json!({"toolCall": {"name": tool, "args": {"Path": path}}, "cwd": folder}),
                );
                assert_eq!(out.code, 0, "{} {tool} {path}: {}", kind.word(), out.err);
            }
        }
    }

    let review = limits("review", &folder, &[]);
    let review_skill_write = hook(
        &s,
        &review,
        &json!({
            "tool_name": "Write",
            "tool_input": {"file_path": "~/.claude/skills/prw-pr-review/x.md"},
            "cwd": folder
        }),
    );
    assert!(refused(&review_skill_write), "{}", review_skill_write.err);
    let review_skill_read = hook(
        &s,
        &review,
        &json!({
            "tool_name": "Read",
            "tool_input": {"file_path": "~/.claude/skills/prw-pr-review/x.md"},
            "cwd": folder
        }),
    );
    assert_eq!(review_skill_read.code, 0, "{}", review_skill_read.err);

    let build = limits("build", &folder, &[]);
    if let Some(memory) = Cli::Claude
        .provider()
        .memory_folder(&prw_types::hostpath::HostPath::canonical(Path::new(&folder)).unwrap())
    {
        let mem = hook(
            &s,
            &build,
            &json!({
                "tool_name": "Write",
                "tool_input": {"file_path": memory.join("notes.md")},
                "cwd": folder
            }),
        );
        assert_eq!(mem.code, 0, "{}", mem.err);
    }
    let claude_pad_file = Cli::Claude
        .provider()
        .scratchpad_folder(Path::new(&folder), "s1".parse().ok())
        .unwrap()
        .join("notes.md");
    let claude_pad = hook(
        &s,
        &build,
        &json!({
            "tool_name": "Write",
            "tool_input": {"file_path": claude_pad_file},
            "cwd": folder,
            "session_id": "s1"
        }),
    );
    assert_eq!(claude_pad.code, 0, "{}", claude_pad.err);

    let conv: ConversationId = "conv-1".parse().unwrap();
    if let Some(pad) = Cli::Agy
        .provider()
        .scratchpad_folder(Path::new(&folder), Some(conv.clone()))
    {
        let ok = agy_hook(
            &s,
            &build,
            &json!({
                "toolCall": {"name": "write_file", "args": {"Path": pad.join("notes.md")}},
                "cwd": folder,
                "conversationId": conv.as_str()
            }),
        );
        assert_eq!(ok.code, 0, "{}", ok.err);
        for bad_tail in [".agents/hooks.json", ".gemini/x"] {
            let bad = agy_hook(
                &s,
                &build,
                &json!({
                    "toolCall": {"name": "write_file", "args": {"Path": pad.join(bad_tail)}},
                    "cwd": folder,
                    "conversationId": conv.as_str()
                }),
            );
            assert!(refused(&bad), "{bad_tail}: {}", bad.err);
        }
    }

    let (s2, folder2) = world();
    let build2 = limits("build", &folder2, &[]);
    let review2 = limits("review", &folder2, &[]);
    let out1 = bash(
        &s2,
        &build2,
        &folder2,
        &format!("ticket-workflow jira fetch PRJ-1 {folder2}/.claude/settings.json"),
    );
    assert!(refused(&out1), "{}", out1.err);
    nothing_to_add(&s2, "ticket-workflow jira fetch PRJ-1");
    let out2 = bash(
        &s2,
        &review2,
        &folder2,
        &format!("pr-watch jira fetch PRJ-1 {folder2}/.agents/hooks.json"),
    );
    assert!(refused(&out2), "{}", out2.err);
    nothing_to_add(&s2, "pr-watch jira fetch PRJ-1");
}

#[test]
fn which_helm_in_review_passes_on_claude_and_agy_while_unknown_helm_is_info() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);
    let claude = hook(
        &s,
        &review,
        &json!({"tool_name": "Bash", "tool_input": {"command": "which helm"}, "cwd": folder}),
    );
    assert_eq!(claude.code, 0, "{}", claude.err);
    let agy = agy_hook(
        &s,
        &review,
        &json!({"cwd": folder, "conversationId": "c1", "toolCall": {"name": "run_command", "args": {"CommandLine": "which helm"}}}),
    );
    assert_eq!(agy.code, 0, "{}", agy.err);
    assert_eq!(refusal_records(&s), 0);

    let unknown = hook(
        &s,
        &review,
        &json!({"tool_name": "Bash", "tool_input": {"command": "yq ."}, "cwd": folder}),
    );
    assert!(refused(&unknown), "{}", unknown.err);
    let record = refusal_record(&s, "yq .");
    assert_eq!(record.severity, "info");
    assert_eq!(record.reason, "missing yq");
}

#[test]
fn every_tool_check_error_variant_logs_as_info_on_claude_and_agy() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);
    let build = limits("build", &folder, &[]);
    let cases = [
        ("cat /etc/passwd", "cat /etc/passwd"),
        ("yq .", "yq ."),
        ("pr-watch nope", "pr-watch nope"),
        ("cd sub", "cd sub"),
        ("git diff --output=/etc/x", "git diff --output=/etc/x"),
        ("pr-watch read foo", "pr-watch read foo"),
        (r#"grep "a $X" a.txt"#, "grep"),
        ("(ls)", "(ls)"),
    ];
    for (command, step) in cases {
        let out = hook(
            &s,
            &review,
            &json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": folder}),
        );
        assert!(refused(&out), "claude {command}: {}", out.err);
        let rec = refusal_record(&s, step);
        assert_eq!(rec.severity, "info");
    }
    let chat_only = hook(
        &s,
        &build,
        &json!({"tool_name": "Bash", "tool_input": {"command": "ticket-workflow ticket-start PRJ-1"}, "cwd": folder}),
    );
    assert!(refused(&chat_only));
    assert_eq!(
        refusal_record(&s, "ticket-workflow ticket-start").severity,
        "info"
    );

    for command in ["yq .", "cat /etc/passwd", "cd sub"] {
        let out = agy_hook(
            &s,
            &review,
            &json!({"cwd": folder, "conversationId": "c1", "toolCall": {"name": "run_command", "args": {"CommandLine": command}}}),
        );
        assert!(refused(&out), "agy {command}: {}", out.err);
    }
    let agy_other = agy_hook(
        &s,
        &review,
        &json!({"cwd": folder, "conversationId": "c1", "toolCall": {"name": "odd_tool", "args": {}}}),
    );
    assert!(refused(&agy_other));
    assert_eq!(refusal_record(&s, "odd_tool").severity, "info");
}

#[test]
fn broken_guard_records_a_warning_and_refuses_without_leaking_step_text() {
    struct FailingReader;
    impl std::io::Read for FailingReader {
        fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("pipe snapped"))
        }
    }

    let (s, folder) = world();
    let review = limits("review", &folder, &[]);

    let mut bad_reader = FailingReader;
    let stdin_err = raw_hook(Cli::Claude, &s, &review, &mut bad_reader);
    assert_eq!(stdin_err.code, 2);

    let mut bad_call = std::io::Cursor::new("{SECRET_STEP_TEXT");
    let call_err = raw_hook(Cli::Claude, &s, &review, &mut bad_call);
    assert_eq!(call_err.code, 2);

    let mut ok_call = std::io::Cursor::new(
        json!({"tool_name": "Bash", "tool_input": {"command": "ls"}, "cwd": folder}).to_string(),
    );
    let bad_limits = raw_hook(Cli::Claude, &s, "{", &mut ok_call);
    assert_eq!(bad_limits.code, 2);

    let unknown_kind_limits = json!({"kind": "odd", "folders": [folder]}).to_string();
    let mut ok_call_2 = std::io::Cursor::new(
        json!({"tool_name": "Bash", "tool_input": {"command": "ls"}, "cwd": folder}).to_string(),
    );
    let kind_err = raw_hook(Cli::Agy, &s, &unknown_kind_limits, &mut ok_call_2);
    assert_eq!(kind_err.code, 0);
    assert!(kind_err
        .stdout
        .as_deref()
        .is_some_and(|out| out.contains("\"deny\"")));

    let mut ok_call_3 = std::io::Cursor::new(
        json!({"tool_name": "Bash", "tool_input": {"command": "ls"}, "cwd": folder}).to_string(),
    );
    let panicked = raw_hook_panicking(Cli::Claude, &s, &review, &mut ok_call_3);
    assert_eq!(panicked.code, 2);

    let all = records(&s);
    assert_eq!(all.len(), 5, "{all:?}");
    for rec in &all {
        assert_eq!(rec["severity"], "warning", "{rec}");
        assert_eq!(rec["source"], "background sessions", "{rec}");
        let msg = rec["message"].as_str().unwrap_or_default();
        assert!(msg.starts_with("PR Watch's guard broke: "), "{rec}");
        assert!(!msg.contains("SECRET_STEP_TEXT"), "{rec}");
        assert!(
            !rec["detail"]
                .as_str()
                .unwrap_or_default()
                .contains("SECRET_STEP_TEXT"),
            "{rec}"
        );
    }
    assert!(all.iter().any(|r| {
        r["message"]
            .as_str()
            .is_some_and(|m| m.contains("panic: judge blew up"))
            && r["detail"].as_str() == Some("kind: review")
    }));
}

#[test]
fn error_fault_exhaustive_and_from_str_is_info() {
    let (s, folder) = world();
    let line = Error::from("custom refusal");
    assert_eq!(line.fault(), Fault::Refusal(Reason::Unproved));
    let call = json!({"tool_name": "Bash", "tool_input": {"command": "custom cmd"}, "cwd": folder});
    Refused {
        kind: "review",
        call: &call,
        line: &line,
        state_dir: Some(&s.state_dir),
    }
    .told(&prw_errors::ErrorLog);
    let rec = refusal_record(&s, "custom cmd");
    assert_eq!(rec.severity, "info");
}

#[test]
fn may_read_allows_dev_null_everywhere_and_nul_on_windows_only() {
    let (_s, folder) = world();
    let review = crate::limits::Limits::parse(
        Cli::Claude,
        &limits("review", &folder, &[]),
        crate::world::no_cache,
        crate::world::nowhere,
        crate::world::untracked,
    )
    .unwrap();
    let cwd = if cfg!(windows) {
        Path::new(r"C:\prw-outside-never-exists")
    } else {
        Path::new("/prw-outside-never-exists")
    };
    assert!(review.may_read("/dev/null", cwd));
    for name in ["NUL", "nul", "Nul"] {
        assert_eq!(review.may_read(name, cwd), cfg!(windows), "{name}");
    }
    for denied in ["/dev/nullx", "/dev/null/x", "C:/dev/null", "/dev/disk0"] {
        assert!(!review.may_read(denied, cwd), "{denied}");
    }
}

#[test]
fn nul_is_the_null_device_on_windows_only() {
    for system in [System::Mac, System::Linux, System::Windows] {
        let is = |path| crate::limits::Limits::is_null_device(system, path);
        assert!(is("/dev/null"), "{system:?}");
        for name in ["nul", "NUL"] {
            assert_eq!(is(name), system == System::Windows, "{system:?}: {name}");
        }
        for name in ["nul.txt", "a/nul"] {
            assert!(!is(name), "{system:?}: {name}");
        }
    }
}

#[test]
fn claude_kept_off_tools_are_refused_as_kept_off_and_unlisted_tools_are_refused() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);
    let parsed = crate::limits::Limits::parse(
        Cli::Claude,
        &review,
        crate::world::no_cache,
        crate::world::nowhere,
        crate::world::untracked,
    )
    .unwrap();

    for tool in ["CronCreate", "CronDelete", "ScheduleWakeup"] {
        let call = json!({"tool_name": tool, "tool_input": {}, "cwd": folder});
        let err = crate::tools::ToolCall::of(&call, &parsed, Some(&s.state_dir))
            .check()
            .err()
            .unwrap_or_else(|| panic!("{tool} should be refused"));
        assert!(matches!(err, crate::Error::KeptOff(_)), "{tool}: {err:?}");
    }

    let unknown = json!({"tool_name": "UnknownTool", "tool_input": {}, "cwd": folder});
    let err = crate::tools::ToolCall::of(&unknown, &parsed, Some(&s.state_dir))
        .check()
        .err()
        .expect("unknown tool should be refused");
    assert!(matches!(err, crate::Error::Refused(_)), "{err:?}");
}

#[test]
fn claude_mcp_allows_only_explicit_read_only_tools_and_refuses_writes() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);

    for denied in [
        "mcp__github__add_issue_comment",
        "mcp__github__update_pull_request",
        "mcp__github__create_pull_request",
        "mcp__github__merge_pull_request",
        "mcp__github__frobnicate_pr",
        "mcp__github__get_or_create_branch",
        "mcp__atlassian__createJiraIssue",
        "mcp__atlassian__editJiraIssue",
        "mcp__atlassian__transitionJiraIssue",
        "mcp__slack__send",
        "mcp__slack__post_message",
        "mcp__custom__run_sql",
    ] {
        let out = hook(
            &s,
            &review,
            &json!({"tool_name": denied, "tool_input": {}, "cwd": folder}),
        );
        assert!(
            refused(&out),
            "claude {denied} should be refused: {}",
            out.err
        );
    }

    for allowed in [
        "mcp__github__get_pull_request",
        "mcp__github__list_issues",
        "mcp__github__search_code",
        "mcp__atlassian__getJiraIssue",
        "mcp__atlassian__searchJiraIssuesUsingJql",
        "mcp__slack__read_channel",
    ] {
        let claude_out = hook(
            &s,
            &review,
            &json!({"tool_name": allowed, "tool_input": {}, "cwd": folder}),
        );
        assert_eq!(claude_out.code, 0, "claude {allowed}: {}", claude_out.err);

        let agy_out = agy_hook(
            &s,
            &review,
            &json!({
                "cwd": folder,
                "conversationId": "c1",
                "toolCall": {"name": allowed, "args": {}}
            }),
        );
        assert!(refused(&agy_out), "agy {allowed} should be refused");
    }
}

#[test]
fn agy_read_and_write_calls_without_path_or_with_outside_search_directory_are_refused() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);

    let outside_search = agy_hook(
        &s,
        &review,
        &json!({
            "cwd": folder,
            "conversationId": "c1",
            "toolCall": {
                "name": "grep_search",
                "args": {"Query": "token", "SearchDirectory": "/etc"}
            }
        }),
    );
    assert!(refused(&outside_search), "{}", outside_search.err);

    let inside_search = agy_hook(
        &s,
        &review,
        &json!({
            "cwd": folder,
            "conversationId": "c1",
            "toolCall": {
                "name": "grep_search",
                "args": {"Query": "fn", "SearchDirectory": folder}
            }
        }),
    );
    assert_eq!(inside_search.code, 0, "{}", inside_search.err);

    for tool in [
        "grep_search",
        "find_by_name",
        "read_file",
        "write_file",
        "edit_file",
    ] {
        let missing = agy_hook(
            &s,
            &review,
            &json!({
                "cwd": folder,
                "conversationId": "c1",
                "toolCall": {"name": tool, "args": {}}
            }),
        );
        assert!(refused(&missing), "{tool} without path should be refused");
    }
}

#[test]
fn agy_fix_session_allows_own_scratchpad_with_fallback_hook_fields_and_blocks_other_gemini_paths() {
    let (s, folder) = world();
    let fix = limits("fix", &folder, &[]);
    let conv: ConversationId = "conv-fix-1".parse().unwrap();
    let Some(pad) = Cli::Agy
        .provider()
        .scratchpad_folder(Path::new(&folder), Some(conv.clone()))
    else {
        return;
    };
    let scratch_dir = pad.join("scratch");
    let note = scratch_dir.join("push-note.md");
    let transcript = pad.join(".system_generated/logs/transcript.jsonl");
    let mkdir_cmd = format!(
        "mkdir -p {}",
        crate::world::bash_path(&scratch_dir.to_string_lossy())
    );

    let payloads = [
        json!({"cwd": folder, "conversationId": "", "transcriptPath": transcript}),
        json!({"cwd": folder, "artifactDirectoryPath": pad}),
        json!({"cwd": folder, "conversation_id": conv.as_str()}),
        json!({"cwd": folder, "session_id": conv.as_str()}),
    ];
    for mut base in payloads {
        let mut write_call = base.clone();
        write_call["toolCall"] = json!({"name": "write_file", "args": {"Path": note}});
        let out = agy_hook(&s, &fix, &write_call);
        assert_eq!(out.code, 0, "write_file {write_call}: {}", out.err);

        base["toolCall"] = json!({"name": "run_command", "args": {"CommandLine": mkdir_cmd}});
        let mk = agy_hook(&s, &fix, &base);
        assert_eq!(mk.code, 0, "mkdir {base}: {}", mk.err);
    }

    let other_conv: ConversationId = "conv-fix-other".parse().unwrap();
    let other_note = Cli::Agy
        .provider()
        .scratchpad_folder(Path::new(&folder), Some(other_conv))
        .unwrap()
        .join("scratch/push-note.md");
    let other_call = json!({
        "cwd": folder,
        "transcriptPath": transcript,
        "toolCall": {"name": "write_file", "args": {"Path": other_note}}
    });
    assert!(
        refused(&agy_hook(&s, &fix, &other_call)),
        "other session brain folder should stay refused"
    );

    let gemini_settings = pad
        .parent()
        .and_then(Path::parent)
        .unwrap()
        .join("settings.json");
    let settings_call = json!({
        "cwd": folder,
        "transcriptPath": transcript,
        "toolCall": {"name": "write_file", "args": {"Path": gemini_settings}}
    });
    assert!(
        refused(&agy_hook(&s, &fix, &settings_call)),
        ".gemini settings should stay refused"
    );
}
