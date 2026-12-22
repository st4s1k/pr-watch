use super::fault::Known;
use super::group::Group;
use super::view::{Fill, View, Window};
use super::world::World;
use crate::common::fixed::{
    ACTIVITY_WORLD, ERRORS_LOG_WORLD, ERRORS_WORLD, EVENTS_WORLD, SCREEN_WORLD, SESSIONS_WORLD,
};
use crate::look;
use egui_kittest::kittest::Queryable;
use prw_answers::logs::LogName;
use prw_window::app::App;
use prw_window::pane::Pane;

fn bottom(name: &'static str, pane: Pane, path: &'static str, world: World) -> View {
    View::of(name, pane)
        .answering(path, world)
        .set_up(bottom_tall)
}

fn bottom_tall(app: &mut App) {
    look::middle_closed(app);
    app.frame.sizes.bottom = f32::MAX;
}

fn errors_opened(app: &mut App) {
    bottom_tall(app);
    look::errors_set_up(app);
}

fn errors_log_opened(app: &mut App) {
    bottom_tall(app);
    app.state.logs.picked = LogName::Errors;
}

fn screen_opened(window: &mut Window) {
    let row = window
        .get_all_by_label_contains("api #212 \u{b7} review")
        .next();
    row.expect("a session row").click();
    window.run_steps(6);
}

const KNOWN: &[Known] = &[];

pub fn group() -> Group {
    Group {
        name: "tools",
        views: vec![
            bottom(
                "sessions",
                Pane::Sessions,
                "/api/sessions",
                World::of(SESSIONS_WORLD, &["/rows"]),
            ),
            bottom(
                "session-screen",
                Pane::Sessions,
                "/api/sessions/screen",
                World::of(SCREEN_WORLD, &["/rows"]),
            )
            .then(screen_opened),
            View::of("terminal", Pane::Terminal)
                .fills(&[Fill::Full])
                .set_up(bottom_tall),
            bottom(
                "activity",
                Pane::Activity,
                "/api/activity",
                World::of(ACTIVITY_WORLD, &["/items"]),
            ),
            bottom(
                "errors",
                Pane::Errors,
                "/api/errors",
                World::of(ERRORS_WORLD, &["/errors"]),
            )
            .set_up(errors_opened),
            bottom(
                "logs-events",
                Pane::Logs,
                "/api/logs",
                World::of(EVENTS_WORLD, &["/lines"]),
            ),
            bottom(
                "logs-errors",
                Pane::Logs,
                "/api/logs/errors",
                World::of(ERRORS_LOG_WORLD, &["/lines"]),
            )
            .set_up(errors_log_opened),
        ],
        known: KNOWN,
    }
}

#[test]
fn full_views_keep_their_texts_apart() {
    group().check(Fill::Full);
}

#[test]
fn empty_views_keep_their_texts_apart() {
    group().check(Fill::Empty);
}

#[test]
fn long_views_keep_their_texts_apart() {
    group().check(Fill::Long);
}
