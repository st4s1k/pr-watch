use super::*;
use prw_settings::refs::Kind;

const MOMENT: i64 = 1_791_000_000;
const STOPPED_EARLY: Stop = Stop {
    cause: StopCause::Unknown,
    next: Next::AfterAPush,
};

#[test]
fn a_stopped_lock_shows_the_steps_after_the_stop_as_to_come_and_keeps_its_own_skips() {
    let skipped = [(2, "no ticket".to_string())];
    let ended = Ended {
        head: "206fde1000",
        comments: None,
        skipped: &skipped,
        at: MOMENT,
        goes_on: None,
        no_approval: None,
    };
    let body = LockBody::stopped(3, STOPPED_EARLY, &ended, &Plan::default(), &[]);
    assert!(body.contains("**Ticket** · skipped (no ticket)."), "{body}");
    assert!(body.contains("**Lock** · holds"), "{body}");
    assert!(body.contains("**Code** · reads"), "{body}");
    assert_eq!(
        body.matches("skipped").count(),
        1,
        "only the session's own skip:\n{body}"
    );
}

#[test]
fn a_stop_at_step_three_marks_done_steps_and_stopped_step() {
    let body = LockBody::stopped(3, STOPPED_EARLY, &ended_at(&[]), &Plan::default(), &[]);
    assert!(body.starts_with("**Stopped at step 3**"), "{body}");
    assert!(body.contains("\\color{#2da44e}{\\textsf{Lock}}"), "{body}");
    assert!(
        body.contains("\\color{#2da44e}{\\textsf{Ticket}}"),
        "{body}"
    );
    assert!(body.contains("\\color{#cf222e}{\\textsf{Code}}"), "{body}");
    assert!(body.contains("\\color{#8c959f}{\\textsf{Find}}"), "{body}");
    assert!(
        body.contains("\\color{#8c959f}{\\textsf{Comments}}"),
        "{body}"
    );
    assert!(
        body.contains("\\color{#8c959f}{\\textsf{Verdict}}"),
        "{body}"
    );

    let skipped = [(2, "re-review".to_string())];
    let ops_body = LockBody::stopped(3, STOPPED_EARLY, &ended_at(&skipped), &Plan::default(), &[]);
    assert!(
        ops_body.contains("\\color{#2da44e}{\\textsf{Lock}}"),
        "{ops_body}"
    );
    assert!(
        ops_body.contains("\\color{#8c959f}{\\textsf{Ticket}}"),
        "{ops_body}"
    );
    assert!(
        ops_body.contains("\\color{#cf222e}{\\textsf{Code}}"),
        "{ops_body}"
    );
}

fn stop_line(cause: StopCause, goes_on: Option<i64>, next: Next) -> String {
    let ended = Ended {
        goes_on,
        ..ended_at(&[])
    };
    let body = LockBody::stopped(3, Stop { cause, next }, &ended, &Plan::default(), &[]);
    assert!(
        body.starts_with("**Stopped at step 3**"),
        "{cause:?}: {body}"
    );
    assert!(!body.contains("not reviewed"), "{cause:?}: {body}");
    body.lines().nth(1).unwrap_or_default().to_string()
}

#[test]
fn every_stop_is_kept_as_a_word_version_1_456_0_reads() {
    let read_by_1_456_0 = [
        "UsageLimit",
        "TimeLimitRetry",
        "TimeLimitFinal",
        "NoAnswer",
        "AppError",
        "NewCommits",
        "Interrupted",
        "StopPressed",
        "PrOver",
        "Unknown",
    ];
    for cause in StopCause::ALL {
        let kept = serde_json::to_value(cause).unwrap();
        assert!(
            kept.as_str()
                .is_some_and(|word| read_by_1_456_0.contains(&word)),
            "{cause:?} is kept as {kept}"
        );
    }
}

#[test]
fn a_stop_that_can_be_tried_again_gives_its_reason_and_what_comes_next() {
    let reasons = [
        (StopCause::NoAnswer, "The session stopped answering."),
        (StopCause::TimeLimit, "The review hit its time limit."),
        (
            StopCause::AppError,
            "An error in PR Watch stopped this pass.",
        ),
        (StopCause::Interrupted, "PR Watch quit mid-review."),
        (StopCause::Unknown, "The review stopped early."),
    ];
    for (cause, reason) in reasons {
        assert_eq!(
            stop_line(cause, None, Next::TriesAgain),
            format!("{reason} It tries once more by itself.")
        );
        assert_eq!(
            stop_line(cause, None, Next::AfterAPush),
            format!("{reason} A new push starts another review.")
        );
    }
}

