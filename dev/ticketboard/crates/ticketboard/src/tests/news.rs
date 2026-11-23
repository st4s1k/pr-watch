use std::collections::BTreeMap;
use std::path::Path;

use serde_json::json;

use super::*;
use crate::board::board;
use crate::facts::{Check, PrSay};
use crate::fake::{Fake, CWD, TICKETS};
use crate::jira::News;
use crate::linked::Deploy;
use crate::locate::Story;
use crate::subtask::Pr;

const JOB: &str = "https://github.example/acme/acme-invoices/actions/runs/7/job/9";
const PAGE: &str = "https://github.example/acme/acme-invoices/pull/152";
const LEAD: &str = "PR #152 in acme-invoices (ABC-102: Publish revision from invoices.revision): ";
const MOVED: &str = "main moved to c275aab: update this branch so the checks run on it";
const RUN: &str = "https://github.example/acme/acme-invoices/actions/runs/424049";

fn head() -> String {
    format!("1edced6{}", "a".repeat(33))
}

fn check(name: &str, bucket: &str, required: bool) -> Check {
    Check {
        name: name.to_string(),
        bucket: bucket.to_string(),
        required,
        url: JOB.to_string(),
        note: String::new(),
    }
}

fn red() -> Check {
    check("test", "fail", true)
}

fn stale(bucket: &str, note: &str) -> Check {
    Check {
        url: "https://github.example/acme/acme-invoices/actions/runs/1".to_string(),
        note: note.to_string(),
        ..check("Stale main", bucket, true)
    }
}

/// The fixture's subtasks, with PR `number` changed by `change`.
fn with_pr(number: u64, change: impl Fn(&mut Pr)) -> Vec<Subtask> {
    let mut subtasks = board(&Fake::new(), "").subtasks;
    for pr in subtasks.iter_mut().flat_map(|s| s.prs.iter_mut()) {
        if pr.number == number {
            change(pr);
        }
    }
    subtasks
}

/// PR 152 of the fixture with this head and these checks.
fn checks(list: Vec<Check>, head: &str) -> Vec<Subtask> {
    with_pr(152, |p| {
        p.head = head.to_string();
        p.checks = list.clone();
    })
}

fn ci_of(subtasks: &[Subtask]) -> Vec<(String, String, bool)> {
    let items = ci(subtasks).expect("a PR with a head");
    items
        .into_iter()
        .map(|i| (i.key, i.line, i.quiet))
        .collect()
}

fn one(key: &str, line: &str, quiet: bool) -> (String, String, bool) {
    (key.to_string(), line.to_string(), quiet)
}

#[test]
fn a_required_check_red_on_a_head_gives_one_item_with_its_job_link() {
    let got = ci_of(&checks(vec![red()], &head()));
    let line = format!("{LEAD}test on 1edced6: red ({JOB})");
    assert_eq!(
        got,
        [one(&format!("{PAGE} 1edced6 test red"), &line, false)]
    );
}

#[test]
fn green_gives_a_quiet_item_a_new_head_gives_another_and_a_skipped_one_says_skipped() {
    let green = ci_of(&checks(vec![check("test", "pass", true)], &head()));
    let line = format!("{LEAD}test on 1edced6: green");
    assert_eq!(
        green,
        [one(&format!("{PAGE} 1edced6 test green"), &line, true)]
    );
    let head2 = format!("9bc0d3e{}", "b".repeat(33));
    let next = ci_of(&checks(vec![check("test", "pass", true)], &head2));
    assert_eq!(next[0].0, format!("{PAGE} 9bc0d3e test green"));
    assert_eq!(next[0].1, format!("{LEAD}test on 9bc0d3e: green"));
    let skipped = ci_of(&checks(vec![check("test", "skipping", true)], &head2));
    assert_eq!(skipped[0].0, format!("{PAGE} 9bc0d3e test skipped"));
    assert_eq!(skipped[0].1, format!("{LEAD}test on 9bc0d3e: skipped"));
}

#[test]
fn only_a_check_github_marks_required_is_told_pending_and_cancelled_are_not() {
    let list = vec![
        check("test", "fail", false),
        check("build", "pending", true),
        check("lint", "cancel", true),
        check("scan", "pass", false),
    ];
    assert_eq!(ci_of(&checks(list.clone(), &head())), []);
    let mut more = list;
    more.push(check("build", "fail", true));
    let got = ci_of(&checks(more, &head()));
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].1, format!("{LEAD}build on 1edced6: red ({JOB})"));
}

