use super::*;
use serde_json::json;

#[test]
fn a_last_screen_goes_after_the_keep_days_and_not_before() {
    let dir = StateDir::new(std::env::temp_dir().join(format!("prw-last-{}", std::process::id())));
    std::fs::create_dir_all(dir.join("sessions")).unwrap();
    LastScreens::new(&dir).keep(
        "a",
        &json!({"cols": 80, "rows": 24, "ansi": "x"}),
        "Success",
        1_000,
    );
    assert_eq!(
        LastScreens::new(&dir).of("a").unwrap()["ended"],
        clock::stamp(1_000)
    );
    assert_eq!(LastScreens::new(&dir).of("a").unwrap()["how"], "Success");
    let kept_now = SystemTime::now();
    assert_eq!(
        LastScreens::new(&dir).prune(kept_now + Duration::from_secs(6 * 86_400), 7),
        0
    );
    assert_eq!(
        LastScreens::new(&dir).prune(kept_now + Duration::from_secs(8 * 86_400), 7),
        1
    );
    assert!(LastScreens::new(&dir).of("a").is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_ended_sessions_last_screen_keeps_its_history_and_one_without_it_still_reads() {
    let dir = StateDir::new(
        std::env::temp_dir().join(format!("prw-last-history-{}", std::process::id())),
    );
    std::fs::create_dir_all(dir.join("sessions")).unwrap();
    let history = json!([{"ansi": "above", "rows": 1}]);
    let screens = LastScreens::new(&dir);
    screens.keep(
        "new",
        &json!({"cols": 80, "rows": 24, "ansi": "x", "history": history}),
        "Success",
        1_000,
    );
    screens.keep(
        "old",
        &json!({"cols": 80, "rows": 24, "ansi": "x"}),
        "Success",
        1_000,
    );
    assert_eq!(screens.of("new").unwrap()["history"], history);
    assert_eq!(screens.of("old").unwrap()["ansi"], "x");
    let _ = std::fs::remove_dir_all(&*dir);
}
