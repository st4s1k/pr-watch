use prw_dev::queuecard::QueueCard;
use prw_dev::reader::queue::QueueRow;

#[test]
fn the_builds_mark_skips_a_row_that_needs_a_picture() {
    let held = QueueRow {
        id: "a".into(),
        picture: vec!["~/.pr-watch-dev/mockups/a.png".into()],
        ..QueueRow::default()
    };
    let plain = QueueRow {
        id: "b".into(),
        ..QueueRow::default()
    };
    assert_eq!(QueueCard::gate_row(&[&held, &plain]), Some(1));
}

#[test]
fn yes_is_an_action_only_when_a_row_is_drawn() {
    let plain = QueueRow {
        id: "a".into(),
        ..QueueRow::default()
    };
    let held = QueueRow {
        id: "b".into(),
        picture: vec!["~/.pr-watch-dev/mockups/b.png".into()],
        ..QueueRow::default()
    };
    let drawn = QueueRow {
        id: "c".into(),
        picture: vec!["~/.pr-watch-dev/mockups/c.png".into()],
        drawn: true,
        ..QueueRow::default()
    };
    assert_eq!(QueueCard::actions(&[plain.clone(), held]), []);
    assert_eq!(QueueCard::actions(&[plain, drawn]).len(), 1);
}

#[test]
fn missing_path_line_drops_once_file_exists_on_disk() {
    std::env::remove_var("PR_WATCH_DEV_HOME");
    let home = std::env::temp_dir().join(format!("prw-queuecard-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let drawn_path = "~/.pr-watch-dev/mockups/card/drawn.png";
    let absent_path = "~/.pr-watch-dev/mockups/card/absent.png";
    let file = home.join(".pr-watch-dev/mockups/card/drawn.png");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, b"png").unwrap();

    let row = QueueRow {
        id: "card".into(),
        picture: vec![drawn_path.into(), absent_path.into()],
        drawn: false,
        ..QueueRow::default()
    };
    let lines = QueueCard::queued(&row, &home);
    let _ = std::fs::remove_dir_all(&home);
    assert!(!lines.iter().any(|l| l.contains(drawn_path)));
    assert!(lines
        .iter()
        .any(|l| l == &format!("Missing: {absent_path}.")));
}
