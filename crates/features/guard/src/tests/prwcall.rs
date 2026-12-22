use std::path::Path;

use prw_core::cli::Cli;
use prw_types::ConversationId;

use crate::world::{
    agy_hook, bash, hook, limits, nothing_to_add, refusal_records, refused, world, KINDS,
};
use serde_json::json;

#[test]
fn a_session_may_list_its_own_words_and_run_no_other_guard_call() {
    let (s, folder) = world();
    for kind in KINDS {
        let bin = if kind == "review" {
            "pr-watch"
        } else {
            "ticket-workflow"
        };
        let own = limits(kind, &folder, &[]);
        for call in [
            format!("{bin} guard words {kind}"),
            format!("{bin} guard words {kind} --json"),
        ] {
            let said = bash(&s, &own, &folder, &call);
            assert_eq!(said.code, 0, "{kind}: {call}: {}", said.err);
        }
        for call in [
            format!("{bin} guard {own}"),
            format!("{bin} guard words nothing"),
            format!("{bin} guard"),
        ] {
            assert!(refused(&bash(&s, &own, &folder, &call)), "{kind}: {call}");
        }
    }
    let review = limits("review", &folder, &[]);
    assert!(refused(&bash(
        &s,
        &review,
        &folder,
        "pr-watch guard words fix"
    )));
}

#[test]
fn local_session_jira_comment_own_key_allowed() {
    let (s, folder) = world();
    let local = limits("local", &folder, &["PRJ-1"]);
    assert_eq!(
        bash(
            &s,
            &local,
            &folder,
            "ticket-workflow jira comment PRJ-1 note.md"
        )
        .code,
        0
    );
    assert!(refused(&bash(
        &s,
        &local,
        &folder,
        "ticket-workflow jira comment PRJ-9 note.md"
    )));
}

#[test]
fn local_session_jira_transition_refused() {
    let (s, folder) = world();
    let local = limits("local", &folder, &["PRJ-1"]);
    for call in [
        "ticket-workflow jira transition PRJ-1 31",
        "ticket-workflow jira qa PRJ-1 --yes",
        "ticket-workflow jira create body.md",
    ] {
        assert!(refused(&bash(&s, &local, &folder, call)), "{call}");
    }
}

#[test]
fn a_session_writes_to_jira_only_on_its_ticket_family() {
    let (s, folder) = world();
    let plan = limits("plan", &folder, &["PRJ-1", "PRJ-2"]);
    assert_eq!(
        bash(
            &s,
            &plan,
            &folder,
            "ticket-workflow jira comment PRJ-1 note.md"
        )
        .code,
        0
    );
    assert_eq!(
        bash(
            &s,
            &plan,
            &folder,
            "ticket-workflow jira transition PRJ-2 31"
        )
        .code,
        0
    );
    let listed = bash(&s, &plan, &folder, "ticket-workflow jira transition PRJ-9");
    assert_eq!(
        listed.code, 0,
        "listing the moves is a read: {}",
        listed.err
    );
    assert!(refused(&bash(
        &s,
        &plan,
        &folder,
        "ticket-workflow jira transition PRJ-9 31"
    )));
    assert!(refused(&bash(
        &s,
        &plan,
        &folder,
        "ticket-workflow jira comment PRJ-9 note.md"
    )));
    assert!(refused(&bash(
        &s,
        &plan,
        &folder,
        "ticket-workflow jira create body.md"
    )));
    assert!(refused(&bash(
        &s,
        &plan,
        &folder,
        "ticket-workflow jira description PRJ-1 put b.md"
    )));
    let fix = limits("fix", &folder, &["PRJ-1"]);
    assert!(refused(&bash(
        &s,
        &fix,
        &folder,
        "ticket-workflow jira comment PRJ-1 note.md"
    )));
    let jira = hook(
        &s,
        &fix,
        &json!({"tool_name": "mcp__atlassian__createJiraIssue", "tool_input": {}}),
    );
    assert!(refused(&jira));
}

