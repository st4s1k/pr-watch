use prw_pr::readat::ReadAt;
use prw_store::decision::Change;

use super::*;

#[test]
fn conflict_start_notes_and_base_selection() {
    assert_eq!(
        ConflictPassRule::choose_base("feature/parent", "main", Some(true)),
        "main"
    );
    assert_eq!(
        ConflictPassRule::choose_base("feature/parent", "main", Some(false)),
        "feature/parent"
    );
    assert_eq!(ConflictPassRule::choose_base("main", "main", None), "main");

    let files = vec!["src/a.rs".into(), "src/b.rs".into()];
    let read = ReadAt::of("aaaa1111".parse().ok(), 1, files).unwrap();
    let d1 = ConflictPassRule::decide_start_notes(&read, "orders#1", "main");
    let d2 = ConflictPassRule::decide_start_notes(&read, "orders#1", "main");
    assert_eq!(d1.changes, d2.changes);
    assert_eq!(
        d1.changes,
        vec![
            Change::NoteText {
                kind: CONFLICT_FILES,
                key: "orders#1".into(),
                value: "src/a.rs\nsrc/b.rs".into(),
            },
            Change::NoteText {
                kind: CONFLICT_BASE,
                key: "orders#1".into(),
                value: "main".into(),
            },
        ]
    );
}

#[test]
fn hunks_format_and_end_validation() {
    let diff = "1\n2\n<<<<<<< main\nours\n=======\ntheirs\n>>>>>>> pr\n8\n";
    let hunks = ConflictPassRule::hunks(diff);
    assert!(hunks.contains("3  <<<<<<< main"), "{hunks}");

    let err_missing =
        ConflictPassRule::decide_end_body(false, None, true, Err("no file".into()), None)
            .unwrap_err();
    assert!(err_missing.line.contains("--none"));

    let resolved =
        ConflictPassRule::decide_end_body(false, None, false, Err("no file".into()), None).unwrap();
    assert!(resolved.is_err());

    let missing_sec = ConflictPassRule::decide_end_body(
        false,
        Some("a.rs\nb.rs"),
        true,
        Ok("## a.rs\nsuggest"),
        Some("main"),
    )
    .unwrap_err();
    assert!(missing_sec.line.contains("b.rs"), "{}", missing_sec.line);

    let ok_body = ConflictPassRule::decide_end_body(
        false,
        Some("a.rs"),
        true,
        Ok("## `a.rs`\nsuggest"),
        Some("main"),
    )
    .unwrap()
    .unwrap();
    assert!(ok_body.contains("**Conflicts with main**"));

    let empty_err =
        ConflictPassRule::decide_end_body(false, Some("a.rs"), true, Ok("   "), None).unwrap_err();
    assert!(empty_err.line.contains("empty"));

    let none_ok = ConflictPassRule::decide_end_body(true, None, true, Err(String::new()), None)
        .unwrap()
        .unwrap_err();
    assert!(none_ok.contains("nothing posted"));

    let formatted = ConflictPassRule::format_start_output(&ConflictStartSnap {
        number: PrNumber::new(301),
        repo_slug: "acme/orders".into(),
        head_sha: "a301aaaaaaaaaaaa".into(),
        onto: "main".into(),
        onto_sha: "a0a0a0a0a0a0a0a0".into(),
        base_sha: "b0b0b0b0b0b0b0".into(),
        head_short: "a301aaa".into(),
        base_short: "b0b0b0b".into(),
        file_path: "/tmp/c.md".into(),
        files: vec![
            ConflictFileDiff {
                name: "a.txt".into(),
                theirs: "+pr".into(),
                ours: "+main".into(),
                merged: "<<<<<<< main\nm\n=======\np\n>>>>>>> pr\n".into(),
            },
            ConflictFileDiff {
                name: "gone.txt".into(),
                theirs: String::new(),
                ours: String::new(),
                merged: String::new(),
            },
        ],
    });
    assert!(formatted.contains("=== a.txt"));
    assert!(formatted.contains("(the file itself conflicts"));
}

#[test]
fn a_base_with_no_main_known_stays_the_base() {
    assert_eq!(
        ConflictPassRule::choose_base("feature/parent", "", Some(true)),
        "feature/parent"
    );
}

#[test]
fn a_hunk_shows_six_lines_on_each_side_of_its_markers() {
    let mut lines: Vec<String> = (1..=20).map(|n| format!("l{n}")).collect();
    lines[7] = "<<<<<<< main".into();
    lines[9] = "=======".into();
    lines[11] = ">>>>>>> pr".into();
    let hunks = ConflictPassRule::hunks(&lines.join("\n"));
    let shown: Vec<&str> = hunks.lines().collect();
    assert_eq!(shown.first().copied(), Some("    2  l2"));
    assert_eq!(shown.last().copied(), Some("   18  l18"));
    assert_eq!(shown.len(), 17);
}

#[test]
fn two_hunks_far_apart_are_shown_with_a_gap_between_them() {
    let mut lines: Vec<String> = (1..=40).map(|n| format!("l{n}")).collect();
    for (open, close) in [(7, 9), (29, 31)] {
        lines[open] = "<<<<<<< main".into();
        lines[close] = ">>>>>>> pr".into();
    }
    let hunks = ConflictPassRule::hunks(&lines.join("\n"));
    let gaps: Vec<usize> = hunks
        .lines()
        .enumerate()
        .filter(|(_, line)| *line == "...")
        .map(|(at, _)| at)
        .collect();
    assert_eq!(gaps, vec![15]);
}

#[test]
fn a_long_print_is_cut_at_its_limit_and_says_how_much_is_left() {
    let short = "a\nb\n\n";
    assert_eq!(ConflictPassRule::cut(short), "a\nb");
    let long: Vec<String> = (1..=MAX_PRINT + 3).map(|n| n.to_string()).collect();
    let cut = ConflictPassRule::cut(&long.join("\n"));
    let shown: Vec<&str> = cut.lines().collect();
    assert_eq!(shown.len(), MAX_PRINT + 1);
    assert_eq!(shown[MAX_PRINT - 1], MAX_PRINT.to_string());
    assert_eq!(shown[MAX_PRINT], "... 3 more lines");
}

#[test]
fn an_empty_text_reads_none() {
    assert_eq!(ConflictPassRule::or_none(" \n".into()), "(none)");
    assert_eq!(ConflictPassRule::or_none("a.rs".into()), "a.rs");
}
