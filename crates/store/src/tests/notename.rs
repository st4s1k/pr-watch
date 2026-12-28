use super::*;

const ON_THE_PR: &[&str] = &[
    "after",
    "app-draft",
    "app-ready",
    "asked",
    "asked-again",
    "asked-group",
    "asked-group-start",
    "before_fact",
    "branch-deleted",
    "branch-refused",
    "call",
    "called_for",
    "carry-tried",
    "checks-names",
    "claim",
    "claimsession",
    "conflict-base",
    "conflict-files",
    "conflict-unmerged",
    "continue-held",
    "criteria",
    "description_edited",
    "firstlook",
    "hand-ticked",
    "head-replaced",
    "held-asked",
    "hide-refused-seen",
    "hold",
    "holdname",
    "holdsince",
    "holdtaken",
    "holdunreached",
    "last_fact",
    "left-for-review",
    "macfault",
    "merged-gone",
    "notstarted",
    "ownerbeat",
    "pass start fault",
    "pass-asked",
    "pass-ended",
    "pass-ended-at",
    "pass-head",
    "pass-limit",
    "pass-mark",
    "pass-news",
    "pass-resume",
    "pass-session",
    "pass-short",
    "pass-stop-waits",
    "pass-words",
    "plan-stopped",
    "plan-wait",
    "pr-sign",
    "private-ended",
    "privreviewed",
    "privreviewed-on",
    "push-outcome",
    "push_note",
    "pushed",
    "pushhold",
    "pushlost",
    "queue",
    "read-tree",
    "rebase-held",
    "rebase-refused",
    "rebase-result",
    "rebase-start",
    "rebase-waits",
    "rebased-from",
    "refs-changed",
    "refs-changed-repos",
    "refs-checked",
    "refs-read",
    "refs-start",
    "refused",
    "rerun",
    "review-comments",
    "review-done",
    "review-dropped",
    "review-headsup",
    "review-moves",
    "review-note",
    "review-offered",
    "review-offered-at",
    "review-pass",
    "review-plan",
    "review-runs",
    "review-stopped",
    "review-unstarted",
    "reviewcard",
    "reviewsummary",
    "send-held",
    "send-held-sending",
    "settle-held",
    "squash-none",
    "staged-unread",
    "staged_message",
    "stopped-from",
    "switch-carry",
    "tellstopped",
    "text-changed",
    "text-read",
    "text-staged",
    "text-start",
    "ticket-changed",
    "ticket-decided-at",
    "ticket-read",
    "ticket-staged",
    "wait",
];

const ON_AN_ITEM: &[&str] = &[
    "answer-unread",
    "carried",
    "change",
    "closed",
    "comment-before",
    "finding",
    "fixat",
    "heard",
    "holdtold",
    "learned-thread",
    "mark",
    "merge-after",
    "messageaskdone",
    "messageaskseen",
    "met",
    "net",
    "nudged",
    "picked",
    "read",
    "rebased-changed",
    "rebased-same",
    "rides",
    "rounds",
    "said",
    "saidat",
    "saidfor",
    "settle-told",
    "waits",
];

const ON_A_JOB: &[&str] = &["fixblocked", "fixfails", "fixoff", "fixstarts"];

