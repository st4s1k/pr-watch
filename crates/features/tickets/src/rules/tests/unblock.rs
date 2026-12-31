use super::*;

fn link(key: &str, cleared: bool, pr_merged: bool) -> BlockerLink<'_> {
    BlockerLink {
        key,
        cleared,
        pr_merged,
    }
}

fn row<'a>(key: &'a str, held: bool, links: Vec<BlockerLink<'a>>) -> UnblockRow<'a> {
    UnblockRow {
        key,
        parent: None,
        done: false,
        held,
        links,
    }
}

fn signal_of(rows: &[UnblockRow<'_>], key: &str) -> Option<Unblock> {
    let unblocks = Unblocks { rows };
    let row = rows.iter().find(|row| row.key == key).unwrap();
    unblocks.signal(row)
}

#[test]
fn signal_1_fires_when_every_blocker_link_is_cleared() {
    let rows = [row("PRJ-1", true, vec![link("PRJ-9", true, false)])];
    assert_eq!(
        signal_of(&rows, "PRJ-1"),
        Some(Unblock::Cleared(vec!["PRJ-9".into()]))
    );
}

#[test]
fn signal_1_waits_while_a_blocker_is_still_open() {
    let rows = [row(
        "PRJ-1",
        true,
        vec![link("PRJ-9", true, false), link("PRJ-8", false, false)],
    )];
    assert_eq!(signal_of(&rows, "PRJ-1"), None);
}

#[test]
fn a_held_ticket_with_no_blocker_links_never_fires() {
    let rows = [row("PRJ-1", true, Vec::new())];
    assert_eq!(signal_of(&rows, "PRJ-1"), None);
}

#[test]
fn a_ticket_that_is_not_held_has_no_signal() {
    let rows = [row("PRJ-1", false, vec![link("PRJ-9", true, false)])];
    assert_eq!(signal_of(&rows, "PRJ-1"), None);
}

#[test]
fn signal_2_fires_for_a_held_story_with_an_unblocked_subtask() {
    let mut subtask = row("PRJ-2", true, vec![link("PRJ-9", true, false)]);
    subtask.parent = Some("PRJ-1");
    let rows = [row("PRJ-1", true, Vec::new()), subtask];
    assert_eq!(
        signal_of(&rows, "PRJ-1"),
        Some(Unblock::Subtask(vec!["PRJ-2".into()]))
    );
}

#[test]
fn signal_2_ignores_a_subtask_that_is_done_or_still_blocked() {
    let mut done = row("PRJ-2", false, vec![link("PRJ-9", true, false)]);
    done.parent = Some("PRJ-1");
    done.done = true;
    let mut blocked = row("PRJ-3", true, vec![link("PRJ-8", false, false)]);
    blocked.parent = Some("PRJ-1");
    let rows = [row("PRJ-1", true, Vec::new()), done, blocked];
    assert_eq!(signal_of(&rows, "PRJ-1"), None);
}

#[test]
fn signal_3_fires_when_each_open_blocker_has_a_merged_pr_and_no_open_pr() {
    let rows = [row(
        "PRJ-1",
        true,
        vec![link("PRJ-9", false, true), link("PRJ-8", true, false)],
    )];
    assert_eq!(
        signal_of(&rows, "PRJ-1"),
        Some(Unblock::BlockerPr(vec!["PRJ-9".into()]))
    );
}

#[test]
fn signal_3_waits_when_one_open_blocker_has_no_merged_pr() {
    let rows = [row(
        "PRJ-1",
        true,
        vec![link("PRJ-9", false, true), link("PRJ-8", false, false)],
    )];
    assert_eq!(signal_of(&rows, "PRJ-1"), None);
}

#[test]
fn only_a_cleared_blocker_clears_by_itself() {
    assert!(Unblock::Cleared(vec!["PRJ-9".into()]).clears_by_itself());
    assert!(!Unblock::BlockerPr(vec!["PRJ-9".into()]).clears_by_itself());
    assert!(!Unblock::Subtask(vec!["PRJ-2".into()]).clears_by_itself());
}

#[test]
fn signal_4_fires_when_a_held_ticket_loses_both_holds_with_no_open_blocker() {
    let before = Unblocks {
        rows: &[row("PRJ-1", true, vec![link("PRJ-9", false, false)])],
    }
    .step(&Seen::default())
    .seen;
    let rows = [row("PRJ-1", false, vec![link("PRJ-9", false, false)])];
    let step = Unblocks { rows: &rows }.step(&before);
    assert!(step.told.is_empty(), "an open blocker is not an unblock");

    let before = Unblocks {
        rows: &[row("PRJ-1", true, Vec::new())],
    }
    .step(&Seen::default())
    .seen;
    let rows = [row("PRJ-1", false, Vec::new())];
    let step = Unblocks { rows: &rows }.step(&before);
    assert_eq!(
        step.told,
        vec![Told {
            key: "PRJ-1".into(),
            why: Unblock::ManualClear.why()
        }]
    );
    assert_eq!(step.seen, Seen::default());
}

#[test]
fn a_ticket_never_seen_held_does_not_fire_signal_4() {
    let rows = [row("PRJ-1", false, Vec::new())];
    assert_eq!(
        Unblocks { rows: &rows }.step(&Seen::default()).told,
        Vec::new()
    );
}

#[test]
fn repeated_polls_tell_one_unblock_once() {
    let rows = [row("PRJ-1", true, vec![link("PRJ-9", true, false)])];
    let unblocks = Unblocks { rows: &rows };
    let first = unblocks.step(&Seen::default());
    assert_eq!(first.told.len(), 1);
    assert_eq!(first.seen.unblocked("PRJ-1"), Some("blocker PRJ-9 is done"));
    let second = unblocks.step(&first.seen);
    assert_eq!(second.told, Vec::new());
    assert_eq!(second.seen, first.seen);
}

#[test]
fn a_reblocked_ticket_that_clears_again_tells_again() {
    let cleared = [row("PRJ-1", true, vec![link("PRJ-9", true, false)])];
    let blocked = [row("PRJ-1", true, vec![link("PRJ-9", false, false)])];
    let told = Unblocks { rows: &cleared }.step(&Seen::default()).seen;
    let reblocked = Unblocks { rows: &blocked }.step(&told).seen;
    assert_eq!(reblocked.unblocked("PRJ-1"), None);
    let again = Unblocks { rows: &cleared }.step(&reblocked);
    assert_eq!(again.told.len(), 1);
}

#[test]
fn a_cleared_ticket_that_loses_its_hold_after_the_tell_stays_quiet() {
    let cleared = [row("PRJ-1", true, vec![link("PRJ-9", true, false)])];
    let told = Unblocks { rows: &cleared }.step(&Seen::default()).seen;
    let free = [row("PRJ-1", false, vec![link("PRJ-9", true, false)])];
    let step = Unblocks { rows: &free }.step(&told);
    assert_eq!(step.told, Vec::new());
    assert_eq!(step.seen, Seen::default());
}

#[test]
fn a_ticket_missing_from_the_read_keeps_its_mark() {
    let held = [row("PRJ-1", true, vec![link("PRJ-9", false, false)])];
    let before = Unblocks { rows: &held }.step(&Seen::default()).seen;
    let step = Unblocks { rows: &[] }.step(&before);
    assert_eq!(step.seen, before);
}
