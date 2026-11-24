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
