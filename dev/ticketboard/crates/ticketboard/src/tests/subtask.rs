use serde_json::{json, Value};

use super::*;
use crate::board::{board, states, sub, Board};
use crate::clock;
use crate::fake::Fake;

fn prs() -> Value {
    Fake::new().fact("prs")
}

fn merged(prs: &mut Value, branch: &str, at: &str) {
    prs[branch]["state"] = json!("MERGED");
    prs[branch]["mergedAt"] = json!(at);
}

fn refs_with(repo: &str, branch: &str) -> Value {
    let mut refs = Fake::new().fact("refs");
    refs[repo]
        .as_array_mut()
        .expect("a list")
        .push(json!(branch));
    refs
}

#[test]
fn a_delegated_subtask_is_read_in_its_own_repo() {
    let b = board(&Fake::new(), "");
    let s = sub(&b, "ABC-101");
    assert_eq!(s.repo, Some(PathBuf::from("/work/acme-platform")));
    assert_eq!(states(s), ["done", "done", "done", "done", "done", "todo"]);
    assert_eq!(
        (s.state.as_str(), s.tone),
        ("approved · PR #353", Tone::Green)
    );
}

#[test]
fn an_open_pr_with_ci_running_is_handing_over_with_ci_green_hand_over_is_done() {
    let s = board(&Fake::new(), "");
    let s = sub(&s, "ABC-102");
    assert_eq!(states(s), ["done", "done", "done", "done", "now", "todo"]);
    assert_eq!(
        (
            s.steps[4].fact.as_str(),
            s.steps[5].fact.as_str(),
            s.state.as_str(),
            s.tone
        ),
        (
            "PR #152 into feature/ABC-99 · CI running",
            "after #150 merges",
            "CI running · PR #152",
            Tone::Blue
        )
    );
    let b = board(&Fake::new().with(json!({"runs": {}}), Value::Null), "");
    let green = sub(&b, "ABC-102");
    assert_eq!(
        (
            green.steps[4].state.word(),
            green.state.as_str(),
            green.steps[4].fact.as_str()
        ),
        (
            "done",
            "in review · PR #152",
            "PR #152 into feature/ABC-99 · CI passed"
        )
    );
    // a check that is not required failed: noted, not a CI failure
    assert_eq!(
        (green.prs[0].ci.as_str(), green.prs[0].ci_optional),
        ("CI: 1 passed · 1 optional check failed", 1)
    );
}

#[test]
fn an_active_subtask_says_what_is_true_no_branch_drafted_ready_for_pr_never_branching_or_handing_over(
) {
    let free = [
        (
            "- push only after #353 merges (`0.4.20` not released before that)\n",
            "",
        ),
        (
            "- [ ] bump `letters.version` 0.4.18 → 0.4.20 once released\n",
            "",
        ),
        (
            "## In progress\n",
            "## In progress\n\n- **ABC-103**: started.\n",
        ),
    ];
    let b = board(&Fake::edited(&free), "");
    let drafted = sub(&b, "ABC-103");
    let draft = (
        "**Drafted: `draft-ABC-103/ABC-103.patch`** (+ README), applies on staged ABC-102.\n",
        "",
    );
    let b = board(&Fake::edited(&[&free[..], &[draft]].concat()), "");
    let bare = sub(&b, "ABC-103");
    assert_eq!(
        (
            drafted.state.as_str(),
            drafted.tone,
            bare.state.as_str(),
            bare.tone
        ),
        ("drafted", Tone::Blue, "no branch", Tone::Blue)
    );
    let mut p = prs();
    p.as_object_mut().expect("PRs").remove("feature/ABC-102"); // all ticked, no PR yet
    let ready = Fake::edited(&[(
        "- [ ] full reactor green → code-style",
        "- [x] full reactor green → code-style",
    )])
    .with(json!({"prs": p}), Value::Null);
    assert_eq!(sub(&board(&ready, ""), "ABC-102").state, "ready for PR");
}

#[test]
fn failed_ci_and_a_merged_pr() {
    let failed = json!({"feature/ABC-102": [{"databaseId": 1, "status": "completed", "conclusion": "failure",
            "workflowName": "pack-deploy", "headSha": "3a85a208", "event": "workflow_dispatch"}]});
    let b = board(&Fake::new().with(json!({"runs": failed}), Value::Null), "");
    let s = sub(&b, "ABC-102");
    assert_eq!(
        (s.steps[4].state.word(), s.state.as_str(), s.tone),
        ("failed", "CI failed · PR #152", Tone::Red)
    );
    let mut p = prs();
    merged(&mut p, "feature/ABC-101", "2026-10-05T14:00:00Z");
    let b = board(&Fake::new().with(json!({"prs": p}), Value::Null), "");
    let m = sub(&b, "ABC-101");
    assert_eq!((m.done, m.state.as_str()), (6, "merged · PR #353"));
}