#[test]
fn a_stop_that_is_never_tried_again_has_one_text() {
    let reset = MOMENT + 3600;
    let expected = [
        (
            StopCause::UsageLimit,
            Some(reset),
            format!(
                "AI usage limit. It goes on after {}.",
                clock::utc_time(reset)
            ),
        ),
        (
            StopCause::UsageLimit,
            None,
            "AI usage limit. It goes on after the reset.".into(),
        ),
        (
            StopCause::NewCommits,
            None,
            "New commits arrived. The next review covers them.".into(),
        ),
        (
            StopCause::StopPressed,
            None,
            "The reviewer stopped this pass. A new push starts another review.".into(),
        ),
        (
            StopCause::PrOver,
            None,
            "The PR was merged or closed during the review.".into(),
        ),
    ];
    for (cause, goes_on, words) in expected {
        for next in [Next::TriesAgain, Next::AfterAPush] {
            assert_eq!(stop_line(cause, goes_on, next), words, "{next:?}");
        }
    }
}

#[test]
fn a_stop_that_waits_for_its_pr_says_when_it_goes_on_whatever_stopped_it() {
    for cause in StopCause::ALL {
        assert_eq!(
            stop_line(cause, Some(MOMENT + 3600), Next::WhenPrIsReady),
            "The PR is a draft or on hold. The review goes on when the PR is ready.",
            "{cause:?}"
        );
    }
}

#[test]
fn the_progress_line_shows_a_detail_and_a_wait_as_plain_text() {
    let pass = Running {
        step: 3,
        detail: "reading @Transactional on List<Order>",
        waiting: "the $build of List<Order>",
        skips: &[],
        minutes: 2,
    };
    let body = LockBody::running(&pass, &Plan::default(), &[], MOMENT);
    assert!(
        body.contains("reading @\u{2060}Transactional on List&lt;Order&gt;"),
        "{body}"
    );
    assert!(
        body.contains("**Waiting for:** the &#36;build of List&lt;Order&gt;"),
        "{body}"
    );
    assert!(!body.contains("List<Order>"), "{body}");
}

const CHECKED_OPEN: &str = "<details open><summary><b>What the review checked";
const CHECKED_SHUT: &str = "<details><summary><b>What the review is checking";
const HOW_OPEN: &str = "<details open><summary><b>How this review works";
const HOW_SHUT: &str = "<details><summary><b>How this review works";

fn limited() -> Plan {
    Plan {
        limits: vec!["The `test` check was still running.".into()],
        ..Plan::default()
    }
}

fn ended_at(skipped: &[(usize, String)]) -> Ended<'_> {
    Ended {
        head: "206fde1000",
        comments: Some(0),
        skipped,
        at: MOMENT,
        goes_on: None,
        no_approval: None,
    }
}

#[test]
fn a_running_lock_opens_how_this_review_works_and_keeps_what_it_checks_closed() {
    let pass = Running {
        step: 3,
        detail: "reading",
        waiting: "",
        skips: &[],
        minutes: 2,
    };
    let body = LockBody::running(&pass, &limited(), &[], MOMENT);
    assert!(body.contains(CHECKED_SHUT), "{body}");
    assert!(body.contains(HOW_OPEN), "{body}");
}

#[test]
fn a_finished_lock_with_a_checked_list_opens_it_and_closes_how_this_review_works() {
    let body = LockBody::finished(&ended_at(&[]), &limited(), &[]);
    assert!(body.contains(CHECKED_OPEN), "{body}");
    assert!(body.contains(HOW_SHUT), "{body}");
    let body = LockBody::stopped(3, STOPPED_EARLY, &ended_at(&[]), &limited(), &[]);
    assert!(body.contains(CHECKED_OPEN), "{body}");
    assert!(body.contains(HOW_SHUT), "{body}");
}

#[test]
fn a_finished_lock_with_nothing_checked_has_no_fold_and_leaves_how_this_review_works_open() {
    let body = LockBody::finished(&ended_at(&[]), &Plan::default(), &[]);
    assert!(!body.contains("What the review"), "{body}");
    assert!(body.contains(HOW_OPEN), "{body}");
}

const REFUSED: [&str; 15] = [
    "phantom",
    "hphantom",
    "vphantom",
    "operatorname",
    "colorbox",
    "fcolorbox",
    "definecolor",
    "DeclareMathOperator",
    "DeclarePairedDelimiters",
    "newtagform",
    "renewtagform",
    "Newextarrow",
    "mathchoice",
    "unicode",
    "mmlToken",
];

