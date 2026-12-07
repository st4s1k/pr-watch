use proptest::prelude::*;
use serde_json::json;
use testkit::Whole;

use super::{compared, tip_of, Ask, Behind};
use crate::picture::Picture;
use crate::Error;

fn compare() -> Whole {
    Whole::of(json!({"behind": 3, "base": "abcdef1234"}))
}

fn tip() -> Whole {
    Whole::of(json!({"sha": "aaaa1111234"}))
}

proptest! {
    #[test]
    fn broken_compares_are_an_error_or_the_whole_one(text in compare().broken()) {
        let truth = compared(compare().text()).ok();
        let read = compared(&text).ok();
        prop_assert!(read.is_none() || read == truth, "{read:?} from {text:?}");
    }

    #[test]
    fn broken_tips_are_an_error_or_the_whole_sha(text in tip().broken()) {
        let read = tip_of(&text).ok();
        prop_assert!(read.is_none() || read.as_ref().map(prw_types::CommitSha::as_str) == Some("aaaa1111234"), "{read:?} from {text:?}");
    }
}

fn base_facts(mut ask: impl FnMut(String, Ask) -> Result<String, Error>) -> Picture {
    let picture = Picture {
        key: "orders#7".into(),
        mine: true,
        base: "main".into(),
        head: "0000007".parse().ok(),
        ..Picture::default()
    };
    let mut behind = Behind::of(vec![picture]);
    behind.fill_tips(&mut ask);
    behind.into_pictures().remove(0)
}

fn facts(picture: Picture) -> (String, u32, String) {
    (
        picture.tip.map(|sha| sha.to_string()).unwrap_or_default(),
        picture.behind_by,
        picture
            .forked
            .map(|sha| sha.to_string())
            .unwrap_or_default(),
    )
}

fn only_the_tip(picture: Picture) {
    assert_eq!(facts(picture), ("aaaa111".into(), 0, String::new()));
}

#[test]
fn a_cut_compare_keeps_the_tip_and_leaves_the_counts_unread() {
    only_the_tip(base_facts(|name, _| {
        Ok(if name.ends_with("compare") {
            r#"{"behind":3}"#.into()
        } else {
            r#"{"sha":"aaaa1111234"}"#.into()
        })
    }));
}

#[test]
fn a_failed_compare_keeps_the_tip_and_leaves_the_counts_unread() {
    only_the_tip(base_facts(|name, _| {
        if name.ends_with("compare") {
            Err(Error::TimedOut {
                repo: "orders".into(),
                limit: "1 s".into(),
            })
        } else {
            Ok(r#"{"sha":"aaaa1111234"}"#.into())
        }
    }));
}

#[test]
fn a_cut_tip_leaves_the_base_facts_unread() {
    let picture = base_facts(|_, _| Ok(r#"{"sha":""}"#.into()));
    assert_eq!(facts(picture), (String::new(), 0, String::new()));
}

#[test]
fn an_empty_answer_is_neither_a_compare_nor_a_tip() {
    assert!(compared("").is_err());
    assert!(tip_of("").is_err());
}