#[test]
fn a_review_session_may_search_jira_and_not_comment() {
    let (s, folder) = world();
    let review = limits("review", &folder, &["PRJ-1"]);
    let search = bash(&s, &review, &folder, "pr-watch jira search SHP-768");
    assert_eq!(search.code, 0, "{}", search.err);
    assert!(refused(&bash(
        &s,
        &review,
        &folder,
        "pr-watch jira comment PRJ-1 note.md"
    )));
}

#[test]
fn a_session_may_ask_any_of_its_words_for_help() {
    let (s, folder) = world();
    let build = limits("build", &folder, &["PRJ-1", "PRJ-2"]);
    for call in [
        "ticket-workflow jira qa --help",
        "ticket-workflow jira comment --help",
        "ticket-workflow jira transition --help",
        "ticket-workflow jira comment",
        "ticket-workflow jira qa",
    ] {
        let said = bash(&s, &build, &folder, call);
        assert_eq!(said.code, 0, "{call}: {}", said.err);
    }
    assert_eq!(refusal_records(&s), 0, "a help call leaves no record");

    for call in [
        "ticket-workflow jira qa qa.md",
        "ticket-workflow jira qa PRJ-9 qa.md",
        "ticket-workflow jira row PRJ-9 orders#1 row.md",
        "ticket-workflow jira comment PRJ-9 note.md -- --help",
        "ticket-workflow nonsense --help",
    ] {
        let said = bash(&s, &build, &folder, call);
        assert!(refused(&said), "{call}: {}", said.err);
    }
}

#[test]
fn a_session_may_ask_prw_for_its_usage_with_no_word() {
    let (s, folder) = world();
    for (kind, bin) in [("build", "ticket-workflow"), ("review", "pr-watch")] {
        let plan = limits(kind, &folder, &["PRJ-1"]);
        for sub in ["help", "--help", "-h"] {
            let call = format!("{bin} {sub}");
            let said = bash(&s, &plan, &folder, &call);
            assert_eq!(said.code, 0, "{kind} {call}: {}", said.err);
        }
    }
    let build = limits("build", &folder, &["PRJ-1"]);
    let said = bash(&s, &build, &folder, "ticket-workflow helpx");
    assert!(refused(&said), "{}", said.err);
    assert!(said.err.contains("Your words: step, ask"), "{}", said.err);
}

#[test]
fn a_plan_and_a_build_session_may_ask_a_round_with_its_flags() {
    let (s, folder) = world();
    let command = "ticket-workflow ask PRJ-1 \"Which flag?\" --recommended \"A nullable one\" --why \"Orders may have none\" \"Where is it stored?\"";
    for kind in ["plan", "build"] {
        let run = bash(&s, &limits(kind, &folder, &["PRJ-1"]), &folder, command);
        assert_eq!(run.code, 0, "{kind}: {}", run.err);
    }
}

#[test]
fn prw_yield_is_a_word_of_the_plan_and_build_kinds_only() {
    let (s, folder) = world();
    for kind in KINDS {
        let bin = if kind == "review" {
            "pr-watch"
        } else {
            "ticket-workflow"
        };
        let run = bash(
            &s,
            &limits(kind, &folder, &[]),
            &folder,
            &format!("{bin} yield PRJ-1 \"why\""),
        );
        if kind == "plan" || kind == "build" {
            assert_eq!(run.code, 0, "{kind}: {}", run.err);
        } else {
            assert!(refused(&run), "{kind}: {}", run.err);
        }
    }
}

#[test]
fn plan_and_build_sessions_may_run_prw_decision_while_review_cannot() {
    let (s, folder) = world();
    for kind in ["plan", "build"] {
        let said = bash(
            &s,
            &limits(kind, &folder, &[]),
            &folder,
            r#"ticket-workflow decision API-8153 "Follow the story""#,
        );
        assert_eq!(said.code, 0, "{kind}: {}", said.err);
    }
    let review = bash(
        &s,
        &limits("review", &folder, &[]),
        &folder,
        r#"pr-watch decision API-8153 "Follow the story""#,
    );
    assert!(refused(&review), "{}", review.err);
}

#[derive(Clone, Copy)]
enum Mode {
    In,
    Out,
}

