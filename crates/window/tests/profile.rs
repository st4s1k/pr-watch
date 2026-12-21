use crate::common::fixed::{Fixed, REVIEWS_WORLD, TICKETS_WORLD, WORLD};
use crate::measured::Measured;
use crate::screen::{self, layout, only, window, Screen};
use eframe::egui::{self, Key};
use egui_kittest::kittest::Queryable;
use prw_window::app::App;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::profile::{MemProfileStore, Profiler};
use prw_window::settings::Section;
use prw_window::uikit::{UiKit, UiKitState};
use prw_window::window::Window;
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::time::{Duration, Instant};

const KEPT_FRAMES: usize = 1000;
const MORE_FRAMES: usize = 100;

struct Full;

impl Write for Full {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::other("disk full"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Err(io::Error::other("disk full"))
    }
}

fn spin(span: Duration) {
    let until = Instant::now() + span;
    while Instant::now() < until {
        std::hint::spin_loop();
    }
}

fn frame(profiler: &Profiler, span: Duration) {
    profiler.new_frame();
    puffin::profile_scope!("hot");
    spin(span);
}

fn scopes_of(app: fn(&mut App), name: &str) -> Vec<String> {
    let mut harness = window(name, screen::plain(), app);
    harness.state_mut().profiler.toggle();
    harness.run_steps(8);
    let profiler = &harness.state().profiler;
    profiler
        .costs(profiler.frames())
        .into_iter()
        .map(|cost| cost.name)
        .collect()
}

fn appearance(app: &mut App) {
    only(app, Pane::Settings);
    app.state.settings.section = Section::General;
}

#[test]
fn dev_profiler_saves_and_reads_puffin_frames() {
    let name = "profiler-keeps-frames";
    let prs = serde_json::from_str::<MyPrs>(WORLD).expect("a my-prs world");
    let mut harness = window(name, Fixed::new(prs, TICKETS_WORLD, REVIEWS_WORLD), |_| {});
    harness.run_steps(3);
    assert!(!harness.state().profiler.is_open(), "it starts shut");

    harness.key_press(Key::F12);
    harness.run_steps(3);
    assert!(harness.state().profiler.is_open(), "F12 opens it");
    let profiler = &harness.state().profiler;
    assert!(
        profiler
            .costs(profiler.frames())
            .iter()
            .any(|cost| cost.name == "Profiler::show"),
        "the profiler's own time is its own scope, not the window's"
    );

    harness.get_by_label("Save").click();
    harness.run_steps(3);
    let file = layout(name).with_extension("puffin");
    assert!(
        std::fs::metadata(&file).is_ok_and(|kept| kept.len() > 0),
        "Save writes the frames to {}",
        file.display()
    );

    harness
        .get_by_role_and_label(egui::Role::Button, "Load")
        .click();
    harness.run_steps(3);
    let profiler = &harness.state().profiler;
    assert!(profiler.is_loaded(), "Load reads them back");
    assert!(profiler.frames() > 0, "the file holds frames");
    let costs = profiler.costs(profiler.frames());
    assert!(
        costs.iter().any(|cost| cost.place.contains("src/app.rs:")),
        "the frames hold the scopes of the window: {costs:?}"
    );

    harness.get_by_label("Live").click();
    harness.run_steps(3);
    assert!(
        !harness.state().profiler.is_loaded(),
        "Live goes back to the running window"
    );

    harness.key_press(Key::F12);
    harness.run_steps(3);
    assert!(!harness.state().profiler.is_open(), "F12 shuts it again");
}

#[test]
fn the_profiler_says_how_many_frames_its_numbers_add_up() {
    let prs = serde_json::from_str::<MyPrs>(WORLD).expect("a my-prs world");
    let mut harness = window(
        "profiler-counts",
        Fixed::new(prs, TICKETS_WORLD, REVIEWS_WORLD),
        |_| {},
    );
    harness.key_press(Key::F12);
    harness.run_steps(130);
    let profiler = &harness.state().profiler;
    let counted = profiler.counted();
    assert!(
        profiler.frames() > counted,
        "more frames are kept than added up"
    );
    let windows = profiler
        .costs(counted)
        .iter()
        .find(|cost| cost.name == "App::show")
        .map(|cost| cost.calls);
    assert_eq!(
        windows,
        Some(counted),
        "the numbers add up as many frames as the profiler says"
    );
}