#[test]
fn checks_a_newer_push_cancelled_are_not_a_failure_a_required_check_that_failed_is() {
    let cancelled = json!({"152": [{"name": "build", "bucket": "cancel"}, {"name": "build", "bucket": "pending"}]});
    let b = board(
        &Fake::new().with(json!({"checks": cancelled, "runs": {}}), Value::Null),
        "",
    );
    assert_eq!(sub(&b, "ABC-102").state, "CI running · PR #152");
    let required = json!({"152": [{"name": "test", "bucket": "fail", "required": true}, {"name": "scan", "bucket": "pass"}]});
    let b = board(
        &Fake::new().with(json!({"checks": required, "runs": {}}), Value::Null),
        "",
    );
    let s = sub(&b, "ABC-102");
    assert_eq!(
        (s.state.as_str(), s.next.as_str()),
        ("CI failed · PR #152", "Fix CI on PR #152 (test)")
    );
}

#[test]
fn a_drafted_subtask_without_a_branch_waits_active_is_the_checked_out_branch_and_in_progress() {
    let b = board(&Fake::new(), "");
    let s = sub(&b, "ABC-103");
    assert_eq!(states(s), ["todo", "done", "done", "todo", "todo", "todo"]);
    assert_eq!(
        (
            s.steps[0].fact.as_str(),
            s.state.as_str(),
            s.waits.as_str(),
            s.tone
        ),
        (
            "no branch yet, draft in draft-ABC-103/",
            "drafted · waits for #353",
            "#353 to merge, then the 0.4.20 release",
            Tone::Amber
        )
    );
    let keys = |pick: fn(&Subtask) -> bool| -> Vec<&str> {
        b.subtasks
            .iter()
            .filter(|x| pick(x))
            .map(|x| x.key.as_str())
            .collect()
    };
    assert_eq!(keys(|x| x.active), ["ABC-101", "ABC-102"]);
    assert_eq!(keys(|x| x.current), ["ABC-102"]);
}

#[test]
fn blocked_only_when_the_blocker_section_names_it() {
    assert!(!board(&Fake::new(), "")
        .subtasks
        .iter()
        .any(|s| s.group == "blocked"));
    let blocked = Fake::edited(&[(
        "## Blocker: none for the code",
        "## Blocker: ABC-103 needs the 0.4.20 release",
    )]);
    let b = board(&blocked, "");
    let s = sub(&b, "ABC-103");
    assert_eq!(
        (s.group.as_str(), s.state.as_str()),
        ("blocked", "blocked · ABC-103 needs the 0.4.20 release")
    );
}

#[test]
fn an_open_follow_up_pr_is_the_live_one() {
    let mut p = prs();
    merged(&mut p, "feature/ABC-101", "2026-10-05T14:00:00Z");
    p["feature/ABC-101-fix"] = json!({"number": 360, "state": "OPEN", "baseRefName": "main", "headRefOid": "aa",
            "url": "https://github.example/acme/acme-platform/pull/360", "title": ""});
    let refs = refs_with("acme-platform", "feature/ABC-101-fix");
    let b = board(
        &Fake::new().with(json!({"prs": p, "refs": refs}), Value::Null),
        "",
    );
    let s = sub(&b, "ABC-101");
    assert_eq!(
        (
            s.done,
            s.state.as_str(),
            s.active,
            s.steps[5].fact.as_str(),
            s.next.as_str()
        ),
        (
            6,
            "follow-ups · PR #360",
            true,
            "#353 merged 2026-10-05, follow-up #360 open",
            "Get PR #360 reviewed"
        )
    );
    let seen: Vec<_> = s
        .prs
        .iter()
        .map(|p| (p.number, p.state.as_str(), p.follow, p.status.as_str()))
        .collect();
    assert_eq!(
        seen,
        [
            (353, "MERGED", false, "merged"),
            (360, "OPEN", true, "in review")
        ]
    );
}