#[test]
fn stale_main_a_status_has_its_own_words_and_the_prs_page_stale_main_a_job_is_another_check() {
    let both = vec![stale("fail", MOVED), check("stale-main", "pass", true)];
    let got = ci_of(&checks(both, &head()));
    assert_eq!(
        got,
        [
            one(
                &format!("{PAGE} 1edced6 Stale main@c275aab red"),
                &format!("{LEAD}Stale main on 1edced6: red, \"{MOVED}\" ({PAGE})"),
                false
            ),
            one(
                &format!("{PAGE} 1edced6 stale-main green"),
                &format!("{LEAD}stale-main on 1edced6: green"),
                true
            ),
        ]
    );
    let moved = "main moved to d00d1e5: update this branch so the checks run on it";
    let again = ci_of(&checks(vec![stale("fail", moved)], &head()));
    assert_eq!(again[0].0, format!("{PAGE} 1edced6 Stale main@d00d1e5 red")); // each move of main is its own key
    let latest = ci_of(&checks(
        vec![stale("pass", "Checks run on the latest main (d00d1e5)")],
        &head(),
    ));
    assert_eq!(
        latest,
        [one(
            &format!("{PAGE} 1edced6 Stale main@d00d1e5 green"),
            &format!("{LEAD}Stale main on 1edced6: green"),
            true
        )]
    );
}

#[test]
fn the_main_of_a_stale_main_note_is_its_first_seven_letters_in_either_form() {
    assert_eq!(main_of("main moved to C275AAB9: update"), "C275AAB");
    assert_eq!(main_of("Moved to   c275aab"), "c275aab");
    assert_eq!(
        main_of("Checks run on the latest main (c275aab12)"),
        "c275aab"
    );
    assert_eq!(main_of("moved to abc"), ""); // too short: a later match is still looked for
    assert_eq!(main_of("moved to abc, then moved to 1234567"), "1234567");
    assert_eq!(main_of("nothing here"), "");
    assert_eq!(main_of("moved to ünï"), "");
}

#[test]
fn no_head_and_no_deploy_gives_no_ci_pending_alone_gives_none_to_tell() {
    assert_eq!(ci(&board(&Fake::new(), "").subtasks), None); // GitHub gave nothing: no store yet
    assert_eq!(
        ci_of(&checks(vec![check("build", "pending", true)], &head())),
        []
    );
}

#[test]
fn a_closed_or_merged_pr_is_told_no_checks_and_a_check_with_no_head_is_not_keyed() {
    for state in ["MERGED", "CLOSED"] {
        let subtasks = with_pr(152, |p| {
            p.head = head();
            p.checks = vec![red()];
            p.state = state.to_string();
        });
        assert_eq!(ci_of(&subtasks), []);
    }
    let headless = checks(vec![red()], "");
    assert_eq!(ci(&headless), None);
}

fn merged_with(deploy: Option<(&str, &str)>) -> Vec<Subtask> {
    with_pr(152, |p| {
        p.state = "MERGED".to_string();
        p.base = "main".to_string();
        p.deploy = deploy.map(|(state, run)| Deploy {
            state: state.to_string(),
            run: run.to_string(),
        });
    })
}

const DONE: &str = "PR #152 in acme-invoices (ABC-102: Publish revision from invoices.revision) is merged into main, and its deploy run on main";

#[test]
fn a_merged_prs_deploy_run_ending_green_gives_a_quiet_item_failed_one_with_its_link_running_none() {
    let green = ci_of(&merged_with(Some(("deployed", RUN))));
    assert_eq!(
        green,
        [one(
            &format!("{PAGE} deployed"),
            &format!("{DONE} ended green ({RUN})"),
            true
        )]
    );
    let failed = ci_of(&merged_with(Some(("deploy failed", RUN))));
    assert_eq!(
        failed,
        [one(
            &format!("{PAGE} deploy failed"),
            &format!("{DONE} failed ({RUN})"),
            false
        )]
    );
    assert_eq!(ci_of(&merged_with(Some(("deploying", RUN)))), []);
    assert_eq!(ci(&merged_with(None)), None); // older than 3 days, or none yet
    let no_run = ci_of(&merged_with(Some(("deployed", ""))));
    assert_eq!(no_run[0].1, format!("{DONE} ended green"));
}

#[test]
fn a_check_line_and_a_deploy_line_come_in_the_order_of_the_subtasks() {
    let mut subtasks = with_pr(152, |p| {
        p.head = head();
        p.checks = vec![red()];
    });
    for pr in subtasks.iter_mut().flat_map(|s| s.prs.iter_mut()) {
        if pr.number == 353 {
            pr.state = "MERGED".to_string();
            pr.deploy = Some(Deploy {
                state: "deployed".to_string(),
                run: RUN.to_string(),
            });
        }
    }
    let got = ci_of(&subtasks);
    assert_eq!(got.len(), 2);
    assert!(got[0].1.contains("is merged into"), "{got:?}"); // ABC-101 comes before ABC-102
    assert!(got[1].1.contains("test on 1edced6: red"), "{got:?}");
}