fn word_cases(kind: &str, bin: &str, p: &str, second: &str) -> Vec<(String, Mode)> {
    match kind {
        "review" => vec![
            (format!("{bin} review post auth 1 {p}"), Mode::In),
            (format!("{bin} review reply auth 1 t1 {p}"), Mode::In),
            (format!("{bin} review edit auth 1 c1 {p}"), Mode::In),
            (
                format!("{bin} review end-pass auth 1 --verdict comment --head abc --note {p}"),
                Mode::In,
            ),
            (format!("{bin} review self-end auth 1 --file {p}"), Mode::In),
            (format!("{bin} jira fetch PRJ-1 {p}"), Mode::Out),
            (format!("{bin} jira attachments PRJ-1 {p}"), Mode::Out),
            (format!("{bin} jira description PRJ-1 get {p}"), Mode::Out),
            (format!("{bin} jira render {p}"), Mode::In),
            (format!("{bin} read job auth 1 {p}"), Mode::Out),
            (format!("{bin} read run-log auth 1 {p}"), Mode::Out),
            (format!("{bin} read save auth 1 src/a.rs {p}"), Mode::Out),
            (format!("{bin} writing check {p}"), Mode::In),
        ],
        "fix" => vec![
            (
                format!("{bin} settled auth 1 f1 fixed \"why\" --message-file {p}"),
                Mode::In,
            ),
            (
                format!("{bin} settled auth 1 f1 fixed \"why\" --diff {p}"),
                Mode::In,
            ),
            (
                format!("{bin} settled auth 1 f1 fixed \"why\" --folder {p}"),
                Mode::In,
            ),
            (
                format!("{bin} settled auth 1 f1 fixed \"why\" --words {p}"),
                Mode::In,
            ),
            (format!("{bin} pr-edit auth#1 --body-file {p}"), Mode::In),
            (format!("{bin} pr-comment auth#1 --body-file {p}"), Mode::In),
            (format!("{bin} fixes-staged auth 1 --note {p}"), Mode::In),
            (format!("{bin} fixes-staged auth 1 --folder {p}"), Mode::Out),
            (
                format!("{bin} question PRJ-1 --for dev --blocks none --file {p}"),
                Mode::In,
            ),
            (format!("{bin} jira fetch PRJ-1 {p}"), Mode::Out),
            (format!("{bin} jira attachments PRJ-1 {p}"), Mode::Out),
            (format!("{bin} jira description PRJ-1 get {p}"), Mode::Out),
            (format!("{bin} jira render {p}"), Mode::In),
            (format!("{bin} read job auth 1 {p}"), Mode::Out),
            (format!("{bin} read run-log auth 1 {p}"), Mode::Out),
            (format!("{bin} writing check {p}"), Mode::In),
        ],
        "conflict" => vec![
            (
                format!("{bin} conflicts-solved auth 1 --folder {p}"),
                Mode::Out,
            ),
            (
                format!("{bin} conflicts-call auth 1 \"why\" --folder {p}"),
                Mode::Out,
            ),
            (format!("{bin} writing check {p}"), Mode::In),
        ],
        "check" => vec![
            (format!("{bin} check-staged auth 1 --note {p}"), Mode::In),
            (format!("{bin} check-staged auth 1 --folder {p}"), Mode::Out),
            (format!("{bin} read job auth 1 {p}"), Mode::Out),
            (format!("{bin} read run-log auth 1 {p}"), Mode::Out),
            (format!("{bin} writing check {p}"), Mode::In),
        ],
        "plan" => vec![
            (format!("{bin} chat c1 say \"hi\" --file {p}"), Mode::In),
            (format!("{bin} chat c1 widget --file {p}"), Mode::In),
            (
                format!("{bin} question PRJ-1 --for dev --blocks none --file {p}"),
                Mode::In,
            ),
            (format!("{bin} jira fetch PRJ-1 {p}"), Mode::Out),
            (format!("{bin} jira attachments PRJ-1 {p}"), Mode::Out),
            (format!("{bin} jira description PRJ-1 get {p}"), Mode::Out),
            (format!("{bin} jira render {p}"), Mode::In),
            (format!("{bin} jira comment PRJ-1 {p}"), Mode::In),
            (format!("{bin} jira qa PRJ-1 {p}"), Mode::In),
            (
                format!("{bin} jira transition PRJ-1 31 --words {p}"),
                Mode::In,
            ),
            (format!("{bin} step PRJ-1 done --words {p}"), Mode::In),
            (format!("{bin} jira row PRJ-1 orders#1 {p}"), Mode::In),
            (format!("{bin} jira line PRJ-1 sec m {p}"), Mode::In),
            (format!("{bin} writing check {p}"), Mode::In),
        ],
        "local" => vec![
            (format!("{bin} jira fetch PRJ-1 {p}"), Mode::Out),
            (format!("{bin} jira attachments PRJ-1 {p}"), Mode::Out),
            (format!("{bin} jira description PRJ-1 get {p}"), Mode::Out),
            (format!("{bin} jira render {p}"), Mode::In),
            (format!("{bin} jira comment PRJ-1 {p}"), Mode::In),
            (format!("{bin} writing check {p}"), Mode::In),
        ],
        "build" => vec![
            (
                format!(
                    "{bin} pr-staged PRJ-1 --title \"t\" --message-file {p} --body-file {second}"
                ),
                Mode::In,
            ),
            (format!("{bin} fixes-staged auth 1 --note {p}"), Mode::In),
            (format!("{bin} fixes-staged auth 1 --folder {p}"), Mode::Out),
            (format!("{bin} pr-edit auth#1 --body-file {p}"), Mode::In),
            (
                format!("{bin} question PRJ-1 --for dev --blocks none --file {p}"),
                Mode::In,
            ),
            (format!("{bin} chat c1 say \"hi\" --file {p}"), Mode::In),
            (format!("{bin} jira fetch PRJ-1 {p}"), Mode::Out),
            (format!("{bin} jira attachments PRJ-1 {p}"), Mode::Out),
            (format!("{bin} jira description PRJ-1 get {p}"), Mode::Out),
            (format!("{bin} jira render {p}"), Mode::In),
            (format!("{bin} jira comment PRJ-1 {p}"), Mode::In),
            (format!("{bin} jira qa PRJ-1 {p}"), Mode::In),
            (
                format!("{bin} jira transition PRJ-1 31 --words {p}"),
                Mode::In,
            ),
            (format!("{bin} step PRJ-1 done --words {p}"), Mode::In),
            (format!("{bin} jira row PRJ-1 orders#1 {p}"), Mode::In),
            (format!("{bin} jira line PRJ-1 sec m {p}"), Mode::In),
            (format!("{bin} read job auth 1 {p}"), Mode::Out),
            (format!("{bin} read run-log auth 1 {p}"), Mode::Out),
            (format!("{bin} writing check {p}"), Mode::In),
        ],
        "watch" => Vec::new(),
        _ => panic!("unknown kind {kind}"),
    }
}

