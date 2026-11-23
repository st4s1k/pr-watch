use super::*;
use prw_core::session::last::LastScreens;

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
    let watched = Watched::from(&screen, true, 0);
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
    let page = watched.context();
    assert_eq!(page["rows"][0][0]["class"], "fg2 bold", "{page}");
    assert_eq!(page["rows"][0][2]["style"], "color:#010203", "{page}");
    assert_eq!(page["rows"][0][2]["class"], "under", "{page}");
}

#[test]
fn an_ended_sessions_last_screen_says_when_it_ended_and_is_not_live() {
    let dir = folder("ended");
    LastScreens::new(&dir).keep(
        "t1",
        &json!({"cols": 10, "rows": 1, "ansi": "bye"}),
        "Success",
        1_000_000,
    );
    let answer = Watched::read(&dir, "t1").expect("a kept screen").answer();
    assert_eq!(answer["live"], false, "{answer}");
    assert_eq!(answer["rows"][0][0]["text"], "bye", "{answer}");
    assert!(!answer["ended"].as_str().unwrap().is_empty(), "{answer}");
    let _ = std::fs::remove_dir_all(&*dir);
}

#[test]
fn an_unfit_id_has_no_screen() {
    let dir = folder("unfit");
    // a file beside the sessions folder, which `../outside` would reach
    std::fs::write(
        dir.join("outside.screen"),
        json!({"cols": 10, "rows": 1, "ansi": "secret"}).to_string(),
    )
    .unwrap();
    assert!(Watched::read(&dir, "../outside").is_none());
    assert!(Watched::read(&dir, "a..b").is_none());
    assert!(Watched::read(&dir, "").is_none());
    assert!(Watched::read(&dir, &"a".repeat(121)).is_none());
    let _ = std::fs::remove_dir_all(&*dir);
}