const ON_NO_PR: &[(&str, &str)] = &[
    ("asking", "fix-orders-7"),
    ("asks", "count"),
    ("build-waits", "KIT-143"),
    ("chat-chips-asked", "chat-1"),
    ("chat-first", "chat-1"),
    ("fable-until", "all"),
    ("finish late", "KIT-143"),
    ("github_login", "github.example.com"),
    ("github_login_at", "github.example.com"),
    ("github_teams", "github.example.com"),
    ("handover-failed", "fix-orders-7"),
    ("jira-by-hand-carried", "KIT-143"),
    ("jira-move", "KIT-143"),
    ("jira-own", "KIT-143 10001"),
    ("learned-retry", "a000007"),
    ("learned-rev", "1766400000000-0001"),
    ("learned-rules", "orders"),
    ("learned-run", "orders"),
    ("learned-seen", "a000007"),
    ("local-work", "KIT-143"),
    ("login-ends-told", "all"),
    ("lost-press", "KIT"),
    ("made-in-chat", "KIT-143"),
    ("main-ci", "orders"),
    ("main-turn", "orders"),
    ("mainred", "orders:main"),
    ("mainred", "orders:release#7"),
    ("merge-after-read", "KIT-143"),
    ("netstop", "fix-orders-7"),
    ("oldstate", "at"),
    ("opened", "fix-orders-7"),
    ("owes", "fix-orders-7"),
    ("owes-finish", "KIT-143"),
    ("owes-plan", "KIT-143"),
    ("owes-plan-again", "KIT-143"),
    ("owes-yours-again", "KIT-143"),
    ("own-task-kept", "KIT-143"),
    ("ownstop", "fix-orders-7"),
    ("plan-refused", "KIT-143"),
    ("plan-until", "claude"),
    ("provider-refused", "claude"),
    ("pr-opening", "KIT-143"),
    ("read-failing", "orders"),
    ("read-slow", "orders"),
    ("read-tried", "orders"),
    ("read-well", "orders"),
    ("refs-session", "review-orders-7"),
    ("repo-probe", "orders"),
    ("report-unread", "review-orders-7"),
    ("report-untold", "review-orders-7"),
    ("review-turn", "orders"),
    ("reviewrunning", "all"),
    ("rogue-seen", "all"),
    ("server-gone", "github.example.com"),
    ("session-did", "fix-orders-7/000000000100/000000001"),
    ("session-ended", "KIT-143"),
    ("session-model", "fix-orders-7"),
    ("session-turn", "fix-orders-7"),
    ("sessionbeat", "fix-orders-7"),
    ("skilltry", "fix-orders-7"),
    ("start-failed", "KIT-143"),
    ("started-day", "2026-12-22"),
    ("story-lines", "KIT-140 qa"),
    ("surface", "chat-1"),
    ("ticket-ask", "KIT-143"),
    ("ticket-auto", "KIT-143"),
    ("ticket-auto-top", "all"),
    ("ticket-base", "KIT-143"),
    ("ticket-base-held", "KIT-143"),
    ("ticket-branches", "all"),
    ("ticket-claim", "KIT-143"),
    ("ticket-comment", "KIT-143"),
    ("ticket-comment-print", "KIT-143"),
    ("ticket-comment-seen", "KIT-143"),
    ("ticket-comment-updated", "KIT-143"),
    ("ticket-decisions", "KIT-140"),
    ("ticket-dialog", "KIT-143"),
    ("ticket-left", "KIT-143/orders"),
    ("ticket-merged", "KIT-143"),
    ("ticket-not-mine", "KIT-143"),
    ("ticket-part", "KIT-143"),
    ("ticket-print-updated", "KIT-143"),
    ("ticket-questions", "KIT-143"),
    ("ticket-reply", "KIT-143"),
    ("ticket-round", "KIT-143"),
    ("ticket-sprint", "KIT-143"),
    ("ticket-stays", "KIT-143/orders"),
    ("ticket-steps", "KIT-143"),
    ("ticket-stopped-from", "KIT-143"),
    ("ticket-work", "KIT-143"),
    ("trust-asked", "fix-orders-7"),
    ("trust-restarted", "fix-orders-7"),
    ("usage-agy", "all"),
    ("usage-held", "claude"),
    ("usage-per-point", "claude"),
    ("usage-plan", "all"),
    ("usage-series", "claude"),
    ("usage-told", "all"),
    ("usage-waits", "agy:week"),
    ("wait", "KIT-143"),
    ("watchlog", "fix-orders-7"),
    ("watchlooks", "fix-orders-7"),
    ("watchnudge", "fix-orders-7"),
    ("watchsign", "fix-orders-7"),
    ("worklog", "fix-orders-7:KIT-143"),
];

const THE_PR_COMES_LATER: &[(&str, &str)] = &[
    ("reminded", "pr orders#7"),
    ("reread", "item orders#7/t1"),
    ("told", "fix-orders-7/orders#7"),
    ("toldat", "fix-orders-7/orders#7"),
];

fn read(kind: &str, key: &str) -> (Option<String>, Option<String>) {
    let full = note_name(kind, key);
    let name = NoteName::read(&full).unwrap();
    assert_eq!((name.kind, name.key), (kind, key));
    (
        name.pr().map(String::from),
        name.moved("orders#7", "shop#7"),
    )
}

#[test]
fn a_note_kept_under_a_pr_is_about_it_and_moves_with_it() {
    let items = ON_AN_ITEM.iter().map(|kind| (*kind, "/t1"));
    let forms = ON_THE_PR
        .iter()
        .map(|kind| (*kind, ""))
        .chain(items)
        .chain([
            ("review-run", "@2026-12-22T00:00:00Z"),
            ("rerun-of", " unit/build"),
            ("short-comment", "/conflict"),
            ("short-done", "/checks"),
            ("short-done-before", "/checks"),
        ]);
    for (kind, after) in forms {
        assert_eq!(
            read(kind, &format!("orders#7{after}")),
            (
                Some("orders#7".to_string()),
                Some(format!("note:{kind}:shop#7{after}"))
            ),
            "{kind}"
        );
    }
}

#[test]
fn a_note_of_a_job_is_about_its_pr_and_keeps_the_name_the_job_started_with() {
    for kind in ON_A_JOB {
        assert_eq!(
            read(kind, "fix-orders#7-2"),
            (Some("orders#7".to_string()), None),
            "{kind}"
        );
    }
}

#[test]
fn a_note_not_kept_under_a_pr_is_about_none() {
    for (kind, key) in ON_NO_PR.iter().chain(THE_PR_COMES_LATER) {
        assert_eq!(read(kind, key), (None, None), "{kind} {key}");
    }
}

#[test]
fn a_key_is_read_to_its_whole_repo_and_number_or_not_at_all() {
    for (key, pr) in [
        ("fix-tools#9/t1", Some("fix-tools#9")),
        ("fix-fix-tools#9-2", Some("fix-tools#9")),
        ("orders#77", Some("orders#77")),
        ("orders#7abc", None),
        ("orders#7-late", None),
        ("orders#", None),
        ("#7", None),
        ("acme/orders#7", None),
        ("https://example.com/orders#7", None),
    ] {
        assert_eq!(NoteName::pr_in(key), pr, "{key}");
        assert_eq!(read("said", key).1, None, "{key}");
    }
}

#[test]
fn a_pr_still_kept_under_its_owner_and_repo_moves_its_notes() {
    let name = NoteName {
        kind: "said",
        key: "acme/orders#7/t1",
    };
    assert!(name.is_under("acme/orders#7"));
    assert_eq!(
        name.moved("acme/orders#7", "orders#7").as_deref(),
        Some("note:said:orders#7/t1")
    );
}
