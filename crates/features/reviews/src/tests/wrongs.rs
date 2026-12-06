use super::*;

fn resolved(id: &str) -> Resolved {
    Resolved {
        id: id.into(),
        ..Default::default()
    }
}

fn mark(head: &str, seen: &[&str]) -> Mark {
    Mark {
        head: head.parse().ok(),
        resolved: seen.iter().map(std::string::ToString::to_string).collect(),
        ..Default::default()
    }
}

#[test]
fn a_thread_resolved_on_the_same_head_is_wrong_once() {
    let now = [resolved("a"), resolved("b")];
    let first = Wrongs::resolved_unchanged(&mark("aaaa001", &[]), "aaaa001", &now);
    assert_eq!(first.len(), 2);
    let second = Wrongs::resolved_unchanged(&mark("aaaa001", &["a", "b"]), "aaaa001", &now);
    assert!(second.is_empty(), "a second pass over it adds none");
}

#[test]
fn a_thread_resolved_after_a_new_head_or_before_any_pass_is_not_wrong() {
    let now = [resolved("a")];
    assert_eq!(
        Wrongs::resolved_unchanged(&mark("aaaa001", &[]), "bbbb002", &now),
        Vec::<&prw_pr::picture::Resolved>::new()
    );
    assert_eq!(
        Wrongs::resolved_unchanged(&mark("", &[]), "bbbb002", &now),
        Vec::<&prw_pr::picture::Resolved>::new()
    );
}

#[test]
fn the_seed_takes_each_withdrawn_note_with_its_pr() {
    assert_eq!(
        Wrongs::pr_named("- `minimumAge` null: finding 2 of PR 233, withdrawn by the author"),
        "233"
    );
    assert_eq!(Wrongs::pr_named("- Finding 1 withdrawn by the author"), "");
}
