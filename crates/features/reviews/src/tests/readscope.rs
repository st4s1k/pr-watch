use super::*;

fn at(head: &str, reviewed: Option<&str>) -> Picture {
    Picture {
        head: head.parse().ok(),
        private_head: reviewed.and_then(|head| head.parse().ok()),
        ..Picture::default()
    }
}

fn marked(why: Why, head: Option<&str>) -> TicketMark {
    TicketMark {
        said: "ORD-5 edited".into(),
        head: head.map(Into::into),
        why,
    }
}

fn whole(reviewed: Option<&str>) -> ReadScope {
    ReadScope::Whole {
        reviewed: reviewed.map(Into::into),
    }
}

#[test]
fn with_no_mark_a_new_head_is_a_recheck_and_the_same_head_a_full_review() {
    let of = |head, reviewed, by_hand| ReadScope::of(&at(head, reviewed), None, by_hand);
    assert_eq!(of("abe13d0", None, ByHand::No), whole(None));
    for by_hand in [ByHand::No, ByHand::First, ByHand::Whole] {
        assert_eq!(
            of("abe13d0", Some("abe13d0"), by_hand),
            whole(Some("abe13d0"))
        );
        assert_eq!(
            of("9ef10c3", Some("abe13d0"), by_hand),
            ReadScope::SincePush {
                reviewed: "abe13d0".into()
            }
        );
    }
}

#[test]
fn a_mark_with_its_head_is_a_recheck_until_review_now_is_pressed() {
    for why in [Why::Edited, Why::Decided] {
        let mark = marked(why, Some("abe13d0"));
        let of = |head, by_hand| ReadScope::of(&at(head, None), Some(&mark), by_hand);
        for by_hand in [ByHand::No, ByHand::First] {
            assert_eq!(
                of("abe13d0", by_hand),
                ReadScope::SameHead {
                    reviewed: "abe13d0".into(),
                    why
                }
            );
            assert_eq!(
                of("9ef10c3", by_hand),
                ReadScope::SincePush {
                    reviewed: "abe13d0".into()
                }
            );
        }
        assert_eq!(of("abe13d0", ByHand::Whole), whole(Some("abe13d0")));
        assert_eq!(of("9ef10c3", ByHand::Whole), whole(Some("abe13d0")));
    }
}

#[test]
fn a_mark_without_its_head_is_a_full_review() {
    let mark = marked(Why::Edited, None);
    assert_eq!(
        ReadScope::of(&at("abe13d0", None), Some(&mark), ByHand::No),
        whole(None)
    );
}