#[test]
fn profiles_all_seventeen_screens_over_long_lists() {
    let screens = Screen::all();
    assert_eq!(screens.len(), 17, "every screen of the window is profiled");
    let mut places: BTreeMap<String, (String, f64)> = BTreeMap::new();
    for screen in &screens {
        let measured = Measured::of(screen);
        assert!(
            !measured.costs.is_empty(),
            "{} records no scope",
            measured.name
        );
        for (scope, rows) in screen.drawn {
            let calls = measured.calls(scope);
            let fits = if screen.in_view {
                0 < calls && calls < *rows
            } else {
                calls >= *rows
            };
            assert!(
                fits,
                "{} draws {calls} calls of {scope} a frame, its list holds {rows} rows",
                measured.name
            );
        }
        println!("{}", measured.line());
        for cost in &measured.costs {
            let entry = places
                .entry(cost.place.clone())
                .or_insert_with(|| (cost.name.clone(), 0.0));
            entry.1 += cost.ms();
        }
    }
    let mut ranked: Vec<_> = places.into_iter().collect();
    ranked.sort_by(|a, b| b.1 .1.total_cmp(&a.1 .1));
    for (place, (name, ms)) in ranked.iter().take(10) {
        println!("TOP | {name} | {place} | {ms:.3} ms");
    }
}

#[test]
fn a_saved_profile_names_its_scopes_after_more_frames_than_the_view_keeps() {
    let mut profiler = Profiler::new(Box::new(MemProfileStore::default()));
    profiler.toggle();
    frame(&profiler, Duration::ZERO);
    for _ in 0..KEPT_FRAMES + MORE_FRAMES {
        frame(&profiler, Duration::from_micros(50));
    }
    profiler.new_frame();
    profiler.save();
    profiler.load();
    assert!(profiler.is_loaded(), "the file reads back");
    let costs = profiler.costs(profiler.frames());
    let hot = costs.iter().find(|cost| cost.name == "hot");
    assert!(
        hot.is_some_and(|cost| cost.calls >= KEPT_FRAMES),
        "the first frame, with the scope's name, is gone from the view; the file still names it: {costs:?}"
    );
}

#[test]
fn a_save_that_cannot_write_says_so() {
    let mut profiler = Profiler::new(Box::new(MemProfileStore::default()));
    profiler.toggle();
    frame(&profiler, Duration::from_micros(50));
    profiler.new_frame();
    let saved = profiler.save_to(Full);
    assert!(
        saved
            .as_ref()
            .is_err_and(|why| why.to_string().contains("disk full")),
        "the last buffer fails at the flush: {saved:?}"
    );
}

#[test]
fn the_ui_kit_pane_is_a_scope_of_the_profile() {
    let mut profiler = Profiler::new(Box::new(MemProfileStore::default()));
    profiler.toggle();
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, Window::setup)
        .with_size(egui::vec2(1040.0, 920.0))
        .build_ui_state(
            |ui, state: &mut UiKitState| {
                UiKit { state }.ui(ui);
            },
            UiKitState::new(),
        );
    for _ in 0..3 {
        profiler.new_frame();
        harness.step();
    }
    profiler.new_frame();
    let scopes: Vec<String> = profiler
        .costs(3)
        .into_iter()
        .map(|cost| cost.name)
        .collect();
    assert!(
        scopes.iter().any(|scope| scope == "UiKit::ui"),
        "the UI kit pane is one scope: {scopes:?}"
    );
}

#[test]
fn the_row_builders_of_the_sidebar_and_the_appearance_section_are_scopes() {
    let drawn = [
        (
            "Sidebar::item",
            scopes_of(|app| app.focus_pane(Pane::Sidebar), "scope-sidebar"),
        ),
        (
            "AppearanceSection::row",
            scopes_of(appearance, "scope-appearance"),
        ),
    ];
    for (scope, scopes) in drawn {
        assert!(
            scopes.iter().any(|seen| seen == scope),
            "{scope} is a scope of its screen: {scopes:?}"
        );
    }
}

#[test]
fn puffin_scopes_are_off_when_profiler_is_closed() {
    let prs = serde_json::from_str::<MyPrs>(WORLD).expect("a my-prs world");
    let mut harness = window(
        "profiler-scopes-off",
        Fixed::new(prs, TICKETS_WORLD, REVIEWS_WORLD),
        |_| {},
    );
    assert!(
        !puffin::are_scopes_on(),
        "scopes start off when profiler is closed"
    );

    harness.key_press(Key::F12);
    harness.run_steps(2);
    assert!(
        puffin::are_scopes_on(),
        "scopes turn on when profiler opens"
    );

    harness.key_press(Key::F12);
    harness.run_steps(2);
    assert!(
        !puffin::are_scopes_on(),
        "scopes turn off when profiler closes"
    );
}