#[test]
fn word_file_operands_stay_in_session_folders() {
    let (s, folder) = world();
    let outside = crate::world::outside_dir();
    let proj = format!("{outside}/repo");
    let ro = crate::world::read_dir();
    let own_jobs = s.state_dir.join("jobs").join("sess-1");
    let other_jobs = crate::world::bash_path(
        &s.state_dir
            .join("jobs")
            .join("sess-2")
            .join("f")
            .to_string_lossy(),
    );
    let link = Path::new(&folder).join("link");
    #[cfg(unix)]
    std::os::unix::fs::symlink("/etc/hosts", &link).unwrap();

    for kind in crate::kinds::guarded() {
        let own = json!({
            "kind": kind.word(),
            "folders": [&folder, &proj, own_jobs.to_string_lossy()],
            "read": [&ro],
            "jira_keys": ["PRJ-1"]
        })
        .to_string();
        let bin = kind.binary();
        let mut bad = vec![
            format!("{outside}/hosts"),
            "~/outside-dir/file.txt".to_string(),
            format!("{proj}/../x"),
            format!("{outside}/state/jobs/sess-2/f"),
        ];
        if cfg!(unix) {
            bad.push(crate::world::bash_path(&link.to_string_lossy()));
        }
        for path in &bad {
            for (cmd, _) in word_cases(kind.word(), bin, path, path) {
                let out = crate::world::check_for(
                    Cli::Claude,
                    &s,
                    &own,
                    &json!({"tool_name": "Bash", "tool_input": {"command": cmd}, "cwd": folder}),
                );
                assert!(refused(&out), "{}: {cmd}: {}", kind.word(), out.err);
            }
        }
        for (cmd, mode) in word_cases(kind.word(), bin, &other_jobs, &other_jobs) {
            if matches!(mode, Mode::Out) {
                let out = crate::world::check_for(
                    Cli::Claude,
                    &s,
                    &own,
                    &json!({"tool_name": "Bash", "tool_input": {"command": cmd}, "cwd": folder}),
                );
                assert!(refused(&out), "{}: {cmd}: {}", kind.word(), out.err);
            }
        }
        for (cmd, mode) in word_cases(kind.word(), bin, &format!("{ro}/f"), &format!("{ro}/f")) {
            let out = crate::world::check_for(
                Cli::Claude,
                &s,
                &own,
                &json!({"tool_name": "Bash", "tool_input": {"command": cmd}, "cwd": folder}),
            );
            match mode {
                Mode::Out => assert!(refused(&out), "{}: {cmd}: {}", kind.word(), out.err),
                Mode::In => assert_eq!(out.code, 0, "{}: {cmd}: {}", kind.word(), out.err),
            }
        }
        if kind.word() == "build" {
            let ok_first = format!("{}/ok.txt", crate::world::bash_path(&folder));
            let bad_second = format!("{proj}/../x");
            for (cmd, _) in word_cases(kind.word(), bin, &ok_first, &bad_second) {
                if cmd.contains("--body-file") && cmd.contains("pr-staged") {
                    let out = crate::world::check_for(
                        Cli::Claude,
                        &s,
                        &own,
                        &json!({"tool_name": "Bash", "tool_input": {"command": cmd}, "cwd": folder}),
                    );
                    assert!(refused(&out), "{cmd}: {}", out.err);
                }
            }
        }
    }

    let (s2, folder2) = world();
    let review = limits("review", &folder2, &[]);
    let out = bash(
        &s2,
        &review,
        &folder2,
        "pr-watch review post auth 1 /etc/hosts",
    );
    assert!(refused(&out), "{}", out.err);
    nothing_to_add(&s2, "pr-watch review post auth 1 /etc/hosts");
}

