use super::*;

#[test]
fn a_subtask_reads_its_storys_sprint_and_a_story_its_own() {
    let story = json!({"key": "S-1", "sprint": {"id": 5, "state": "future"}});
    let sub = json!({"key": "S-2", "parent": {"key": "S-1"}, "sprint": null});
    let rows = [&story, &sub];
    assert_eq!(target(&sub, &rows)["key"], "S-1");
    assert_eq!(target(&story, &rows)["key"], "S-1");
    let orphan = json!({"key": "S-3", "parent": {"key": "S-9"}});
    assert_eq!(target(&orphan, &[&orphan])["key"], "S-3");
}

fn board(columns: &[&[&str]]) -> Columns {
    columns
        .iter()
        .map(|one| one.iter().map(std::string::ToString::to_string).collect())
        .collect()
}

fn cats() -> Map<String, Value> {
    let all = [
        ("Pending", "indeterminate"),
        ("Ready to Test", "indeterminate"),
        ("Testing", "indeterminate"),
        ("Closed", "done"),
        ("Won't Do", "done"),
        ("Rejected", "done"),
    ];
    all.iter().map(|(n, c)| (n.to_string(), json!(c))).collect()
}

#[test]
fn rank_by_the_board() {
    let cats = cats();
    let one = board(&[
        &["Pending"],
        &["Ready to Test"],
        &["Testing"],
        &["Closed", "Won't Do"],
    ]);
    let at =
        |board: &Columns, name: &str| board.rank(&cats, name, Columns::category_of(&cats, name));
    let names = ["Pending", "Ready to Test", "Testing", "Closed", "Won't Do"];
    let ranks: Vec<_> = names.iter().map(|n| at(&one, n)).collect();
    assert!(ranks.windows(2).all(|pair| pair[0] < pair[1]), "{ranks:?}");
    let other = board(&[&["Pending"], &["Testing"], &["Ready to Test"], &["Closed"]]);
    assert!(at(&other, "Testing") < at(&other, "Ready to Test"));
    let off = at(&one, "Rejected");
    assert!(off > at(&one, "Won't Do") && off.0 == 3);
}

#[test]
fn passed_by_column_order() {
    let columns: Columns = ["Pending", "Ready to Test", "Verified on Dev"]
        .iter()
        .map(|name| vec![name.to_string()])
        .collect();
    let check =
        |status, category| Columns::passed(Some(&columns), status, category, "Ready to Test");
    assert!(check("Pending", "done"));
    assert!(check("Verified on Dev", "indeterminate"));
    assert!(check("Ready to Test", "indeterminate"));
    assert!(!check("Pending", "indeterminate"));
    assert!(!check("Blocked", "indeterminate"));
    assert!(!Columns::passed(
        None,
        "Verified on Dev",
        "indeterminate",
        "Ready to Test"
    ));
}
