use super::*;
use prw_core::session::Kind;

fn session(id: &str, folder: &str, key: &str) -> Record {
    Record {
        kind: Kind::Fix,
        host: id.parse().ok(),
        folder: folder.into(),
        key: crate::sessionkey::SessionKey::parse(key),
        ..Record::new(id.parse().unwrap())
    }
}

fn mark(folder: &str, key: Option<&str>, wait: Wait) -> Mark {
    Mark {
        pid: 1,
        since: 1_000,
        folder: folder.into(),
        key: key.map(String::from),
        wait,
    }
}

fn build(of: Option<&str>, waiter: Option<&str>) -> Wait {
    Wait::Build {
        of: of.map(String::from),
        waiter: waiter.map(String::from),
    }
}

#[test]
fn a_wait_for_the_mac_is_of_the_session_with_its_folder_or_its_key() {
    let marks = WaitMarks(vec![mark("/work/orders-12/api", Some("ORD-5"), Wait::Mac)]);
    assert!(marks.holds(&session("fix-1", "/work/orders-12", "")));
    assert!(marks.holds(&session("fix-1", "/else", "ORD-5")));
    assert!(!marks.holds(&session("fix-1", "/work/orders-1", "")));
    assert!(!marks.holds(&session("fix-1", "", "ORD-6")));
    let shown = marks.build_words(&session("fix-1", "/work/orders-12", ""), 2_000);
    assert_eq!(shown, None);
}

#[test]
fn a_wait_for_a_build_is_only_of_the_session_that_waits_and_names_the_other() {
    let wait = build(Some("API-7-orders"), Some("fix-1"));
    let marks = WaitMarks(vec![mark("/work/ORD-5", Some("ORD-5"), wait)]);
    let words = |id: &str| marks.build_words(&session(id, "/work/ORD-5", "ORD-5"), 1_000 + 19 * 60);
    assert_eq!(
        words("fix-1").as_deref(),
        Some("Waits for the build of API-7-orders, 19 min")
    );
    assert_eq!(words("fix-2"), None);
}

#[test]
fn a_wait_under_no_host_is_of_the_session_in_its_folder_and_a_build_with_no_name_is_said_so() {
    let marks = WaitMarks(vec![mark("/work/a", None, build(None, None))]);
    assert_eq!(
        marks
            .build_words(&session("fix-1", "/work/a", ""), 1_000 + 120)
            .as_deref(),
        Some("Waits for the build of another session, 2 min")
    );
    assert!(!marks.holds(&session("fix-1", "/work/b", "")));
}
