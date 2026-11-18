use super::*;
use prw_settings::refs::Kind;

const MOMENT: i64 = 1_791_000_000; // 2026-10-03 04:00:00 UTC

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
    let body = LockBody::stopped(3, &ended, &Plan::default(), &[]);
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

fn ended_at<'a>(skipped: &'a [(usize, String)]) -> Ended<'a> {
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
    let body = LockBody::stopped(3, &ended_at(&[]), &limited(), &[]);
    assert!(body.contains(CHECKED_OPEN), "{body}");
    assert!(body.contains(HOW_SHUT), "{body}");
}

#[test]
fn a_finished_lock_with_nothing_checked_has_no_fold_and_leaves_how_this_review_works_open() {
    let body = LockBody::finished(&ended_at(&[]), &Plan::default(), &[]);
    assert!(!body.contains("What the review"), "{body}");
    assert!(body.contains(HOW_OPEN), "{body}");
}

/// GitHub's math filter, as copied in jose-villegas/autana scripts/gates/check-math.mjs (dev/topics/phantom-macro.md,
/// 2026-11-09).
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
        error: None,
        web: None,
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
        LockBody::stopped(3, &ended, &plan, &repos),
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
fn its_times_say_utc_first_and_the_zone_after() {
    assert_eq!(LockBody::zoned(MOMENT, 3 * 3600), "04:00 UTC (07:00 GMT+3)");
    assert_eq!(
        LockBody::zoned(MOMENT, -(5 * 3600 + 1800)),
        "04:00 UTC (22:30 GMT-5:30)",
        "a half hour zone, across midnight"
    );
    assert_eq!(
        LockBody::zoned(MOMENT, 0),
        "04:00 UTC",
        "UTC alone when the zone is UTC"
    );
}

fn all(state: &'static str) -> Vec<(&'static str, Option<&'static str>)> {
    vec![(state, None); STEPS.len()]
}

fn source(name: &str, sha: &str, error: Option<&str>) -> Source {
    Source {
        name: name.into(),
        kind: Kind::Git,
        sha: sha.into(),
        error: error.map(str::to_string),
        web: None,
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