#[test]
fn every_open_follow_up_pr_shows_hand_over_is_the_subtasks_own_pr() {
    let mut p = prs();
    merged(&mut p, "feature/ABC-101", "2026-10-05");
    let mut refs = Fake::new().fact("refs");
    for (n, b) in [(362, "feature/ABC-101-bundle"), (369, "feature/ABC-101-void")] {
        p[b] = json!({"number": n, "state": "OPEN", "baseRefName": "main", "headRefOid": n.to_string(), "url": "u", "title": ""});
        refs["acme-platform"]
            .as_array_mut()
            .expect("a list")
            .push(json!(b));
    }
    let checks = json!({"369": [{"name": "build", "bucket": "pending"}], "362": [{"name": "build", "bucket": "pass"}]});
    let b = board(
        &Fake::new().with(
            json!({"prs": p, "refs": refs, "checks": checks}),
            Value::Null,
        ),
        "",
    );
    let s = sub(&b, "ABC-101");
    assert_eq!(s.state, "follow-ups · PR #362, #369");
    // Hand over is the subtask's own PR: done, whatever the follow-ups' CI does; theirs is on their own lines
    assert_eq!(states(s), ["done"; 6]);
    assert_eq!(
        (
            s.steps[4].fact.as_str(),
            s.steps[5].fact.as_str(),
            s.next.as_str()
        ),
        (
            "PR #353 into main",
            "#353 merged 2026-10-05, follow-ups #362, #369 open",
            "Wait for CI on PR #369, then for its review"
        )
    );
    let cis: Vec<_> = s.prs.iter().map(|p| (p.number, p.ci.as_str())).collect();
    assert_eq!(
        cis,
        [(353, ""), (362, "CI: 1 passed"), (369, "CI: 1 running")]
    );
}

#[test]
fn a_merged_subtask_still_named_in_in_progress_is_not_active() {
    let mut p = prs();
    p["feature/ABC-101"]["state"] = json!("MERGED");
    let b = board(&Fake::new().with(json!({"prs": p}), Value::Null), "");
    assert!(!sub(&b, "ABC-101").active);
}

#[test]
fn the_blocker_reason_is_the_subtasks_own_see_blocker_becomes_the_blockers_plan() {
    let overlap = Fake::new_ticket().edit(crate::fake::WORK, |t| {
        t.replace(
            "## Blocker: none for the code",
            "## Blocker / overlap\n\n- **ABC-103 overlaps PR #68 (ABC-102 helps).** More.",
        )
    });
    let b = board(&overlap, "ABC-100");
    assert_eq!(
        sub(&b, "ABC-103").state,
        "blocked · overlaps PR #68 (ABC-102 helps)"
    );
    assert_ne!(sub(&b, "ABC-102").group, "blocked");
    let named = overlap.edit(crate::fake::WORK, |t| {
        t.replace(
            "### ABC-103 (invoices),",
            "### ABC-103 (blocked on #68) (invoices),",
        )
    });
    assert_eq!(
        sub(&board(&named, "ABC-100"), "ABC-103").state,
        "blocked · on #68"
    );
    let plan = Fake::new_ticket().edit(crate::fake::WORK, |t| {
            t.replace(
                "## Blocker: none for the code",
                "## Blocker / overlap\n\n- **ABC-103 overlaps PR #68.** It adds the same rule.\n  Plan: when #68 merges, check the rule; if #68 drops it, add it here.",
            )
            .replace("- [ ] AC 2: first email", "- [ ] see Blocker\n- [ ] AC 2: first email")
        });
    let b = board(&plan, "ABC-100");
    let s = sub(&b, "ABC-103");
    assert_eq!(s.next, "when #68 merges, check the rule");
    assert_eq!(
            s.blocker,
            "ABC-103 overlaps PR #68. It adds the same rule. Plan: when #68 merges, check the rule; if #68 drops it, add it here."
        );
}