#[test]
fn word_file_operands_pass_in_allowed_folders() {
    let (s, folder) = world();
    let folder_cmd = crate::world::bash_path(&folder);
    let own_jobs = s.state_dir.join("jobs").join("sess-1");
    let ticket_dir = s.state_dir.join("tickets").join("PRJ-1");
    let claude_pad = crate::world::bash_path(
        &Cli::Claude
            .provider()
            .scratchpad_folder(Path::new(&folder), "s1".parse().ok())
            .unwrap()
            .join("f")
            .to_string_lossy(),
    );
    let conv: ConversationId = "conv-1".parse().unwrap();
    let agy_pad = Cli::Agy
        .provider()
        .scratchpad_folder(Path::new(&folder), Some(conv.clone()));

    for kind in crate::kinds::guarded() {
        let own = json!({
            "kind": kind.word(),
            "folders": [&folder, own_jobs.to_string_lossy(), ticket_dir.to_string_lossy()],
            "jira_keys": ["PRJ-1"]
        })
        .to_string();
        let bin = kind.binary();
        let places = [
            format!("{folder_cmd}/f"),
            "f".to_string(),
            crate::world::bash_path(&own_jobs.join("f").to_string_lossy()),
            crate::world::bash_path(&ticket_dir.join("f").to_string_lossy()),
        ];
        for path in &places {
            for (cmd, _) in word_cases(kind.word(), bin, path, path) {
                let out = bash(&s, &own, &folder, &cmd);
                assert_eq!(out.code, 0, "{}: {cmd}: {}", kind.word(), out.err);
            }
        }
        for (cmd, _) in word_cases(kind.word(), bin, &claude_pad, &claude_pad) {
            let call = json!({
                "tool_name": "Bash",
                "tool_input": {"command": cmd},
                "cwd": folder,
                "session_id": "s1"
            });
            let out = hook(&s, &own, &call);
            assert_eq!(out.code, 0, "{}: {cmd}: {}", kind.word(), out.err);
        }
        if let Some(ref pad) = agy_pad {
            let agy_file = crate::world::bash_path(&pad.join("f").to_string_lossy());
            for (cmd, _) in word_cases(kind.word(), bin, &agy_file, &agy_file) {
                let call = json!({
                    "toolCall": {"name": "run_command", "args": {"CommandLine": cmd}},
                    "cwd": folder,
                    "conversationId": conv.as_str()
                });
                let out = agy_hook(&s, &own, &call);
                assert_eq!(out.code, 0, "{}: {cmd}: {}", kind.word(), out.err);
            }
        }
    }
}

