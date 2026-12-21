use super::*;

#[test]
fn refuse_another_owner_checks_job_and_other_prs() {
    let err = ItemsRule::refuse_another_owner(&OwnerSnap {
        pr: "o#1",
        item: "f1",
        state_word: "Fixing",
        kept_job: "fix-o#1-2",
        yours: false,
        job: "fix-o#1-1",
        item_owners: &[],
    })
    .unwrap_err();
    assert!(err.line.contains("does not own o#1"));

    let cross = ItemsRule::refuse_another_owner(&OwnerSnap {
        pr: "o#1",
        item: "f1",
        state_word: "Fixing",
        kept_job: "fix-o#1-2",
        yours: false,
        job: "fix-o#1-2",
        item_owners: &["o#2".into()],
    })
    .unwrap_err();
    assert!(cross.line.contains("belongs to o#2, not o#1"));
}

#[test]
fn close_all_moves_only_open_items_with_pinned_versions() {
    let decision = ItemsRule::decide_close_all(
        &[
            CloseItemSnap {
                key: "o#1/f1".into(),
                state: Item::Open,
                version: 1,
            },
            CloseItemSnap {
                key: "o#1/f2".into(),
                state: Item::Done,
                version: 3,
            },
        ],
        "o#1",
    );
    assert_eq!(decision.changes.len(), 1);
    assert!(matches!(
        decision.changes[0],
        Change::Move(ref m) if m.key == "o#1/f1" && m.read == 1
    ));
}

#[test]
fn rows_split_into_the_ones_already_there_and_the_rest() {
    let row = |item: &str| ItemRow {
        item: item.into(),
        kind: "finding".into(),
        state: "open".into(),
        word: "Open".into(),
        version: 1,
        since: 0,
        parked: false,
        why: String::new(),
    };
    let existing: HashSet<String> = ["f2".to_string()].into();
    let ids = |rows: Vec<ItemRow>| rows.into_iter().map(|one| one.item).collect::<Vec<_>>();
    assert_eq!(
        ids(ItemsRule::filter_rows(
            vec![row("f1"), row("f2"), row("f3")],
            &existing,
            false
        )),
        vec!["f1", "f3"]
    );
    assert_eq!(
        ids(ItemsRule::filter_rows(
            vec![row("f1"), row("f2"), row("f3")],
            &existing,
            true
        )),
        vec!["f2"]
    );
}
