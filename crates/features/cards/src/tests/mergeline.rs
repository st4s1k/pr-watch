use prw_pr::cutread::CutHold;
use prw_pr::picture::Picture;

use super::*;
use crate::onecard::card;
use crate::stored::ready;

fn shown(pic: &Picture) -> Value {
    let mut card = card(Pr::WaitsForApproval, "", pic.clone());
    card.merge.auto = true;
    MergeLine::new(&card).json(true, "")
}

#[test]
fn a_pr_that_misses_nothing_merges_and_its_card_says_so() {
    let pic = ready();
    assert!(pic.ready_to_merge());
    let line = shown(&pic);
    assert_eq!(line["kind"], "ready");
    assert_eq!(line["text"], "merges when approved and green");
}

#[test]
fn a_pr_that_misses_a_row_does_not_merge_and_its_card_says_the_words_of_the_row() {
    type Change = fn(&mut Picture);
    let until = format!("waits for checks until {}", clock::local_time(0));
    let cases: [(Change, &str); 22] = [
        (|p| p.main.clear(), "waits for the next check"),
        (
            |p| p.base = "release/1.0".into(),
            "not merged: its base is release/1.0",
        ),
        (
            |p| p.held = Some("held: waits for Lena".into()),
            "held: waits for Lena",
        ),
        (
            |p| p.cut_hold = CutHold::Merge("100 of 2100 nodes".into()),
            "waits: GitHub's answer was not whole: 100 of 2100 nodes",
        ),
        (|p| p.flags.draft = true, "waits: it is a draft"),
        (|p| p.pass.active = true, "waits for its private review"),
        (
            |p| p.staged.fixes = true,
            "waits for your push of the fixes",
        ),
        (|p| p.findings = 2, "waits for 2 open findings"),
        (|p| p.teammate_comments = 1, "waits for 1 open comment"),
        (
            |p| p.talk.change_asked = true,
            "waits for a change you asked for",
        ),
        (
            |p| p.waits = vec!["changes requested".into()],
            "waits: changes requested",
        ),
        (
            |p| p.merge_facts.review_decision = "REVIEW_REQUIRED".into(),
            "waits for an approval",
        ),
        (
            |p| p.reviews[1].head = "a000166".parse().ok(),
            "waits for an approval of the new commit",
        ),
        (
            |p| p.main_diff.conflicts = true,
            "waits: it conflicts with main",
        ),
        (|p| p.main_diff.behind_main = true, "waits: behind main"),
        (|p| p.checks.failing = 1, "waits: a check failed"),
        (|p| p.checks.pending = 1, "waits for checks"),
        (|p| p.first_check_until = Some(0), &until),
        (
            |p| p.merge_facts.not_compared = true,
            "waits for a compare with main",
        ),
        (
            |p| p.flags.unsure = true,
            "waits for GitHub to check it merges",
        ),
        (
            |p| p.merge_state = "BLOCKED".into(),
            "GitHub blocks the merge: a rule of the repo PR Watch cannot read",
        ),
        (
            |p| {
                p.merge_state = "BLOCKED".into();
                p.missing_checks = vec!["build".into()];
            },
            "GitHub blocks the merge: build never ran on this PR",
        ),
    ];
    for (change, words) in cases {
        let mut pic = ready();
        change(&mut pic);
        assert!(!pic.ready_to_merge(), "merges, but the card says {words}");
        assert_eq!(shown(&pic)["text"], words);
    }
}

fn refused_card() -> Card {
    let mut card = card(Pr::MergeRefused, "", ready());
    card.merge.refused = "branch rule".into();
    card.merge.refused_yours = true;
    card
}

#[test]
fn a_refused_merge_is_shown_with_auto_merge_on_and_off() {
    let mut card = refused_card();
    for (auto, setting) in [(false, false), (true, true), (true, false)] {
        card.merge.auto = setting;
        let line = MergeLine::new(&card).json(auto, "");
        assert_eq!(line["kind"], "refused", "auto {auto}, setting {setting}");
        assert_eq!(line["text"], "not merged: branch rule");
        assert_eq!(line["yours"], true);
    }
}

#[test]
fn with_auto_merge_off_only_a_merge_you_press_or_a_refusal_is_shown() {
    let url = "https://github.com/acme/orders/pull/167";
    let off = |pic: Picture| MergeLine::new(&card(Pr::WaitsForApproval, "", pic)).json(false, url);
    let line = off(ready());
    assert_eq!(line["kind"], "merge-you");
    assert_eq!(line["url"], url);
    let mut waits = ready();
    waits.checks.pending = 1;
    assert_eq!(off(waits), Value::Null);
}

#[test]
fn a_refused_pr_the_status_reads_shows_its_refusal_with_auto_merge_off() {
    let mut stored = crate::stored::Stored::new();
    stored
        .own_pr(&[Pr::InReview, Pr::Merging, Pr::MergeRefused], ready())
        .refused("branch rule", "a000167");
    let mine = stored.shown();
    assert_eq!(mine["merge"]["kind"], "refused", "{}", mine["merge"]);
    assert_eq!(mine["merge"]["text"], "not merged: branch rule");
    let steps = json!(crate::minesteps::MineSteps::of_typed(&stored.own_card(), 0));
    let merge = steps
        .as_array()
        .unwrap()
        .iter()
        .find(|step| step["name"] == "Merge")
        .unwrap();
    assert_eq!(merge["fact"], "refused", "{steps:#}");
}
