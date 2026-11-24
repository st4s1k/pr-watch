// What is open: a fold never pressed shows its start, a press wins over the start, and a press changes no other fold.
use prw_window::folds::Folds;

#[test]
fn a_fold_never_pressed_shows_its_start() {
    let folds = Folds::default();
    assert!(folds.open(&Folds::part("a/b#1", "ready"), true));
    assert!(!folds.open(&Folds::part("a/b#1", "soft"), false));
}

#[test]
fn a_press_wins_over_the_start() {
    let mut folds = Folds::default();
    let key = Folds::band("Quiet");
    folds.keep(&key, true);
    assert!(folds.open(&key, false));
    folds.keep(&key, false);
    assert!(!folds.open(&key, true));
}

#[test]
fn a_press_on_one_fold_changes_no_other() {
    let mut folds = Folds::default();
    folds.keep(&Folds::part("a/b#1", "ready"), false);
    assert!(folds.open(&Folds::part("a/b#2", "ready"), true));
    folds.keep(&Folds::group("story-1"), false);
    assert!(folds.open(&Folds::group("story-2"), true));
    folds.keep(&Folds::band("Quiet"), true);
    assert!(!folds.open(&Folds::band("Not reviewed"), false));
}

#[test]
fn a_fold_kept_by_an_older_window_reads_back() {
    let kept = r#"{"again question API-301/q1":true,"band Quiet":true,"claude how review":true,"draft API-301/a.md":true,"group API-5":true,"merged prs":true,"mine a/b#1 ready":true,"question API-301/q1":true,"repo details acme/api":true,"settings reviews advanced":true,"status doing":true,"ticket API-31":true}"#;
    let folds: Folds = serde_json::from_str(kept).expect("the folds an older window kept");
    let builders = [
        Folds::again("question API-301/q1"),
        Folds::band("Quiet"),
        Folds::how("review"),
        Folds::draft("API-301", "a.md"),
        Folds::group("API-5"),
        Folds::merged("prs"),
        Folds::part("a/b#1", "ready"),
        Folds::question("API-301", "q1"),
        Folds::repo("acme/api"),
        Folds::advanced("reviews"),
        Folds::status("doing"),
        Folds::ticket("API-31"),
    ];
    for key in &builders {
        assert!(folds.open(key, false), "{key:?} reads as kept");
    }
    let other = Folds::ticket("API-3");
    assert!(!folds.open(&other, false));
    assert!(folds.open(&other, true));
    assert_eq!(serde_json::to_string(&folds).expect("the folds"), kept);
}
