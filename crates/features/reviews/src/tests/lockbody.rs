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
    };
    let body = stopped(3, &ended, &Plan::default(), &[]);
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
    let body = running(&pass, &Plan::default(), &[], MOMENT);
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
    let body = running(&pass, &limited(), &[], MOMENT);
    assert!(body.contains(CHECKED_SHUT), "{body}");
    assert!(body.contains(HOW_OPEN), "{body}");
}

#[test]
fn a_finished_lock_with_a_checked_list_opens_it_and_closes_how_this_review_works() {
    let body = finished(&ended_at(&[]), &limited(), &[]);
    assert!(body.contains(CHECKED_OPEN), "{body}");
    assert!(body.contains(HOW_SHUT), "{body}");
    let body = stopped(3, &ended_at(&[]), &limited(), &[]);
    assert!(body.contains(CHECKED_OPEN), "{body}");
    assert!(body.contains(HOW_SHUT), "{body}");
}

#[test]
fn a_finished_lock_with_nothing_checked_has_no_fold_and_leaves_how_this_review_works_open() {
    let body = finished(&ended_at(&[]), &Plan::default(), &[]);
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
    };
    let plan = Plan::default();
    let bodies = [
        running(&pass(1, "", &[]), &plan, &[], MOMENT),
        running(&pass(3, "", &[]), &plan, &repos, MOMENT),
        running(&pass(2, "the ticket", &[]), &plan, &repos, MOMENT),
        running(&pass(3, "", &skipped), &plan, &repos, MOMENT),
        finished(&ended, &plan, &repos),
        stopped(3, &ended, &plan, &repos),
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
    assert_eq!(zoned(MOMENT, 3 * 3600), "04:00 UTC (07:00 GMT+3)");
    assert_eq!(
        zoned(MOMENT, -(5 * 3600 + 1800)),
        "04:00 UTC (22:30 GMT-5:30)",
        "a half hour zone, across midnight"
    );
    assert_eq!(
        zoned(MOMENT, 0),
        "04:00 UTC",
        "UTC alone when the zone is UTC"
    );
}