fn say(key: &str, id: &str, kind: &str, by: &str, place: &str, text: &str, url: &str) -> PrSay {
    PrSay {
        key: key.to_string(),
        id: id.to_string(),
        kind: kind.to_string(),
        by: by.to_string(),
        place: place.to_string(),
        text: text.to_string(),
        url: url.to_string(),
    }
}

fn thread() -> PrSay {
    say(
        "C1",
        "T1",
        "thread",
        "rev.one",
        "src/Invoice.kt:42",
        "Why null?",
        "https://github.example/c1",
    )
}

fn says(list: Vec<PrSay>, state: &str) -> Vec<Subtask> {
    with_pr(152, |p| {
        p.said = list.clone();
        p.state = state.to_string();
    })
}

fn lines(items: &[Item]) -> Vec<(&str, &str)> {
    items
        .iter()
        .map(|i| (i.key.as_str(), i.line.as_str()))
        .collect()
}

const THREAD: &str = "PR #152 in acme-invoices (ABC-102: Publish revision from invoices.revision): review thread by rev.one on src/Invoice.kt:42: \"Why null?\" (thread T1, https://github.example/c1)";

#[test]
fn a_new_thread_gives_one_item_a_reply_is_another_key_an_answered_one_is_gone() {
    let got = comments(&says(vec![thread()], "OPEN"));
    assert_eq!(lines(&got), [("C1", THREAD)]);
    let reply = say(
        "C2",
        "T1",
        "thread",
        "rev.one",
        "src/Invoice.kt:42",
        "Why null?",
        "https://github.example/c1",
    );
    assert_eq!(
        lines(&comments(&says(vec![reply], "OPEN"))),
        [("C2", THREAD)]
    );
    assert_eq!(comments(&says(vec![], "OPEN")), []);
}

#[test]
fn the_other_kinds_name_the_pr_the_author_the_first_words_and_the_id_with_its_link() {
    let list = vec![
        say(
            "k1",
            "k1",
            "comment",
            "rev.two",
            "",
            "Add a test",
            "https://github.example/k1",
        ),
        say(
            "k2",
            "k2",
            "changes",
            "rev.three",
            "",
            "",
            "https://github.example/k2",
        ),
        say(
            "k3",
            "k3",
            "review",
            "rev.four",
            "",
            "Some thoughts",
            "https://github.example/k3",
        ),
    ];
    let got = comments(&says(list, "OPEN"));
    assert_eq!(
        lines(&got),
        [
            ("k1", &*format!("{LEAD}conversation comment by rev.two: \"Add a test\" (comment k1, https://github.example/k1)")),
            ("k2", &*format!("{LEAD}review asking for changes by rev.three (review k2, https://github.example/k2)")),
            ("k3", &*format!("{LEAD}review by rev.four: \"Some thoughts\" (review k3, https://github.example/k3)")),
        ]
    );
}

#[test]
fn a_merged_pr_is_told_no_comments() {
    assert_eq!(comments(&says(vec![thread()], "MERGED")), []);
}

fn open_pr_count(subtasks: &[Subtask]) -> usize {
    merged(subtasks).0.len()
}

#[test]
fn a_pr_merged_gives_one_item_keyed_by_its_url_with_who_waited_for_it() {
    let url353 = "https://github.example/acme/acme-platform/pull/353";
    let (open, said) = merged(&board(&Fake::new(), "").subtasks);
    assert_eq!(open, [url353, PAGE]);
    assert_eq!(said, []);
    let after = with_pr(353, |p| p.state = "MERGED".to_string());
    let (open, said) = merged(&after);
    assert_eq!(open, [PAGE]);
    assert_eq!(
        lines(&said),
        [(url353, "PR #353 in acme-platform (ABC-101: Add optional revision to InvoiceIssued) is merged into main. ABC-103 waited for it.")]
    );
    assert_eq!(open_pr_count(&after), 1);
}

#[test]
fn a_waiting_number_is_matched_whole_and_a_pr_merged_twice_over_is_told_once() {
    let mut subtasks = with_pr(353, |p| p.state = "MERGED".to_string());
    subtasks[2].waits = "#3531 to merge".to_string();
    let (_, said) = merged(&subtasks);
    assert!(!said[0].line.contains("waited"), "{}", said[0].line);
    subtasks[2].waits = "#353, then more; #353".to_string();
    assert!(merged(&subtasks).1[0]
        .line
        .ends_with(" ABC-103 waited for it."));
    let again = subtasks[0].prs[0].clone();
    subtasks[1].prs.push(again); // the same PR under another subtask
    assert_eq!(merged(&subtasks).1.len(), 1);
}

