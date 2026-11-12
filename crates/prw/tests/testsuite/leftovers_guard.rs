//! Two guard rules the old app had (dev/specs/rust-parity.md, the `guard` and `handgrants` rows): a session writes in the
//! memory folder Claude Code gives it, and a handed change that names `git rebase --onto` or `git cherry-pick` lends it
//! to the PR's sessions in the PR's worktree. `prw` runs as a program with the fake gh.
use std::fs;

use serde_json::json;

use crate::common::fixworld::{at, thread, told_on, B};
use crate::common::ghworld::{answer, node, world_for};
use crate::common::guardworld::{bash, limits, refused, world};
use crate::common::World;

/// GitHub's world: PR 167 of yours with a finding of yours open.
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
fn a_session_writes_in_the_memory_folder_of_its_start_folder_and_nowhere_else_under_the_config() {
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
    // the sandbox lives in the temp folder, which a session may write in: give the hook another one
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

/// A folder of its own, outside the sandbox, for the hook's temp folder.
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
        dollar.err.contains("$") && !dollar.err.contains("no pipe"),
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