#[test]
fn several_repos_a_suffix_only_branch_is_the_subtasks_a_wait_names_the_repo_every_repo_with_the_key_gets_a_row(
) {
    let tests = json!({"acme-invoices": ["feature/ABC-103-tests", "feature/ABC-102", "main"]});
    let b = board(&Fake::new().with(json!({"refs": tests}), Value::Null), "");
    let s = sub(&b, "ABC-103");
    assert_eq!(
        (s.has_branch, s.branch.as_str(), s.steps[0].state.word()),
        (true, "feature/ABC-103-tests", "done")
    );
    let named = Fake::edited(&[(
        "push only after #353 merges",
        "push only after platform #353 merges",
    )]);
    assert_eq!(
        sub(&board(&named, ""), "ABC-103").waits,
        "platform #353 to merge, then the 0.4.20 release"
    );
    let refs = json!({"acme-invoices": ["feature/ABC-102", "main"], "acme-platform": ["feature/ABC-101", "main"],
            "acme-billing": ["feature/ABC-103-fix", "main"], "acme-tools": ["main"]});
    let prs = json!({"acme-billing": {"feature/ABC-103-fix": {"number": 7, "state": "OPEN", "baseRefName": "main",
            "title": "[ABC-103] Fix", "url": "https://github.example/acme/acme-billing/pull/7"}}});
    let siblings = json!([
        "acme-billing",
        "acme-invoices",
        "acme-platform",
        "acme-tools"
    ]);
    let fake = Fake::new().with(
        json!({"refs": refs, "repo_prs": prs, "siblings": siblings}),
        Value::Null,
    );
    let b = board(&fake, "");
    let rows: Vec<_> = b
        .subtasks
        .iter()
        .filter(|x| x.key == "ABC-103")
        .map(|x| (x.id.as_str(), x.part.as_str(), x.repo.clone()))
        .collect();
    assert_eq!(
        rows,
        [
            (
                "ABC-103",
                "invoices",
                Some(PathBuf::from("/work/acme-invoices"))
            ),
            (
                "ABC-103@billing",
                "billing",
                Some(PathBuf::from("/work/acme-billing"))
            )
        ]
    );
    let billing = b
        .subtasks
        .iter()
        .find(|x| x.id == "ABC-103@billing")
        .expect("a billing row");
    assert_eq!(
        (billing.branch.as_str(), billing.state.as_str()),
        ("feature/ABC-103-fix", "in review · PR #7")
    );
    // its Where names platform: read there already
    let ids: Vec<_> = b
        .subtasks
        .iter()
        .filter(|x| x.key == "ABC-101")
        .map(|x| x.id.as_str())
        .collect();
    assert_eq!(ids, ["ABC-101"]);
}

#[test]
fn a_todo_line_is_about_verify_hand_over_tests_or_code() {
    let cases = [
        ("full reactor green → code-style", "verify"),
        ("Verify the letter", "verify"),
        ("stage the files", "hand"),
        ("hand over the PR", "hand"),
        ("pushed it", "code"), // \bpush\b is a whole word
        ("stage the tests", "hand"),
        ("add tests for the rule", "tests"),
        ("AC 2: first email", "tests"),
        ("the contest", "code"),
        ("write the rule", "code"),
    ];
    for (text, want) in cases {
        assert_eq!(kind(text), want, "{text}");
    }
}

#[test]
fn a_todo_block_waits_on_a_pr_to_merge_and_a_version_to_be_released() {
    let wait = |text: &str| {
        waits_for(&TodoBlock {
            text: text.into(),
            ..TodoBlock::default()
        })
    };
    let w = wait(
        "- push only after platform #358 merges
- bump 0.4.18 → 0.4.20 once released",
    );
    assert_eq!(
        (w.pr.as_str(), w.version.as_str()),
        ("platform #358", "0.4.20")
    );
    assert_eq!(w.text, "platform #358 to merge, then the 0.4.20 release");
    assert_eq!(wait("only after #353 merges").pr, "#353");
    assert_eq!(wait("only after #353 lands").pr, "");
    assert_eq!(wait("only after the platform #1 merges").pr, "");
    assert_eq!(wait("→ `0.4.20`\n  once released").version, "0.4.20"); // a wrapped line
    assert_eq!(wait("this needs 0.4.20 first").version, "0.4.20");
    assert_eq!(wait("this needs a 0.4.20").version, "");
    assert_eq!(wait("→ 0.4.20 not yet").version, "");
}

#[test]
fn the_notes_tell_the_tests_run() {
    assert_eq!(
        tests_fact("full reactor run green (101 modules): 424 tests"),
        "full reactor run green (101 modules): 424 tests"
    );
    assert_eq!(
        tests_fact("a full build green: 12 tests, all fine"),
        "full build green: 12 tests"
    );
    assert_eq!(
        tests_fact("full reactor run green, no count\nmodule tests green: a, b\nmore"),
        "module tests green: a, b"
    );
    assert_eq!(tests_fact("full build green"), "");
    assert_eq!(
        tests_fact(&format!("module tests green: {}", "x".repeat(80)))
            .chars()
            .count(),
        60
    );
}