fn event(key: &str, who: &str, kind: &str, what: &str, url: &str) -> News {
    News {
        key: key.to_string(),
        at: "09:05".to_string(),
        who: who.to_string(),
        kind: kind.to_string(),
        what: what.to_string(),
        url: url.to_string(),
    }
}

fn comment(key: &str, who: &str, what: &str, id: &str) -> News {
    let url = format!("https://jira.example/browse/{key}?focusedCommentId={id}");
    event(key, who, "comment", &format!("comment: {what}"), &url)
}

/// The fixture's card with these events.
fn card_with(events: Vec<News>) -> Card {
    let fake = Fake::new();
    let at = match Story::locate(&fake, Path::new(CWD), "", Path::new(TICKETS)) {
        Ok(story) => story,
        Err(not) => panic!("no story: {}", not.why),
    };
    let mut card = Card::read(&fake, &at, &BTreeMap::new());
    card.events = events;
    card
}

#[test]
fn a_jira_comment_by_someone_else_on_a_subtask_or_the_story_is_news_by_you_a_linked_ticket_or_a_change_is_not(
) {
    let card = card_with(vec![
        comment("ABC-102", "qa.one", "QA passed on dev", "63117"),
        comment("ABC-100", "pm.one", "Is the date fixed?", "63118"),
        comment("ABC-103", "you", "Picking this up", "7"),
        comment("ABC-200", "qa.two", "Other team talking", "8"),
        event(
            "ABC-102",
            "qa.one",
            "change",
            "status: Open → Done",
            "https://jira.example/browse/ABC-102",
        ),
    ]);
    let got = jira_comments(&card);
    assert_eq!(
        lines(&got),
        [
            ("jira:ABC-102:63117", "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 63117, https://jira.example/browse/ABC-102?focusedCommentId=63117)"),
            ("jira:ABC-100:63118", "ABC-100 (InvoiceIssued Reports the Revision It Reflects): Jira comment by pm.one: \"Is the date fixed?\" (comment 63118, https://jira.example/browse/ABC-100?focusedCommentId=63118)"),
        ]
    );
    assert!(got.iter().all(|i| !i.quiet));
}

#[test]
fn a_jira_comment_with_no_id_in_its_link_is_keyed_by_its_time_and_a_failed_card_gives_none() {
    let plain = event(
        "ABC-102",
        "qa.one",
        "comment",
        "comment: Hello",
        "https://jira.example/browse/ABC-102",
    );
    assert_eq!(
        jira_comments(&card_with(vec![plain]))[0].key,
        "jira:ABC-102:09:05"
    );
    let mut card = card_with(vec![comment("ABC-102", "qa.one", "Hi", "1")]);
    card.ok = false;
    assert_eq!(jira_comments(&card), []);
}

fn me(name: &str) -> Option<Me> {
    Some(Me {
        name: name.to_string(),
        session_id: "s-own".to_string(),
    })
}

#[test]
fn an_own_session_gives_no_ci_and_no_comments() {
    let subtasks = checks(vec![red()], &head());
    for name in ["plan-ABC-100-invoices", "build-ABC-100"] {
        let got = json(&subtasks, &me(name));
        assert_eq!((&got["ci"], &got["comments"]), (&json!(null), &json!(null)));
        assert_eq!(got["open"].as_array().map(Vec::len), Some(2)); // the merges stay
    }
    let planning = json(&subtasks, &me("ABC-100-planning")); // a name that only contains it
    assert_eq!(planning["ci"].as_array().map(Vec::len), Some(1));
    assert_eq!(planning["comments"], json!([]));
    assert_eq!(
        json(&subtasks, &None)["ci"].as_array().map(Vec::len),
        Some(1)
    );
}

#[test]
fn no_pr_with_a_head_or_a_deploy_gives_no_ci() {
    let got = json(&board(&Fake::new(), "").subtasks, &me("ABC-100"));
    assert_eq!(got["ci"], json!(null));
    assert_eq!(got["comments"], json!([]));
    assert_eq!(got["merged"], json!([]));
    assert_eq!(
        got["open"],
        json!(["https://github.example/acme/acme-platform/pull/353", PAGE])
    );
}

#[test]
fn an_item_is_its_key_and_line_and_quiet_only_when_it_is() {
    let subtasks = checks(vec![red(), check("build", "pass", true)], &head());
    let got = json(&subtasks, &me("ABC-100"));
    assert_eq!(
        got["ci"],
        json!([
            {"key": format!("{PAGE} 1edced6 test red"), "line": format!("{LEAD}test on 1edced6: red ({JOB})")},
            {"key": format!("{PAGE} 1edced6 build green"), "line": format!("{LEAD}build on 1edced6: green"), "quiet": true},
        ])
    );
}
