// The tests job's note in Notifications. A run where only page tests failed (parked, the release went) is a calm amber note that
// says so; a run that really failed stays red with its real count (the dev chat, 2026-11-14: main 16df480 said "failed: 0 tests"
// for one parked page test).
mod common;
use common::{drawn_from, fold, quiet, tests_job, WIDE};
use egui_kittest::kittest::Queryable;
use prw_dev::reader::testsjob::{FailedTest, Outcome, Queued};
use prw_dev::Board;

fn failed(tests: &[&str], pages: bool) -> serde_json::Value {
    let mut r = quiet();
    tests_job(&mut r, |j| {
        j.result = Some(Outcome::Failed);
        j.tag = "main 16df480".into();
        j.ended = Some(1_000);
        j.pages = pages;
        j.failed = tests
            .iter()
            .map(|t| FailedTest {
                test: t.to_string(),
                error: String::new(),
                queued: Queued::No,
            })
            .collect();
    });
    r
}

#[test]
fn a_run_with_only_page_tests_red_says_parked_and_the_release_went() {
    let mut h = drawn_from(
        Board::new(failed(
            &["prw::testsuite::chrome::ui_kit::the_ui_kit_x"],
            true,
        )),
        WIDE,
    );
    fold(&mut h, "Notifications");
    h.get_by_label("The tests job on main 16df480: 1 page test failed, parked; the release went");
    assert!(h.query_by_label_contains("The tests job failed").is_none());
}

#[test]
fn page_tests_are_plural_by_their_number() {
    let mut h = drawn_from(
        Board::new(failed(&["test_pages.A.a", "test_pages.A.b"], true)),
        WIDE,
    );
    fold(&mut h, "Notifications");
    h.get_by_label("The tests job on main 16df480: 2 page tests failed, parked; the release went");
}

#[test]
fn a_real_failure_stays_red_with_its_real_count() {
    let mut h = drawn_from(
        Board::new(failed(&["prw::a::x", "prw::a::y", "prw::a::z"], false)),
        WIDE,
    );
    fold(&mut h, "Notifications");
    h.get_by_label("The tests job failed on main 16df480: 3 tests");
}