#[test]
fn read_job_run_log_save_allow_own_jobs_folder_and_ignore_repo_path() {
    let (s, folder) = world();
    let own_jobs = s.state_dir.join("jobs").join("sess-1");
    let other_jobs = s.state_dir.join("jobs").join("sess-2");
    let own_1_log = crate::world::bash_path(&own_jobs.join("1.log").to_string_lossy());
    let other_1_log = crate::world::bash_path(&other_jobs.join("1.log").to_string_lossy());
    let own_a_rs = crate::world::bash_path(&own_jobs.join("a.rs").to_string_lossy());
    let other_a_rs = crate::world::bash_path(&other_jobs.join("a.rs").to_string_lossy());

    for kind in crate::kinds::guarded() {
        let spec = crate::kinds::spec(kind);
        let own = json!({
            "kind": kind.word(),
            "folders": [&folder, own_jobs.to_string_lossy()],
            "jira_keys": []
        })
        .to_string();
        let bin = kind.binary();
        for (form, ok_cmd, bad_cmd) in [
            (
                "job",
                format!("{bin} read job auth 1 {own_1_log}"),
                format!("{bin} read job auth 1 {other_1_log}"),
            ),
            (
                "run-log",
                format!("{bin} read run-log auth 1 {own_1_log}"),
                format!("{bin} read run-log auth 1 {other_1_log}"),
            ),
            (
                "save",
                format!("{bin} read save auth 1 /outside/in/repo {own_a_rs}"),
                format!("{bin} read save auth 1 src/a.rs {other_a_rs}"),
            ),
        ] {
            if spec.has_form(prw_action::action::Word::Read, form) {
                let ok = bash(&s, &own, &folder, &ok_cmd);
                assert_eq!(ok.code, 0, "{}: {ok_cmd}: {}", kind.word(), ok.err);
                let bad = bash(&s, &own, &folder, &bad_cmd);
                assert!(refused(&bad), "{}: {bad_cmd}: {}", kind.word(), bad.err);
            }
        }
    }
}

#[test]
fn words_without_file_operands_and_help_unchanged() {
    let (s, folder) = world();
    let plan = limits("plan", &folder, &["PRJ-1"]);
    let fix = limits("fix", &folder, &["PRJ-1"]);
    for (limits_json, cmd) in [
        (&plan, "ticket-workflow jira comment --help"),
        (&plan, "ticket-workflow help"),
        (&plan, "ticket-workflow jira comment"),
        (&plan, "ticket-workflow jira row PRJ-1 orders#1 --remove"),
        (&plan, "ticket-workflow jira line PRJ-1 sec m --remove"),
        (
            &fix,
            "ticket-workflow question PRJ-1 --for dev --file note.json --note",
        ),
        (&plan, "ticket-workflow step PRJ-1 plan"),
    ] {
        let out = bash(&s, limits_json, &folder, cmd);
        assert_eq!(out.code, 0, "{cmd}: {}", out.err);
    }
}