#[test]
fn the_stack_names_the_pr_of_a_branch_a_drafted_line_and_a_plan_are_found() {
    let work = Work {
        stack: "#150 `feature/ABC-99` on main\n#149 feature/ABC-98".into(),
        ..Work::default()
    };
    assert_eq!(stack_pr(Some(&work), "feature/ABC-99"), "#150");
    assert_eq!(stack_pr(Some(&work), "feature/ABC-98"), "#149");
    assert_eq!(stack_pr(Some(&work), "feature/ABC-1"), "");
    assert_eq!(stack_pr(None, "feature/ABC-1"), "");
    assert!(drafted_in("**Drafted: x**") && drafted_in("a\nDrafted: y"));
    assert!(!drafted_in("not Drafted") && !drafted_in("- Drafted"));
    assert_eq!(
        plan_of("It adds it. Plan: when #68 merges\nmore"),
        Some("when #68 merges")
    );
    assert_eq!((plan_of("Plan:"), plan_of("AirPlan: x")), (None, None));
    assert_eq!(without_key_tag("[ABC-12]  Fix it"), "Fix it");
    assert_eq!(
        (
            without_key_tag("[abc-12] Fix"),
            without_key_tag("[ABC-] Fix")
        ),
        ("[abc-12] Fix", "[ABC-] Fix")
    );
}

#[test]
fn with_no_feature_branch_the_first_other_branch_by_name_is_the_subtasks() {
    let refs =
        json!({"acme-invoices": ["hotfix/ABC-103", "bugfix/ABC-103", "feature/ABC-102", "main"]});
    let b = board(&Fake::new().with(json!({"refs": refs}), Value::Null), "");
    assert_eq!(sub(&b, "ABC-103").branch, "bugfix/ABC-103");
}

#[test]
fn an_open_pr_carries_its_head_and_checks_a_pr_with_none_carries_neither() {
    let head = format!("5630c9f{}", "a".repeat(33));
    let job = "https://github.example/acme/acme-invoices/actions/runs/7/job/9";
    let fake = Fake::new();
    let mut checks = fake.fact("checks");
    checks["152"]
        .as_array_mut()
        .expect("a list")
        .push(json!({"name": "test", "bucket": "fail", "required": true, "url": job}));
    let b = board(
        &fake.with(
            json!({"reviews": {"152": {"head": head}}, "checks": checks}),
            Value::Null,
        ),
        "",
    );
    let pr = &sub(&b, "ABC-102").prs[0];
    let last = pr.checks.last().expect("a check");
    assert_eq!(pr.head, head);
    assert_eq!(
        (
            last.name.as_str(),
            last.bucket.as_str(),
            last.required,
            last.url.as_str(),
            last.note.as_str()
        ),
        ("test", "fail", true, job, "")
    );
    // no review head, no deploy run: the fixture's own PRs carry neither
    let bare = board(&Fake::new(), "");
    assert!(sub(&bare, "ABC-103").prs.is_empty());
    for p in bare.subtasks.iter().flat_map(|s| &s.prs) {
        assert_eq!((p.head.as_str(), p.deploy.is_none()), ("", true));
    }
}

#[test]
fn a_pr_merged_in_the_last_3_days_carries_its_deploy_run_asked_once_for_a_repo_and_base_an_older_one_is_not_asked(
) {
    const RUN: &str = "https://github.example/acme/acme-platform/actions/runs/424049";
    let now = 1_791_547_200; // 2026-10-09 12:00 UTC, in seconds
    let day = |n: i64| clock::stamp(now - n * clock::DAY);
    let mut p = prs();
    merged(&mut p, "feature/ABC-101", &day(1));
    merged(&mut p, "feature/ABC-102", &day(4));
    let ok = json!({"status": "completed", "conclusion": "success", "workflowName": "Pack / Deploy",
        "createdAt": clock::stamp(now - 3600), "url": RUN});
    let world = Fake::new().with(
        json!({"prs": p, "now_ms": now * 1000, "push_runs": {"github.example/acme/acme-platform": [ok]}}),
        Value::Null,
    );
    let b = board(&world, "");
    let deploy = |b: &Board, key: &str| sub(b, key).prs[0].deploy.clone();
    assert_eq!(
        deploy(&b, "ABC-101"),
        Some(Deploy {
            state: "deployed".into(),
            run: RUN.into()
        })
    );
    assert_eq!(deploy(&b, "ABC-102"), None);
    assert_eq!(
        *world.push_asked.lock().expect("the record"),
        ["github.example/acme/acme-platform main"]
    );
    // GitHub gives no answer: no deploy, not "merged" by mistake
    let none = board(&world.with(json!({"key_prs": null}), Value::Null), "");
    assert_eq!(deploy(&none, "ABC-101"), None);
}
