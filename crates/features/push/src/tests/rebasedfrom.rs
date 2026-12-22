use crate::pushworld::{World, KEY};

use super::*;

fn listed(heads: &[&str]) -> Vec<String> {
    heads.iter().map(ToString::to_string).collect()
}

#[test]
fn a_note_with_one_head_reads_as_a_list_of_one() {
    let mut world = World::new("one-old-head");
    assert_eq!(RebasedFrom::heads(&world.conn, KEY), Ok(Vec::new()));
    world.keep_note("rebased-from", KEY, "aaaa111");
    assert_eq!(
        RebasedFrom::heads(&world.conn, KEY),
        Ok(listed(&["aaaa111"]))
    );
    assert_eq!(RebasedFrom::keys(&world.conn), Ok(listed(&[KEY])));
}

#[test]
fn the_old_heads_of_one_repo_are_read_at_once_by_pr() {
    let mut world = World::new("old-heads-in-repo");
    world.keep_note("rebased-from", "orders#165", "aaaa111");
    world.keep_note("rebased-from", "orders#166", "cccc333 bbbb222");
    world.keep_note("rebased-from", "orders-web#165", "dddd444");
    let kept = RebasedFrom::heads_in_repo(&world.conn, "orders").unwrap();
    assert_eq!(
        kept,
        HashMap::from([
            (PrNumber::new(165), listed(&["aaaa111"])),
            (PrNumber::new(166), listed(&["cccc333", "bbbb222"])),
        ])
    );
}

#[test]
fn a_second_push_keeps_both_heads_newest_first() {
    let world = World::new("two-old-heads");
    for head in ["aaaa111", "bbbb222"] {
        RebasedFrom::add(&world.conn, KEY, head).unwrap();
    }
    let kept = RebasedFrom::heads(&world.conn, KEY);
    assert_eq!(kept, Ok(listed(&["bbbb222", "aaaa111"])));
}

#[test]
fn a_head_pushed_over_again_comes_first_and_stands_once() {
    let heads = listed(&["bbbb222", "aaaa111"]);
    assert_eq!(RebasedFrom::with(&heads, "aaaa111"), "aaaa111 bbbb222");
}

#[test]
fn the_oldest_head_goes_past_twenty() {
    let heads: Vec<String> = (1..=20).map(|n| format!("head{n}")).collect();
    let kept = RebasedFrom::with(&heads, "newest");
    let kept: Vec<&str> = kept.split(' ').collect();
    assert_eq!(kept.len(), 20);
    assert_eq!((kept[0], kept[19]), ("newest", "head19"));
}

#[test]
fn a_branch_stood_on_the_newest_head_it_holds() {
    let heads = listed(&["cccc333", "bbbb222", "aaaa111"]);
    let held = |held: &'static [&str]| RebasedFrom::stood_on(&heads, |head| held.contains(&head));
    assert_eq!(held(&["aaaa111", "bbbb222"]), Some("bbbb222"));
    assert_eq!(held(&[]), None);
}