#[test]
fn no_lock_body_holds_a_macro_github_refuses() {
    let repos = [Source {
        name: "architecture".into(),
        kind: Kind::Git,
        sha: "a1b2c3d4e5f6".into(),
        date: None,
        error: None,
        web: None,
        used: false,
    }];
    let skips = [(2, "no ticket".to_string())];
    let pass = |step, waiting, skips| Running {
        step,
        detail: "reading",
        waiting,
        skips,
        minutes: 2,
    };
    let skipped = [(2, "no ticket".to_string())];
    let ended = Ended {
        head: "206fde1000",
        comments: Some(1),
        skipped: &skips,
        at: MOMENT,
        goes_on: None,
        no_approval: None,
    };
    let plan = Plan::default();
    let bodies = [
        LockBody::running(&pass(1, "", &[]), &plan, &[], MOMENT),
        LockBody::running(&pass(3, "", &[]), &plan, &repos, MOMENT),
        LockBody::running(&pass(2, "the ticket", &[]), &plan, &repos, MOMENT),
        LockBody::running(&pass(3, "", &skipped), &plan, &repos, MOMENT),
        LockBody::finished(&ended, &plan, &repos),
        LockBody::stopped(3, STOPPED_EARLY, &ended, &plan, &repos),
    ];
    for body in bodies {
        for macro_name in REFUSED {
            assert!(
                !body.contains(&format!("\\{macro_name}")),
                "{macro_name}:\n{body}"
            );
        }
    }
}

#[test]
fn every_heading_a_lock_is_written_with_keeps_its_words_and_reads_back_as_a_lock() {
    let running = |step, detail, minutes| Running {
        step,
        detail,
        waiting: "",
        skips: &[],
        minutes,
    };
    let headless = Ended {
        head: "",
        ..ended_at(&[])
    };
    let at = clock::utc_time(MOMENT);
    let plan = Plan::default();
    let written = [
        (
            LockBody::running(&running(3, "reading", 2), &plan, &[], MOMENT),
            "**Reviewing** · step 3 of 6 · reading · 2 min".to_string(),
        ),
        (
            LockBody::running(&running(1, "", 0), &plan, &[], MOMENT),
            "**Reviewing** · step 1 of 6 · under 1 min".to_string(),
        ),
        (
            LockBody::finished(&ended_at(&[]), &plan, &[]),
            format!("**Reviewed** 206fde1 · nothing to fix · finished {at}"),
        ),
        (
            LockBody::finished(&headless, &plan, &[]),
            format!("**Reviewed** · nothing to fix · finished {at}"),
        ),
        (
            LockBody::stopped(3, STOPPED_EARLY, &ended_at(&[]), &plan, &[]),
            format!("**Stopped at step 3** · 206fde1 · stopped {at}  "),
        ),
        (
            LockBody::stopped(3, STOPPED_EARLY, &headless, &plan, &[]),
            format!("**Stopped at step 3** · stopped {at}  "),
        ),
    ];
    for (body, first) in written {
        assert_eq!(body.lines().next(), Some(first.as_str()), "{body}");
        assert!(
            prw_pr::lockline::of(&body).is_some(),
            "not read as a lock:\n{body}"
        );
    }
}

fn all(state: &'static str) -> Vec<(&'static str, Option<&'static str>)> {
    vec![(state, None); STEPS.len()]
}

fn source(name: &str, sha: &str, error: Option<&str>) -> Source {
    Source {
        name: name.into(),
        kind: Kind::Git,
        sha: sha.into(),
        date: None,
        error: error.map(str::to_string),
        web: None,
        used: false,
    }
}

#[test]
fn an_item_says_each_step() {
    let mut states = all("next");
    states[1] = ("skipped", Some("no ticket"));
    let said = LockBody::how(&states, &[], true);
    assert!(said.starts_with(
        "<details open><summary><b>How this review works</b></summary>\n\n1. **Lock** · holds"
    ));
    assert!(said.ends_with("</details>"), "{said}");
    assert!(
        said.contains("\n2. **Ticket** · skipped (no ticket).\n"),
        "{said}"
    );
    assert!(said.contains("\n3. **Code** · reads"), "{said}");
    assert!(
            said.contains(
                "\n6. **Verdict** · gives its verdict, says what it did not check, and takes the lock off.\n"
            ),
            "{said}"
        );
    assert!(!said.contains('$'), "no math: {said}");
}

#[test]
fn a_skipped_step_with_no_reason_still_says_skipped() {
    let mut states = all("next");
    states[4] = ("skipped", None);
    assert!(LockBody::how(&states, &[], true).contains("5. **Comments** · skipped."));
}

fn on_github(mut repo: Source) -> Source {
    repo.web = Some("https://github.com/o/r".into());
    repo
}

