use super::*;
use mockall::predicate::eq;
use prw_core::session::last::LastScreens;
use prw_core::session::{ClientError, TermHue, TermRun, TermSize, TermStyle};
use prw_core::sessions::MockSessions;

fn plain_rows(ansi: &str, size: TermSize) -> Vec<Vec<TermRun>> {
    let mut rows: Vec<Vec<TermRun>> = ansi
        .split('\n')
        .map(|line| {
            let text = line.trim_end_matches('\r').trim_end();
            if text.is_empty() {
                Vec::new()
            } else {
                vec![TermRun::plain(text.to_string())]
            }
        })
        .collect();
    rows.resize_with(usize::from(size.rows), Vec::new);
    rows
}

fn painter() -> MockSessions {
    let mut sessions = MockSessions::new();
    sessions.expect_paint_screen().returning(plain_rows);
    sessions
}

fn gone() -> MockSessions {
    let mut sessions = painter();
    sessions
        .expect_screen_since()
        .returning(|id, _| Err(ClientError::NotRunning(id.to_string())));
    sessions
}

fn folder(name: &str) -> StateDir {
    let dir = StateDir::new(
        std::env::temp_dir().join(format!("prw-watch-{name}-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&*dir);
    std::fs::create_dir_all(dir.join("sessions")).unwrap();
    dir
}

#[test]
fn the_answer_gives_each_run_its_hues_and_marks() {
    let screen =
        json!({"cols": 20, "rows": 2, "ansi": "\x1b[1;32mok\x1b[0m plain\x1b[38;2;1;2;3m\x1b[4mx"});
    let mut sessions = MockSessions::new();
    sessions
        .expect_paint_screen()
        .with(
            eq("\x1b[1;32mok\x1b[0m plain\x1b[38;2;1;2;3m\x1b[4mx"),
            eq(TermSize::new(20, 2)),
        )
        .returning(|_, _| {
            vec![
                vec![
                    TermRun {
                        text: "ok".into(),
                        fg: TermHue::Ansi(2),
                        bg: TermHue::Ground,
                        style: TermStyle::from_bits(TermStyle::BOLD),
                    },
                    TermRun::plain(" plain".into()),
                    TermRun {
                        text: "x".into(),
                        fg: TermHue::Rgb { r: 1, g: 2, b: 3 },
                        bg: TermHue::Ground,
                        style: TermStyle::from_bits(TermStyle::UNDER),
                    },
                ],
                Vec::new(),
            ]
        });
    let watched = Watched::from(&sessions, &screen, true, 0);
    let answer = watched.answer();
    assert_eq!(
        (&answer["ok"], &answer["live"]),
        (&json!(true), &json!(true))
    );
    assert_eq!(
        answer["rows"][0],
        json!([
            {"text": "ok", "fg": {"ansi": 2}, "bg": "ground", "bold": true, "dim": false, "italic": false, "under": false},
            {"text": " plain", "fg": "text", "bg": "ground", "bold": false, "dim": false, "italic": false, "under": false},
            {"text": "x", "fg": {"rgb": [1, 2, 3]}, "bg": "ground", "bold": false, "dim": false, "italic": false, "under": true},
        ])
    );
}

#[test]
fn an_ended_sessions_last_screen_says_when_it_ended_and_is_not_live() {
    let dir = folder("ended");
    let t1: prw_types::SessionId = "t1".parse().unwrap();
    LastScreens::new(&dir).keep(
        &t1,
        &json!({"cols": 10, "rows": 1, "ansi": "bye"}),
        "Success",
        1_000_000,
    );
    let answer = Watched::read(&dir, &gone(), "t1", "")
        .expect("a kept screen")
        .answer();
    assert_eq!(answer["live"], false, "{answer}");
    assert_eq!(answer["rows"][0][0]["text"], "bye", "{answer}");
    assert!(!answer["ended"].as_str().unwrap().is_empty(), "{answer}");
    let _ = std::fs::remove_dir_all(&*dir);
}

#[test]
fn an_unfit_id_has_no_screen() {
    let dir = folder("unfit");
    std::fs::write(
        dir.join("outside.screen"),
        json!({"cols": 10, "rows": 1, "ansi": "secret"}).to_string(),
    )
    .unwrap();
    let sessions = painter();
    assert!(Watched::read(&dir, &sessions, "../outside", "").is_none());
    assert!(Watched::read(&dir, &sessions, "a..b", "").is_none());
    assert!(Watched::read(&dir, &sessions, "", "").is_none());
    assert!(Watched::read(&dir, &sessions, &"a".repeat(121), "").is_none());
    let _ = std::fs::remove_dir_all(&*dir);
}

#[test]
fn history_rows_come_before_the_screen_in_order() {
    let page = |from: usize| {
        let lines: Vec<String> = (from..from + 10).map(|n| format!("h{n}")).collect();
        json!({"ansi": lines.join("\r\n"), "rows": 10})
    };
    let shown: Vec<String> = (0..10).map(|n| format!("s{n}")).collect();
    let mut screen = json!({
        "cols": 20, "rows": 10, "ansi": shown.join("\r\n"),
        "history": [page(0), page(10), page(20)],
    });
    let sessions = painter();
    let answer = Watched::from(&sessions, &screen, true, 0).answer();
    assert_eq!(answer["rows"].as_array().unwrap().len(), 40, "{answer}");
    for (row, text) in [(0, "h0"), (29, "h29"), (30, "s0"), (39, "s9")] {
        assert_eq!(answer["rows"][row][0]["text"], text, "row {row}");
    }
    assert_eq!(answer["history"], 30);

    screen.as_object_mut().unwrap().remove("history");
    let answer = Watched::from(&sessions, &screen, false, 0).answer();
    assert_eq!(answer["rows"].as_array().unwrap().len(), 10, "{answer}");
    assert_eq!(answer["rows"][0][0]["text"], "s0");
    assert_eq!(answer["history"], 0);
}

#[test]
fn a_live_sessions_screen_is_read_from_its_host_since_the_line_asked() {
    let dir = folder("live");
    let mut sessions = painter();
    let t1: prw_types::SessionId = "t1".parse().unwrap();
    sessions
        .expect_screen_since()
        .with(eq(t1), eq("40"))
        .returning(|_, _| Ok(json!({"cols": 10, "rows": 1, "ansi": "working"})));

    let answer = Watched::read(&dir, &sessions, "t1", "40")
        .expect("a live screen")
        .answer();

    assert_eq!(answer["live"], true, "{answer}");
    assert_eq!(answer["rows"][0][0]["text"], "working", "{answer}");
    let _ = std::fs::remove_dir_all(&*dir);
}
