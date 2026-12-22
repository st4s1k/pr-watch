use crate::allocs::Counting;
use crate::screen::{self, Screen};
use prw_window::folds::Folds;
use prw_window::layout::Layout;

#[global_allocator]
static COUNTING: Counting = Counting;

#[cfg(feature = "plus")]
#[test]
#[cfg_attr(
    any(feature = "dev", not(target_os = "macos")),
    ignore = "the limits are counted on a Mac, without puffin"
)]
fn every_screen_draws_a_frame_within_its_limit() {
    let screens = Screen::all();
    assert_eq!(screens.len(), 17, "every screen of the window is held");
    let mut over = Vec::new();
    for screen in &screens {
        let allocations = Counting::a_frame(&mut screen.warmed());
        println!(
            "{} | {allocations} allocations | limit {}",
            screen.name, screen.limit
        );
        over.extend(screen.over(allocations));
    }
    assert!(over.is_empty(), "screens over their limit: {over:#?}");
}

#[test]
fn a_screen_over_its_limit_is_named_with_its_count() {
    let activity = Screen::named("Activity").allowed(0);
    let said = activity
        .over(Counting::a_frame(&mut activity.warmed()))
        .expect("a limit of 0 allocations is always over");
    assert!(
        said.starts_with("Activity allocates "),
        "it names the screen and its count: {said}"
    );
    assert!(
        said.ends_with("its limit is 0"),
        "it names the limit: {said}"
    );
}

#[test]
fn a_fast_frame_writes_nothing_and_allocates_nothing() {
    let allocated = Counting::during(|| {
        prw_window::frames::Frames::after(
            std::time::Duration::from_millis(15),
            std::time::Duration::ZERO,
            None,
            None,
            || unreachable!("the load is read only for a frame over its budget"),
        );
    });
    assert_eq!(allocated, 0, "a fast frame allocates nothing");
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
    let (mut layout, frame, mut folds) = Layout::open(Box::new(crate::common::FileLayoutStore(
        screen::layout("kept"),
    )));
    folds.keep(&Folds::ticket("API-31"), true);
    layout.keep(&frame, &folds);
    let allocated = Counting::during(|| layout.keep(&frame, &folds));
    assert_eq!(
        allocated, 0,
        "a layout that did not change is kept with no allocation"
    );
}
