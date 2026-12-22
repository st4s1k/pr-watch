use super::*;

const BODY: &str = "**Triage: head `b000202`.** Nothing outstanding.";
const HEAD: &str = "b000202";

fn review(id: u64, by: &str, state: &str, body: &str) -> HostReview {
    HostReview {
        id,
        by: Some(by.into()),
        state: state.into(),
        commit: HEAD.into(),
        body: body.into(),
        ..HostReview::default()
    }
}

fn note(id: u64, by: &str, body: &str) -> HostComment {
    HostComment {
        id,
        by: Some(by.into()),
        body: body.into(),
    }
}

fn floor(reviews: u64, notes: u64) -> Floor {
    Floor {
        reviews: Some(reviews),
        notes: Some(notes),
    }
}

#[test]
fn a_comment_review_counts_only_when_mine_newer_than_the_floor_at_the_head_with_the_full_body() {
    let sent = Footer::Short.add(BODY);
    let found =
        |one: HostReview| floor(100, 0).review(&[one], "me", HEAD, ReviewEvent::Comment, BODY);
    assert_eq!(
        found(review(101, "me", "COMMENTED", &sent)),
        Some("101".into())
    );
    assert_eq!(found(review(100, "me", "COMMENTED", &sent)), None);
    assert_eq!(found(review(101, "ann", "COMMENTED", &sent)), None);
    assert_eq!(found(review(101, "me", "APPROVED", &sent)), None);
    assert_eq!(found(review(101, "me", "COMMENTED", BODY)), None);
    assert_eq!(
        found(review(101, "me", "COMMENTED", &format!("{BODY}\n\nMore."))),
        None
    );
    assert_eq!(
        found(HostReview {
            commit: "c000303".into(),
            ..review(101, "me", "COMMENTED", &sent)
        }),
        None
    );
}

#[test]
fn an_approval_counts_by_state_and_head_whatever_its_body() {
    let found =
        |one: HostReview| floor(100, 0).review(&[one], "me", HEAD, ReviewEvent::Approve, "");
    assert_eq!(found(review(140, "me", "APPROVED", "")), Some("140".into()));
    assert_eq!(
        found(review(140, "me", "APPROVED", "kind words")),
        Some("140".into())
    );
    assert_eq!(found(review(90, "me", "APPROVED", "")), None);
    assert_eq!(found(review(140, "me", "COMMENTED", "")), None);
}

#[test]
fn review_ids_and_comment_ids_are_never_compared_across() {
    let sent = Footer::Short.add(BODY);
    let both = floor(100, 5000);
    assert_eq!(
        both.review(
            &[review(200, "me", "COMMENTED", &sent)],
            "me",
            HEAD,
            ReviewEvent::Comment,
            BODY
        ),
        Some("200".into())
    );
    assert_eq!(both.note(&[note(200, "me", &sent)], "me", BODY), None);
    assert_eq!(
        both.note(&[note(5001, "me", &sent)], "me", BODY),
        Some("5001".into())
    );
}

#[test]
fn a_comment_that_starts_with_an_empty_line_is_found_however_github_keeps_it() {
    let body = format!("\n {BODY}");
    for kept in [&body, BODY] {
        let notes = [note(5001, "me", &Footer::Short.add(kept))];
        assert_eq!(
            floor(100, 5000).note(&notes, "me", &body),
            Some("5001".into()),
            "{kept:?}"
        );
    }
}

#[test]
fn a_kind_without_a_floor_finds_nothing() {
    let sent = Footer::Short.add(BODY);
    let none = Floor::default();
    assert_eq!(
        none.review(
            &[review(200, "me", "COMMENTED", &sent)],
            "me",
            HEAD,
            ReviewEvent::Comment,
            BODY
        ),
        None
    );
    assert_eq!(none.note(&[note(200, "me", &sent)], "me", BODY), None);
}

#[test]
fn a_kept_floor_stays_and_a_missing_one_is_my_newest_id_or_zero() {
    let reviews = [
        review(300, "me", "DISMISSED", ""),
        review(900, "ann", "COMMENTED", ""),
    ];
    let notes = [note(800, "ann", "")];
    assert_eq!(
        Floor::default().kept(Some(&reviews), Some(&notes), "me"),
        floor(300, 0)
    );
    assert_eq!(
        floor(250, 70).kept(Some(&reviews), Some(&notes), "me"),
        floor(250, 70)
    );
    assert_eq!(Floor::default().kept(None, None, "me"), Floor::default());
}
