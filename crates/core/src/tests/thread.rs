use super::Thread;

fn opened_by(author: &str) -> Thread {
    Thread {
        id: "T1".into(),
        resolved_by: None,
        outdated: false,
        place: "src/lib.rs:7".into(),
        link: "https://github.com/acme/orders/pull/7#discussion_r1".into(),
        urls: Vec::new(),
        comments: vec![(author.into(), "Please rename".into())],
    }
}

#[test]
fn a_login_in_other_letter_case_is_the_same_person() {
    assert!(Thread::any_open(&[opened_by("Alice")], "alice"));
    assert!(!Thread::any_open(&[opened_by("Bob")], "alice"));
}