#[test]
fn ticket_lines_show_only_when_ticket_ran() {
    let full = |sha: &str| format!("{sha}{}", "0".repeat(40 - sha.len()));
    let repos = [
        on_github(source("architecture", &full("a1b2c3d"), None)),
        source("platform library", &full("4e5f6a7"), None),
    ];
    let mut states = all("next");
    states[1] = ("done", None);
    let said = LockBody::how(&states, &repos, true);
    let list = said.split("\n\n").nth(1).unwrap();
    assert_eq!(
            list.split("\n3. ").next().unwrap().split("\n2. ").nth(1).unwrap(),
            format!(
                "**Ticket** · {}\n   {READS}\n   Reference repos, at their latest main:\n   - architecture at [a1b2c3d](https://github.com/o/r/commit/{})\n   - platform library at 4e5f6a7",
                HOW[1],
                full("a1b2c3d")
            )
        );
    for state in ["next", "skipped"] {
        states[1] = (state, None);
        let said = LockBody::how(&states, &repos, true);
        assert!(!said.contains("Reads decision records"), "{state}: {said}");
        assert!(!said.contains("Reference repos"), "{state}: {said}");
    }
    for state in ["now", "waits"] {
        states[1] = (state, None);
        assert!(LockBody::how(&states, &repos, true).contains("Reads decision records"));
    }
    states[1] = ("done", None);
    assert!(LockBody::how(&states, &[], true).contains("No reference repos set"));
}

#[test]
fn a_docs_folder_says_docs_and_its_hash_with_no_link() {
    let docs = Source {
        kind: Kind::Docs,
        web: Some("https://github.com/o/r".into()),
        ..source("team-notes", "3fa91c2000000000", None)
    };
    let repos = [on_github(source("architecture", "a1b2c3d0000", None)), docs];
    let mut states = all("next");
    states[1] = ("done", None);
    let said = LockBody::how(&states, &repos, true);
    assert!(
            said.contains("\n   - architecture at [a1b2c3d](https://github.com/o/r/commit/a1b2c3d0000)\n   - team-notes docs 3fa91c2"),
            "{said}"
        );
    assert!(!said.contains("3fa91c2]("), "no link: {said}");
}

#[test]
fn a_failed_fetch_is_one_list_line_with_its_words() {
    let failed = [
        on_github(source(
            "architecture",
            &"a1b2c3d".repeat(6)[..40],
            Some("no access to origin"),
        )),
        source("platform library", "", Some("x")),
        source("tools", "", None),
    ];
    let mut states = all("next");
    states[1] = ("done", None);
    let said = LockBody::how(&states, &failed, true);
    assert!(said.contains("\n   - architecture not fetched (no access to origin), reads [a1b2c3d](https://github.com/o/r/commit/a1b2c3d"), "{said}");
    assert!(
        said.contains("\n   - platform library not fetched (x)\n   - tools not fetched\n"),
        "{said}"
    );
}

#[test]
fn a_confluence_page_says_its_version_and_date_with_the_page_link() {
    let page = Source {
        name: "Architecture decisions".into(),
        kind: Kind::Confluence,
        sha: "12".into(),
        date: Some("2026-11-03".into()),
        error: None,
        web: Some("https://acme.atlassian.net/wiki/spaces/ENG/pages/123456".into()),
        used: false,
    };
    let mut states = all("next");
    states[1] = ("done", None);
    let said = LockBody::how(&states, &[page], true);
    assert!(
        said.contains(
            "\n   - Architecture decisions [page version 12 of 2026-11-03](https://acme.atlassian.net/wiki/spaces/ENG/pages/123456)"
        ),
        "{said}"
    );
}

#[test]
fn a_repo_the_review_read_is_listed_apart_from_the_reference_repos_with_its_commit_linked() {
    let full = |sha: &str| format!("{sha}{}", "0".repeat(40 - sha.len()));
    let read = Source {
        used: true,
        web: Some("https://github.com/acme/money-lib".into()),
        ..source("acme/money-lib", &full("4e5f6a7"), None)
    };
    let repos = [
        on_github(source("architecture", &full("a1b2c3d"), None)),
        read,
    ];
    let mut states = all("next");
    states[1] = ("done", None);
    let said = LockBody::how(&states, &repos, true);
    assert!(
        said.contains(&format!(
            "   Reference repos, at their latest main:\n   - architecture at [a1b2c3d](https://github.com/o/r/commit/{})\n",
            full("a1b2c3d")
        )),
        "{said}"
    );
    assert!(
        said.contains(&format!(
            "   Repos this review read, at the commit it read:\n   - acme/money-lib at [4e5f6a7](https://github.com/acme/money-lib/commit/{})\n",
            full("4e5f6a7")
        )),
        "{said}"
    );
}

#[test]
fn repos_read_without_any_reference_repo_still_say_no_reference_repos() {
    let read = Source {
        used: true,
        ..source("acme/money-lib", "4e5f6a7000", None)
    };
    let mut states = all("next");
    states[1] = ("done", None);
    let said = LockBody::how(&states, &[read], true);
    assert!(said.contains("No reference repos set"), "{said}");
    assert!(said.contains("Repos this review read"), "{said}");
    assert!(
        !said.contains("Reference repos, at their latest main"),
        "{said}"
    );
}
