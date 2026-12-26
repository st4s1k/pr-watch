use super::*;

#[test]
fn parses_ansi_colors_and_styles() {
    let mut term = LocalTerm::new(LocalSize::new(40, 5));
    term.process(b"\x1b[31;1mred\x1b[0m \x1b[38;5;196mx\x1b[0m \x1b[38;2;1;2;3mrgb\x1b[0m \x1b[7minv\x1b[0m \x1b[2;3;4msty\x1b[0m");
    let snap = term.snapshot();
    assert_eq!(snap.plain_lines(), vec!["red x rgb inv sty"]);
    let row = &snap.rows[0];
    assert_eq!(row[0].text, "red");
    assert_eq!(row[0].fg, LocalHue::Ansi(1));
    assert!(row[0].style.bold());
    assert!(row
        .iter()
        .any(|r| r.text == "x" && r.fg == LocalHue::Rgb { r: 255, g: 0, b: 0 }));
    assert!(row
        .iter()
        .any(|r| r.text == "rgb" && r.fg == LocalHue::Rgb { r: 1, g: 2, b: 3 }));
    assert!(row
        .iter()
        .any(|r| r.text == "inv" && r.fg == LocalHue::Ground && r.bg == LocalHue::Text));
    assert!(row
        .iter()
        .any(|r| r.text == "sty" && r.style.dim() && r.style.italic() && r.style.under()));
}

#[test]
fn tracks_cursor_position_and_visibility() {
    let mut term = LocalTerm::new(LocalSize::new(20, 5));
    term.process(b"ab\r\ncde");
    let snap = term.snapshot();
    assert_eq!(
        snap.cursor,
        LocalCursor {
            row: 1,
            col: 3,
            visible: true
        }
    );
    term.process(b"\x1b[?25l");
    assert!(!term.snapshot().cursor.visible);
    term.process(b"\x1b[?25h\x1b[1;2H");
    assert_eq!(
        term.snapshot().cursor,
        LocalCursor {
            row: 0,
            col: 1,
            visible: true
        }
    );
}

#[test]
fn preserves_scrollback_and_offsets_cursor() {
    let mut term = LocalTerm::new(LocalSize::new(20, 3));
    for i in 0..6 {
        term.process(format!("line {i}\r\n").as_bytes());
    }
    let snap = term.snapshot();
    let lines = snap.plain_lines();
    assert_eq!(lines[0], "line 0");
    assert_eq!(lines[5], "line 5");
    assert_eq!(snap.cursor.row, 6);
    assert_eq!(snap.cursor.col, 0);
}

#[test]
fn resize_updates_size_and_bumps_version() {
    let mut term = LocalTerm::new(LocalSize::new(40, 10));
    let v0 = term.snapshot().version;
    term.resize(LocalSize::new(80, 24));
    let snap = term.snapshot();
    assert_eq!(snap.size, LocalSize::new(80, 24));
    assert!(snap.version > v0);
}

#[test]
fn clear_empties_buffer_and_scrollback() {
    let mut term = LocalTerm::new(LocalSize::new(20, 3));
    for i in 0..6 {
        term.process(format!("line {i}\r\n").as_bytes());
    }
    let v0 = term.snapshot().version;
    term.clear();
    let snap = term.snapshot();
    assert!(snap.version > v0);
    assert!(snap.plain_lines().iter().all(String::is_empty));
    assert_eq!(snap.cursor.row, 0);
    assert_eq!(snap.cursor.col, 0);
}

#[test]
fn paint_rows_gives_each_run_its_hues_and_marks() {
    let rows = LocalTerm::paint_rows(
        "\x1b[1;32mok\x1b[0m plain\x1b[38;2;1;2;3m\x1b[4mx",
        LocalSize::new(20, 2),
    );
    assert_eq!(
        rows[0],
        vec![
            LocalRun {
                text: "ok".into(),
                fg: LocalHue::Ansi(2),
                bg: LocalHue::Ground,
                style: LocalStyle::from_bits(LocalStyle::BOLD),
            },
            LocalRun::plain(" plain".into()),
            LocalRun {
                text: "x".into(),
                fg: LocalHue::Rgb { r: 1, g: 2, b: 3 },
                bg: LocalHue::Ground,
                style: LocalStyle::from_bits(LocalStyle::UNDER),
            },
        ]
    );
    assert_eq!(rows[1], Vec::new());
}