#[test]
fn every_usage_file_operand_and_valued_file_flag_has_a_rule() {
    for flag in prw_action::wire::VALUED {
        if flag.ends_with("-file") || matches!(flag, "--file" | "--note" | "--diff" | "--folder") {
            assert!(
                crate::prwcall::FILE_RULES
                    .iter()
                    .any(|rule| rule.flags.contains(&flag)),
                "file flag {flag} has no entry in FILE_RULES"
            );
        }
    }

    let markers = [
        "<file>", "<file.", "<dir>", "<json>", "<body", "<path>", "@<file>",
    ];
    for kind in crate::kinds::guarded() {
        let bin = kind.binary();
        for allowed in crate::kinds::spec(kind).words {
            if allowed.name == prw_action::action::Word::Libfile {
                continue;
            }
            for &form in allowed.forms {
                if allowed.name == prw_action::action::Word::Read
                    && matches!(form, "refs" | "code" | "pr" | "log")
                {
                    continue;
                }
                let says = allowed.says_for(bin, form);
                let action_forms = prw_action::action::Action::forms(allowed.name);
                let has_file = markers
                    .iter()
                    .any(|m| says.contains(m) || action_forms.iter().any(|af| af.contains(m)));
                if has_file {
                    assert!(
                        crate::prwcall::FILE_RULES
                            .iter()
                            .any(|rule| rule.word == allowed.name && rule.form == form),
                        "usage for {} ({form}) names a file operand without a FILE_RULES row",
                        allowed.name
                    );
                }
            }
        }
    }
}

#[test]
fn every_guarded_kind_refuses_jira_credential_and_reading_tokens_folder() {
    let (s, folder) = world();
    let tokens_dir = s.state_dir.tokens();
    std::fs::create_dir_all(&tokens_dir).unwrap();
    let jira_token = tokens_dir.join("jira");
    std::fs::write(&jira_token, r#"{"email":"a@b.c","token":"secret"}"#).unwrap();

    for kind in crate::kinds::guarded() {
        let bin = kind.binary();
        let own = limits(kind.word(), &folder, &["PRJ-1"]);
        assert!(
            refused(&bash(&s, &own, &folder, &format!("{bin} jira credential"))),
            "{}: jira credential must be refused",
            kind.word()
        );
        assert!(
            refused(&hook(
                &s,
                &own,
                &json!({
                    "tool_name": "Read",
                    "tool_input": {"file_path": jira_token.to_str().unwrap()},
                    "cwd": folder
                })
            )),
            "{}: Read on tokens/jira must be refused",
            kind.word()
        );
        assert!(
            refused(&hook(
                &s,
                &own,
                &json!({
                    "tool_name": "Read",
                    "tool_input": {"file_path": "~/.pr-watch/tokens/jira"},
                    "cwd": folder
                })
            )),
            "{}: Read on ~/.pr-watch/tokens/jira must be refused",
            kind.word()
        );
    }
}

#[test]
fn words_file_outside_the_work_folder_is_refused() {
    let (s, folder) = world();
    let build = limits("build", &folder, &["PRJ-1"]);
    let outside = crate::world::outside_dir();
    for call in [
        format!("ticket-workflow step PRJ-1 done --words {outside}/hosts"),
        format!("ticket-workflow jira transition PRJ-1 31 --words {outside}/hosts"),
    ] {
        assert!(refused(&bash(&s, &build, &folder, &call)), "{call}");
    }
    for call in [
        "ticket-workflow step PRJ-1 done --words none",
        "ticket-workflow jira transition PRJ-1 31 --words none",
        "ticket-workflow jira transition PRJ-1 --words qa.md",
    ] {
        let said = bash(&s, &build, &folder, call);
        assert_eq!(said.code, 0, "{call}: {}", said.err);
    }
}

#[test]
fn a_words_value_never_poses_as_the_ticket() {
    let (s, folder) = world();
    let build = limits("build", &folder, &["PRJ-1"]);
    for call in [
        "ticket-workflow jira transition --words PRJ-1 PRJ-9 31",
        "ticket-workflow jira transition PRJ-9 --words PRJ-1",
        "ticket-workflow jira transition --words PRJ-1 PRJ-9",
    ] {
        assert!(refused(&bash(&s, &build, &folder, call)), "{call}");
    }
}
