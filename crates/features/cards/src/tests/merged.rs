use prw_pr::picture::Picture;
use prw_pr::pr::Pr;

use super::*;
use crate::onecard::card;

const NOW: i64 = 10_000;
const DAY: i64 = 86_400;

fn merged(number: u64, removed: bool) -> Card {
    let pic = Picture {
        mine: true,
        merged: true,
        ..Picture::default()
    };
    let mut made = card(Pr::Merged, "", pic);
    made.key = format!("orders#{number}");
    made.number = prw_types::PrNumber::new(number);
    made.ended = true;
    made.since = NOW - 60;
    made.merge.branch.gone = removed;
    made
}

#[test]
fn a_merged_pr_you_removed_is_left_out_and_the_other_stays() {
    let cards = [merged(167, true), merged(168, false)];
    let keys: Vec<&str> = shown(&cards, NOW, DAY)
        .iter()
        .map(|card| card.key.as_str())
        .collect();
    assert_eq!(keys, ["orders#168"]);
}
