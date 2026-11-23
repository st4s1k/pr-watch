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
