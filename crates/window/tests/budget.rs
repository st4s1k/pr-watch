#![allow(clippy::disallowed_methods)]
#[path = "profile/allocs.rs"]
mod allocs;
#[path = "profile/clock.rs"]
mod clock;
mod common;
#[path = "profile/long.rs"]
mod long;
#[path = "profile/screen.rs"]
mod screen;

use allocs::Counting;
use prw_window::folds::Folds;
use prw_window::layout::Layout;
use screen::Screen;

#[global_allocator]
static COUNTING: Counting = Counting;

#[test]
#[cfg_attr(
    any(feature = "dev", not(target_os = "macos")),
    ignore = "the limits are measured on a Mac, without puffin"
)]
fn every_screen_draws_a_frame_within_its_limit() {
    let screens = Screen::all();
    assert_eq!(screens.len(), 17, "every screen of the window is held");
    let mut over = Vec::new();
    for screen in &screens {
        let ms = screen.drew();
        let allocations = Counting::a_frame(&mut screen.warmed());
        println!(
            "{} | {ms:.2} ms | limit {:.2} ms | {allocations} allocations",
            screen.name, screen.limit_ms
        );
        over.extend(screen.over(ms));
    }
    assert!(over.is_empty(), "screens over their limit: {over:#?}");
}

#[test]
fn a_screen_over_its_limit_is_named_with_its_time() {
    let activity = Screen::all()
        .into_iter()
        .find(|screen| screen.name == "Activity")
        .expect("the Activity screen")
        .allowed(0.0);
    let said = activity
        .over(activity.drew())
        .expect("a limit of 0 ms is always over");
    assert!(
        said.starts_with("Activity draws a frame in "),
        "it names the screen and its time: {said}"
    );
    assert!(
        said.ends_with("its limit is 0.00 ms"),
        "it names the limit: {said}"
    );
}

#[test]
fn a_fold_is_read_with_no_allocation() {
    let mut folds = Folds::default();
    folds.keep(&Folds::ticket("API-31"), true);
    let mut seen = (false, false);
    let allocated = Counting::during(|| {
        seen.0 = folds.open(&Folds::ticket("API-31"), false);
        seen.1 = folds.open(&Folds::part("acme/api#212", "row behind-1"), true);
    });
    assert_eq!(
        seen,
        (true, true),
        "a kept fold reads as kept, an unkept one as its start"
    );
    assert_eq!(allocated, 0, "a fold is read with no allocation");
}

#[test]
fn a_layout_that_did_not_change_is_kept_with_no_allocation() {
    let (mut layout, frame, mut folds) = Layout::open(screen::layout("kept"));
    folds.keep(&Folds::ticket("API-31"), true);
    layout.keep(&frame, &folds);
    let allocated = Counting::during(|| layout.keep(&frame, &folds));
    assert_eq!(
        allocated, 0,
        "a layout that did not change is kept with no allocation"
    );
}
