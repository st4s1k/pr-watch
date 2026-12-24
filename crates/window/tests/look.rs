use crate::common;

use common::fixed::*;
use common::windowed::{render_window, save_window, served, window_served};
use eframe::egui::os::OperatingSystem;
use eframe::egui::{Key, Modifiers};
use egui_kittest::{kittest::Queryable, Harness};
use image::{Rgba, RgbaImage};
use num_traits::ToPrimitive;
use prw_window::accounts::Access;
use prw_window::addrepo::AddRepo;
use prw_window::app::App;
use prw_window::autoreview::AutoReviewLine;
use prw_window::busyask::{BusyAsk, BusyQuestion, BusyWay};
use prw_window::draftbody::DraftBody;
use prw_window::folds::Folds;
use prw_window::icon::AppIcon;
use prw_window::myprs::{CardColour, Count, Cover, Fact, MyPrs, StoppedInfo};
use prw_window::pane::Pane;
use prw_window::panelsizes::PanelSizes;
use prw_window::prw::CardAction;
use prw_window::reviewask::ReviewAsk;

use prw_window::rowactions::Show;
use prw_window::search::{Scope, Search};
use prw_window::settings::Section;
use prw_window::startask::StartAsk;
use prw_window::updateline::{Show as UpdateShow, UpdateLine};
use prw_window::welcome::Welcome;
use std::path::{Path, PathBuf};

fn world() -> MyPrs {
    serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture")
}

fn render_world(data: MyPrs, select_first: bool, folder: &Path, file: &str) {
    let first = select_first
        .then(|| data.band.cards.first().map(|c| c.key.clone()))
        .flatten();
    render_window(window_served(data), first, &folder.join(file));
}

#[test]
fn frame_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    render_world(world(), true, Path::new(&folder), "frame.png");
}

#[test]
fn my_prs_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    render_world(world(), true, Path::new(&folder), "my-prs.png");
}

#[test]
fn my_prs_offline_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let mut offline = world();
    offline.cover = Some(Cover {
        line: "Can't reach github.com · VPN or network?".into(),
        sub: "checked again at the next check · last read 11:15 (4 min)".into(),
        retry: true,
        spin: false,
    });
    render_world(offline, false, Path::new(&folder), "my-prs-offline.png");
}

#[test]
fn my_prs_review_running_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let running = serde_json::from_str::<MyPrs>(include_str!("worlds/my-prs-review-running.json"))
        .expect("valid running-review world fixture");
    render_world(
        running,
        true,
        Path::new(&folder),
        "my-prs-review-running.png",
    );
}

#[test]
fn my_prs_story_folded_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let grouped = serde_json::from_str::<MyPrs>(include_str!("worlds/my-prs-story-folded.json"))
        .expect("valid grouped world fixture");
    render_world(grouped, true, Path::new(&folder), "my-prs-story-folded.png");
}

#[test]
fn claimed_card_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let claimed = serde_json::from_str::<MyPrs>(include_str!("worlds/my-prs-claimed.json"))
        .expect("valid claimed my-prs fixture");
    render_world(claimed, true, Path::new(&folder), "claimed-card.png");
}

#[test]
fn add_repo_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("look-add-repo.json");
    let _ = std::fs::remove_file(&layout);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(1600.0, 900.0))
            .with_render_cursor(false)
            .build_eframe(move |_cc| {
                let mut app = App::new(
                    layout,
                    Box::new(served(world(), TICKETS_WORLD, REVIEWS_WORLD)),
                );
                let mut dialog = AddRepo::new();
                dialog.filter = "api".into();
                app.state.add_repo = Some(dialog);
                app
            });
    harness.run_steps(3);
    let image = harness.render().expect("draw the window");
    std::fs::create_dir_all(&folder).unwrap();
    image.save(Path::new(&folder).join("add-repo.png")).unwrap();
}

#[test]
fn settings_github_picture() {
    pane_shot(
        "settings-github.png",
        Pane::Settings,
        access_checked,
        |_| {},
    );
}

#[test]
fn settings_jira_signed_out_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let layout =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("look-settings-jira-signed-out.json");
    let _ = std::fs::remove_file(&layout);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(1600.0, 900.0))
            .with_render_cursor(false)
            .build_eframe(move |_cc| {
                let mut app = App::new(
                    layout,
                    Box::new(served(world(), TICKETS_WORLD, REVIEWS_WORLD)),
                );
                app.focus_pane(Pane::Settings);
                app.state.settings.section = Section::Accounts;
                app
            });
    harness.run_steps(3);
    let image = harness.render().expect("draw the window");
    std::fs::create_dir_all(&folder).unwrap();
    image
        .save(Path::new(&folder).join("settings-jira-signed-out.png"))
        .unwrap();
}

fn tickets_picture(tickets: &'static str, picture: &str, opened: &'static [&str]) {
    tickets_shot(tickets, picture, move |app| open_tickets(app, opened));
}

fn tickets_shot(tickets: &'static str, picture: &str, set_up: impl FnOnce(&mut App) + 'static) {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let layout = crate::common::watching::fresh(&format!("look-{picture}.json"));
    let mut data = world();
    data.jira_signed_in = true;
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(1600.0, 900.0))
            .with_render_cursor(false)
            .build_eframe(move |_cc| {
                let mut app = App::new(layout, Box::new(served(data, tickets, REVIEWS_WORLD)));
                app.focus_pane(Pane::Tickets);
                set_up(&mut app);
                app
            });
    harness.run_steps(8);
    save_picture(&mut harness, Path::new(&folder), picture);
}
#[test]
fn my_tickets_picture() {
    tickets_picture(TICKETS_WORLD, "my-tickets.png", &["API-31", "API-32"]);
}

#[test]
fn my_tickets_waiting_picture() {
    tickets_picture(WAITING_WORLD, "my-tickets-waiting.png", &["API-31"]);
}

#[test]
fn my_tickets_started_picture() {
    tickets_picture(
        STARTED_WORLD,
        "my-tickets-started-no-pr.png",
        &["API-191", "API-180", "API-182"],
    );
}

#[test]
fn my_tickets_buttons_picture() {
    tickets_picture(ACTIONS_WORLD, "my-tickets-buttons.png", &["API-202"]);
}

#[test]
fn claim_row_picture() {
    tickets_picture(CLAIMED_WORLD, "claim-row.png", &[]);
}

#[test]
fn claim_ask_picture() {
    tickets_shot(CLAIMED_WORLD, "claim-ask.png", |app| {
        app.state.asking = Some(prw_window::ask::Ask::new(
            "Claim API-221 for PR Watch?",
            "ORD-734-orders has it, idle since 01:22.\nPR Watch looks after #206 and #207 again, and may rebase and push them. The session keeps running and is told.",
            "Claim",
            prw_window::prw::CardAction::Ticket {
                key: "API-221".into(),
                version: Some(prw_types::StateVersion::new(10)),
                press: prw_window::prw::TicketPress::Unclaim,
            },
        ));
    });
}

#[test]
fn ticket_start_picture() {
    tickets_shot(ACTIONS_WORLD, "ticket-start.png", |app| {
        let title = "Audit log for price changes";
        app.state.starting = Some(StartAsk::new(
            "API-201",
            title,
            Some(prw_types::StateVersion::new(10)),
            false,
        ));
    });
}

pub(crate) fn middle_closed(app: &mut App) {
    app.close_pane(Pane::List);
    app.close_pane(Pane::Detail);
}

pub(crate) fn recent_alone(app: &mut App) {
    for pane in [Pane::List, Pane::Detail, Pane::Logs, Pane::Sessions] {
        app.close_pane(pane);
    }
}

pub(crate) fn open_tickets(app: &mut App, keys: &[&str]) {
    for key in keys {
        app.state.folds.keep(&Folds::ticket(key), true);
    }
}

pub(crate) fn access_checked(app: &mut App) {
    app.state.settings.access = Some(Access {
        ok: true,
        message: "GitHub access is fine. 2 repos read.".into(),
        fields: std::collections::BTreeMap::new(),
        lines: Vec::new(),
    });
}

pub(crate) fn update_open(app: &mut App) {
    let line: UpdateLine =
        serde_json::from_str(UPDATE_WORLD).expect("valid update line world fixture");
    app.state.update.answer = Some(line);
    app.state.update.open();
}

fn pane_shot(
    picture: &str,
    pane: Pane,
    set_up: impl FnOnce(&mut App) + 'static,
    press: impl FnOnce(&mut Harness<'static, App>),
) {
    sized_shot(
        picture,
        pane,
        eframe::egui::vec2(1600.0, 900.0),
        set_up,
        press,
    );
}

fn sized_shot(
    picture: &str,
    pane: Pane,
    size: eframe::egui::Vec2,
    set_up: impl FnOnce(&mut App) + 'static,
    press: impl FnOnce(&mut Harness<'static, App>),
) {
    reviews_shot(picture, pane, size, REVIEWS_WORLD, set_up, press);
}

fn reviews_shot(
    picture: &str,
    pane: Pane,
    size: eframe::egui::Vec2,
    reviews: &'static str,
    set_up: impl FnOnce(&mut App) + 'static,
    press: impl FnOnce(&mut Harness<'static, App>),
) {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let mut harness = pane_window(picture, pane, size, reviews, set_up);
    press(&mut harness);
    harness.run_steps(6);
    save_picture(&mut harness, Path::new(&folder), picture);
}

pub(crate) fn pane_window_with(
    picture: &str,
    pane: Pane,
    size: eframe::egui::Vec2,
    feed: Fixed,
    set_up: impl FnOnce(&mut App) + 'static,
) -> Harness<'static, App> {
    pane_window_in(crate::common::setup, picture, pane, size, feed, set_up)
}

pub(crate) fn pane_window_in(
    setup: fn(&eframe::egui::Context),
    picture: &str,
    pane: Pane,
    size: eframe::egui::Vec2,
    feed: Fixed,
    set_up: impl FnOnce(&mut App) + 'static,
) -> Harness<'static, App> {
    prw_types::clock::fix("2026-11-23T14:46:00Z");
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let layout = crate::common::watching::fresh(&format!("look-{picture}.json"));
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, setup)
        .with_size(size)
        .with_render_cursor(false)
        .build_eframe(move |_cc| {
            let mut app = App::new(layout, Box::new(feed));
            app.focus_pane(pane);
            set_up(&mut app);
            app
        });
    harness.run_steps(8);
    harness
}

fn pane_window(
    picture: &str,
    pane: Pane,
    size: eframe::egui::Vec2,
    reviews: &'static str,
    set_up: impl FnOnce(&mut App) + 'static,
) -> Harness<'static, App> {
    pane_window_with(
        picture,
        pane,
        size,
        served(world(), TICKETS_WORLD, reviews),
        set_up,
    )
}

pub(crate) const TALL_SIZE: eframe::egui::Vec2 = eframe::egui::vec2(1600.0, 1200.0);

pub(crate) fn tall_bottom(
    set_up: impl FnOnce(&mut App) + 'static,
) -> impl FnOnce(&mut App) + 'static {
    |app| {
        app.frame.sizes.bottom = PanelSizes::bottom_limit(TALL_SIZE.y);
        set_up(app);
    }
}

pub(crate) fn errors_set_up(app: &mut App) {
    app.state.errors.resolved_open = true;
    app.state.errors.details.insert("e1".into());
}

#[test]
fn errors_window_reads_the_panel_and_holds_each_open_error() {
    let set_up = tall_bottom(errors_set_up);
    let harness = pane_window(
        "errors-rows.png",
        Pane::Errors,
        TALL_SIZE,
        REVIEWS_WORLD,
        set_up,
    );
    assert!(harness
        .query_by_label_contains("ended without an answer")
        .is_none());
    let window = harness.ctx.content_rect();
    for message in ["GitHub rejected the token", "A review could not start"] {
        let row = harness.get_by_label(message).rect();
        assert!(window.contains_rect(row), "{message} at {row:?}");
    }
}

fn errors_shot(
    picture: &str,
    set_up: impl FnOnce(&mut App) + 'static,
    press: impl FnOnce(&mut Harness<'static, App>),
) {
    sized_shot(picture, Pane::Errors, TALL_SIZE, tall_bottom(set_up), press);
}

#[test]
fn errors_picture() {
    errors_shot("errors.png", errors_set_up, |_| {});
}

#[test]
fn health_picture() {
    errors_shot(
        "health.png",
        |_| {},
        |harness| harness.get_by_label("Check again").click(),
    );
}

#[test]
fn activity_picture() {
    pane_shot("activity.png", Pane::Activity, |_| {}, |_| {});
}

#[test]
fn logs_picture() {
    sized_shot(
        "logs.png",
        Pane::Logs,
        eframe::egui::vec2(1600.0, 440.0),
        middle_closed,
        |harness| {
            let logs = &mut harness.state_mut().state.logs;
            logs.scroll.to = Some(60.0);
            logs.events.fresh = 3;
        },
    );
}

#[test]
fn reviews_picture() {
    sized_shot(
        "reviews.png",
        Pane::Reviews,
        eframe::egui::vec2(1600.0, 900.0),
        middle_closed,
        |_| {},
    );
}

#[test]
fn reviews_card_picture() {
    reviews_shot(
        "reviews-card.png",
        Pane::Reviews,
        eframe::egui::vec2(1600.0, 900.0),
        REVIEWS_CARDS_WORLD,
        |app| picked_in_detail(app, "api#209"),
        |_| {},
    );
}

#[test]
fn reviews_card_light_picture() {
    use prw_ui::themes::Scheme;
    reviews_shot(
        "reviews-card-light.png",
        Pane::Reviews,
        eframe::egui::vec2(1600.0, 900.0),
        REVIEWS_CARDS_WORLD,
        |app| picked_in_detail(app, "api#209"),
        |harness| {
            prw_ui::theme::install(&harness.ctx, Scheme::default_for(false).palette);
        },
    );
}

fn asking_shot(picture: &str, press: impl FnOnce(&mut Harness<'static, App>)) {
    let mut world: serde_json::Value =
        serde_json::from_str(REVIEWS_GO_WORLD).expect("a valid reviews go world");
    world["band"]["bands"][0]["rows"][0]["card"]["autoReview"] =
        serde_json::json!({"on": false, "words": "From the repo rule"});
    reviews_shot(
        picture,
        Pane::Reviews,
        eframe::egui::vec2(1100.0, 540.0),
        Box::leak(world.to_string().into_boxed_str()),
        |app| {
            picked_in_detail(app, "api#212");
            let number = prw_types::PrNumber::new(212);
            let go = CardAction::ReviewNow {
                key: "api#212".into(),
                repo: "api".into(),
                number,
                auto: false,
                ask: prw_types::AskFor::Full,
            };
            let title = "Cancel an order once its refund clears";
            app.state.review_ask = Some(ReviewAsk::new("api", number, title, go));
        },
        press,
    );
}

#[test]
fn review_ask_picture() {
    asking_shot("review-ask.png", |_| {});
}

#[test]
fn review_ask_light_picture() {
    use prw_ui::themes::Scheme;
    asking_shot("review-ask-light.png", |harness| {
        prw_ui::theme::install(&harness.ctx, Scheme::default_for(false).palette);
    });
}

#[test]
fn my_prs_detail_auto_review_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let mut switched = world();
    switched.band.cards[0].auto_review = Some(AutoReviewLine {
        on: true,
        words: "From the repo rule".into(),
    });
    render_world(
        switched,
        true,
        Path::new(&folder),
        "my-prs-detail-auto-review.png",
    );
}

pub(crate) fn picked_in_detail(app: &mut App, key: &str) {
    app.close_pane(Pane::List);
    app.state.reviews.pick(key);
    app.focus_pane(Pane::Detail);
}

#[test]
fn reviews_busy_picture() {
    let way = |title: &str, text: &str| {
        Some(BusyWay {
            title: title.into(),
            text: text.into(),
        })
    };
    let question = BusyQuestion {
        key: "api#212".into(),
        queue: "prs".into(),
        title: "All 2 PR-review workers are busy".into(),
        sub: "Start api #212 now?".into(),
        pause: way(
            "Pause web #81 and start it",
            "web #81 started by itself at 11:02. It keeps its work and goes on next, in its own session. Its lock stays on GitHub.",
        ),
        add: way(
            "Add another worker and start it",
            "3 reviews at the same time: more of your usage at once.",
        ),
        wait: way("Wait at the front", "It starts when a worker is free."),
        kept: None,
    };
    reviews_shot(
        "reviews-busy.png",
        Pane::Reviews,
        eframe::egui::vec2(1600.0, 900.0),
        REVIEWS_GO_WORLD,
        move |app| {
            picked_in_detail(app, "api#216");
            app.state.busy = Some(BusyAsk::new(question));
        },
        |_| {},
    );
}

#[test]
fn reviews_running_picture() {
    reviews_shot(
        "reviews-running.png",
        Pane::Reviews,
        eframe::egui::vec2(1600.0, 900.0),
        REVIEWS_CARDS_WORLD,
        |app| picked_in_detail(app, "web#81"),
        |_| {},
    );
}

#[test]
fn sessions_picture() {
    sized_shot(
        "sessions.png",
        Pane::Sessions,
        eframe::egui::vec2(1600.0, 640.0),
        middle_closed,
        |_| {},
    );
}

#[test]
fn sessions_stop_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let feed = served(world(), TICKETS_WORLD, REVIEWS_WORLD)
        .answering("/api/sessions", SESSIONS_STOP_WORLD);
    let mut harness = pane_window_with(
        "sessions-stop.png",
        Pane::Sessions,
        eframe::egui::vec2(1600.0, 640.0),
        feed,
        middle_closed,
    );
    harness.run_steps(6);
    save_picture(&mut harness, Path::new(&folder), "sessions-stop.png");
}

#[test]
fn review_queue_picture() {
    sized_shot(
        "review-queue.png",
        Pane::Queue,
        eframe::egui::vec2(1600.0, 640.0),
        middle_closed,
        |_| {},
    );
}

pub(crate) fn only_its_pane(app: &mut App) {
    for pane in [
        Pane::List,
        Pane::Detail,
        Pane::Recent,
        Pane::Logs,
        Pane::Sessions,
    ] {
        app.close_pane(pane);
    }
}

#[test]
fn usage_picture() {
    sized_shot(
        "usage.png",
        Pane::Usage,
        eframe::egui::vec2(1400.0, 1100.0),
        only_its_pane,
        |_| {},
    );
}

#[test]
fn logs_links_picture() {
    sized_shot(
        "logs-links-dark-1280.png",
        Pane::Logs,
        eframe::egui::vec2(1280.0, 900.0),
        middle_closed,
        |_| {},
    );
}

#[test]
fn usage_head_and_chart_pictures() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    sized_shot(
        "usage-head-dark-1280.png",
        Pane::Usage,
        eframe::egui::vec2(1280.0, 900.0),
        only_its_pane,
        |_| {},
    );
    prw_types::clock::fix("2026-11-23T14:46:00Z");
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("look-usage-head-light-1280.json");
    let _ = std::fs::remove_file(&layout);
    let light_palette = prw_ui::themes::Scheme::pick("spring", false).palette;
    let mut light = prw_ui::kit_harness::builder(light_palette, crate::common::setup)
        .with_size(eframe::egui::vec2(1280.0, 900.0))
        .with_render_cursor(false)
        .build_eframe(move |_cc| {
            let mut app = App::new(
                layout,
                Box::new(served(world(), TICKETS_WORLD, REVIEWS_WORLD)),
            );
            app.focus_pane(Pane::Usage);
            only_its_pane(&mut app);
            app
        });
    light.run_steps(8);
    save_picture(&mut light, Path::new(&folder), "usage-head-light-1280.png");
}

#[test]
fn usage_day_picture() {
    sized_shot(
        "usage-day.png",
        Pane::Usage,
        eframe::egui::vec2(1400.0, 1100.0),
        only_its_pane,
        |harness| {
            harness
                .get_by_role_and_label(eframe::egui::Role::ComboBox, "Chart view")
                .click();
            harness.run_steps(3);
            harness.get_by_label("Day").click();
            harness.run_steps(2);
            harness.event(eframe::egui::Event::PointerGone);
        },
    );
}

#[test]
fn session_screen_picture() {
    pane_shot(
        "session-screen.png",
        Pane::Sessions,
        middle_closed,
        |harness| {
            harness.get_by_label_contains("api #212 · review").click();
        },
    );
}

fn keys_window(name: &str) -> Harness<'static, App> {
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_file(&layout);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(1600.0, 900.0))
            .with_os(OperatingSystem::Mac)
            .with_render_cursor(false)
            .build_eframe(move |_cc| {
                let mut app = App::new(
                    layout,
                    Box::new(served(world(), TICKETS_WORLD, REVIEWS_WORLD)),
                );
                app.focus_pane(Pane::Settings);
                app.state.settings.section = Section::Shortcuts;
                app
            });
    harness.run_steps(3);
    harness
}

fn save_picture(harness: &mut Harness<'static, App>, folder: &Path, file: &str) {
    save_window(harness, &folder.join(file));
}

#[test]
fn settings_keys_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let mut harness = keys_window("look-settings-keys.json");
    save_picture(&mut harness, Path::new(&folder), "settings-keys.png");
}

#[test]
fn settings_keys_conflict_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let mut harness = keys_window("look-settings-keys-conflict.json");
    harness.get_by_label("Key of Next view or tool").click();
    harness.run_steps(2);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::K);
    harness.run_steps(3);
    save_picture(
        &mut harness,
        Path::new(&folder),
        "settings-keys-conflict.png",
    );
}

fn welcome_window(name: &str, rows: &str) -> Harness<'static, App> {
    welcome_window_at(name, rows, eframe::egui::vec2(1600.0, 900.0))
}

fn welcome_window_at(name: &str, rows: &str, size: eframe::egui::Vec2) -> Harness<'static, App> {
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_file(&layout);
    let rows: Welcome = serde_json::from_str(rows).expect("valid welcome world fixture");
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(size)
            .with_render_cursor(false)
            .build_eframe(move |_cc| {
                let mut app = App::new(
                    layout,
                    Box::new(served(world(), TICKETS_WORLD, REVIEWS_WORLD)),
                );
                app.state.welcome.set_answer(Some(rows));
                app.focus_pane(Pane::Welcome);
                app
            });
    harness.run_steps(3);
    harness
}

#[test]
fn welcome_all_missing_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let mut harness = welcome_window(
        "look-welcome-all-missing.json",
        include_str!("worlds/welcome-all-missing.json"),
    );
    save_picture(&mut harness, Path::new(&folder), "welcome-all-missing.png");
}

#[test]
fn settings_modal_picture() {
    sized_shot(
        "settings-modal.png",
        Pane::Settings,
        eframe::egui::vec2(1600.0, 900.0),
        |_| {},
        |_| {},
    );
}

#[test]
fn welcome_modal_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let mut harness = welcome_window(
        "look-welcome-modal.json",
        include_str!("worlds/welcome-all-missing.json"),
    );
    save_picture(&mut harness, Path::new(&folder), "welcome-modal.png");
}

#[test]
fn usage_modal_picture() {
    sized_shot(
        "usage-modal.png",
        Pane::Usage,
        eframe::egui::vec2(1600.0, 900.0),
        |_| {},
        |_| {},
    );
}

#[test]
fn welcome_jira_token_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let mut harness = welcome_window(
        "look-welcome-jira-token.json",
        include_str!("worlds/welcome-jira-token.json"),
    );
    save_picture(&mut harness, Path::new(&folder), "welcome-jira-token.png");
}

fn search_window(name: &str, data: MyPrs, query: &str) -> Harness<'static, App> {
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_file(&layout);
    let query = query.to_string();
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(1600.0, 900.0))
            .with_render_cursor(false)
            .build_eframe(move |_cc| {
                let mut app =
                    App::new(layout, Box::new(served(data, TICKETS_WORLD, REVIEWS_WORLD)));
                let mut search = Search::new(Scope::All);
                search.query = query;
                app.state.search = Some(search);
                app
            });
    harness.run_steps(5);
    harness
}

#[test]
fn search_actions_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let mut harness = search_window("look-search-actions.json", world(), "tab");
    save_picture(&mut harness, Path::new(&folder), "search-actions.png");
}

#[test]
fn search_mixed_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let mut data = world();
    data.jira_signed_in = true;
    data.band.cards[0].title = "Rotate the keys of the upload client".into();
    let mut harness = search_window("look-search-mixed.json", data, "keys");
    save_picture(&mut harness, Path::new(&folder), "search-mixed.png");
}

#[test]
fn icon_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let svg_rgba = AppIcon::render_rgba(AppIcon::SVG, 512).expect("render SVG at 512 px");
    let svg_img = RgbaImage::from_raw(512, 512, svg_rgba).expect("valid 512 px RGBA buffer");

    std::fs::create_dir_all(&folder).unwrap();
    svg_img.save(Path::new(&folder).join("icon.png")).unwrap();
}

#[test]
fn draft_diff_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let draft = serde_json::from_str::<DraftBody>(DRAFT_DIFF_WORLD)
        .expect("valid draft-diff world fixture");
    let mut open = std::collections::HashSet::new();
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(760.0, 420.0))
            .with_render_cursor(false)
            .build_ui(move |ui| {
                let fill = ui.visuals().panel_fill;
                ui.painter().rect_filled(ui.max_rect(), 0.0, fill);
                prw_window::draftbody::DraftBodyView::show(&draft, ui, &mut open);
            });
    harness.run_steps(6);
    let image = harness.render().expect("draw the draft");
    std::fs::create_dir_all(&folder).unwrap();
    image
        .save(Path::new(&folder).join("draft-diff.png"))
        .unwrap();
}

fn stages_picture(
    picture: &str,
    show: Show,
    press: impl FnOnce(&mut Harness<'static, App>) + 'static,
) {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let layout = crate::common::watching::fresh(&format!("look-{picture}.json"));
    let mut data = world();
    data.jira_signed_in = true;
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(1600.0, 900.0))
            .with_render_cursor(false)
            .build_eframe(move |_cc| {
                let mut app = App::new(
                    layout,
                    Box::new(served(data, STAGES_TICKETS_WORLD, REVIEWS_WORLD)),
                );
                app.focus_pane(Pane::Tickets);
                app.state.folds.keep(&Folds::ticket("API-212"), true);
                app.state.show = Some(show);
                app
            });
    harness.run_steps(8);
    press(&mut harness);
    harness.run_steps(4);
    save_picture(&mut harness, Path::new(&folder), picture);
}

#[test]
fn stages_story_picture() {
    stages_picture("stages-story.png", Show::Stages("API-212".into()), |_| {});
}

#[test]
fn stages_ticket_picture() {
    stages_picture("stages-ticket.png", Show::Stages("API-214".into()), |_| {});
}

#[test]
fn stages_pr_picture() {
    stages_picture("stages-pr.png", Show::Stages("API-214".into()), |harness| {
        harness.get_by_label("PR open").click();
        harness.run_steps(3);
        harness.get_by_label("api #195").click();
    });
}

#[test]
fn ticket_expand_picture() {
    stages_picture("ticket-expand.png", Show::Expand("API-212".into()), |_| {});
}

#[test]
fn my_tickets_stages_picture() {
    tickets_picture(STAGES_TICKETS_WORLD, "my-tickets-stages.png", &["API-212"]);
}

fn update_shot(picture: &str, size: eframe::egui::Vec2, line: UpdateLine) {
    pane_shot_over(picture, size, move |app| {
        app.state.update.answer = Some(line);
    });
}

fn pane_shot_over(
    picture: &str,
    size: eframe::egui::Vec2,
    set_up: impl FnOnce(&mut App) + 'static,
) {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let layout = crate::common::watching::fresh(&format!("look-{picture}.json"));
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(size)
            .with_render_cursor(false)
            .build_eframe(move |_cc| {
                let mut app = App::new(
                    layout,
                    Box::new(served(world(), TICKETS_WORLD, REVIEWS_WORLD)),
                );
                set_up(&mut app);
                app
            });
    harness.run_steps(8);
    save_picture(&mut harness, Path::new(&folder), picture);
}

#[test]
fn update_line_picture() {
    let line: UpdateLine =
        serde_json::from_str(UPDATE_WORLD).expect("valid update line world fixture");
    update_shot("update-line.png", eframe::egui::vec2(1600.0, 360.0), line);
}

#[test]
fn update_button_picture() {
    let base: UpdateLine =
        serde_json::from_str(UPDATE_WORLD).expect("valid update line world fixture");
    let line = UpdateLine {
        show: UpdateShow::Button,
        why: None,
        ..base
    };
    update_shot("update-button.png", eframe::egui::vec2(1600.0, 360.0), line);
}

#[test]
fn update_dialog_picture() {
    pane_shot_over(
        "update-dialog.png",
        eframe::egui::vec2(1600.0, 760.0),
        update_open,
    );
}

fn settings_section_shot(section: Section, height: f32) -> RgbaImage {
    let mut state = prw_window::settings::SettingsState::new();
    state.section = section;
    state.fields.answer = Some(std::sync::Arc::new(
        serde_json::from_str(include_str!("worlds/settings-fields.json")).unwrap(),
    ));
    state.accounts = serde_json::from_str(include_str!("worlds/settings.json")).ok();
    let mut folds = Folds::default();
    folds.keep(
        &Folds::advanced(section.table_key().unwrap_or_default()),
        true,
    );
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(1000.0, height))
            .with_render_cursor(false)
            .build_ui_state(
                |ui, (state, folds): &mut (prw_window::settings::SettingsState, Folds)| {
                    prw_window::settings::Settings {
                        state,
                        folds,
                        tabs: prw_window::keys::TabNames::default(),
                        chat_tabs: prw_window::framelayout::ChatTabSide::Top,
                    }
                    .ui(ui);
                },
                (state, folds),
            );
    harness.run_steps(6);
    harness.render().expect("draw Settings")
}

#[test]
fn settings_all_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let columns: [&[(Section, f32)]; 2] = [
        &[
            (Section::General, 800.0),
            (Section::Accounts, 800.0),
            (Section::MyPrs, 600.0),
        ],
        &[(Section::Reviews, 1200.0), (Section::Tickets, 600.0)],
    ];
    let tall = columns
        .iter()
        .map(|column| {
            column
                .iter()
                .map(|(_, height)| height.to_u32().unwrap_or_default())
                .sum::<u32>()
        })
        .max()
        .unwrap_or(0);
    let mut sheet = RgbaImage::from_pixel(2000, tall, Rgba([0x14, 0x16, 0x1a, 0xff]));
    for (at, column) in columns.iter().enumerate() {
        let mut y = 0;
        let left = i64::try_from(at).unwrap_or(i64::MAX) * 1000;
        for (section, height) in *column {
            let shot = settings_section_shot(*section, *height);
            image::imageops::overlay(&mut sheet, &shot, left, i64::from(y));
            y += height.to_u32().unwrap_or_default();
        }
    }
    std::fs::create_dir_all(&folder).unwrap();
    sheet
        .save(Path::new(&folder).join("settings-all.png"))
        .unwrap();
}

#[test]
fn merged_list_picture() {
    merged_shot(
        "merged-list.png",
        |harness| {
            harness.get_by_label("Use the live price").hover();
        },
        |_| {},
    );
}

#[test]
fn merged_hover_picture() {
    merged_shot(
        "merged-hover.png",
        |harness| {
            harness.get_by_label("Keep the cart across sign-in").hover();
        },
        |_| {},
    );
}

#[test]
fn merged_delete_picture() {
    merged_shot(
        "merged-delete.png",
        |harness| {
            harness
                .get_by_role_and_label(eframe::egui::Role::Link, "Delete merged branches\u{2026}")
                .click();
        },
        |_| {},
    );
}

#[test]
fn merged_mine_picture() {
    pane_shot(
        "merged-mine.png",
        Pane::List,
        |app| {
            app.close_pane(Pane::Detail);
            app.close_pane(Pane::Recent);
            app.close_pane(Pane::Logs);
            app.close_pane(Pane::Sessions);
        },
        |_| {},
    );
}

pub(crate) fn merged_open(app: &mut App) {
    only_its_pane(app);
    for band in ["me", "reviewing", "queued", "author", "done", "skipped"] {
        app.state.folds.keep(&Folds::band(band), false);
    }
    app.state.folds.keep(&Folds::merged("prs"), true);
}

fn merged_shot(
    picture: &str,
    press: impl FnOnce(&mut Harness<'static, App>),
    set_up: impl FnOnce(&mut App) + 'static,
) {
    pane_shot(
        picture,
        Pane::Reviews,
        move |app| {
            merged_open(app);
            set_up(app);
        },
        press,
    );
}

#[test]
fn recent_picture() {
    sized_shot(
        "recent.png",
        Pane::Recent,
        eframe::egui::vec2(1400.0, 560.0),
        recent_alone,
        |_| {},
    );
}

fn settings_tools_shot(section: Section, height: f32, advanced: bool, undo: bool) -> RgbaImage {
    let mut state = prw_window::settings::SettingsState::new();
    state.section = section;
    state.fields.answer = Some(std::sync::Arc::new(
        serde_json::from_str(include_str!("worlds/settings-fields.json")).unwrap(),
    ));
    state.accounts = serde_json::from_str(include_str!("worlds/settings.json")).ok();
    let tools = &mut state.tools;
    tools.repos.feed.answer = Some(std::sync::Arc::new(
        serde_json::from_str(include_str!("worlds/settings-repos.json")).expect("a tool world"),
    ));
    tools.claude.feed.answer = Some(std::sync::Arc::new(
        serde_json::from_str(include_str!("worlds/settings-claude.json")).expect("a tool world"),
    ));
    tools.statuses.feed.answer = Some(std::sync::Arc::new(
        serde_json::from_str::<prw_window::statuses::StatusesAnswer>(include_str!(
            "worlds/settings-statuses.json"
        ))
        .unwrap(),
    ));
    if undo {
        tools.undo.open = true;
        tools.undo.feed.answer = Some(std::sync::Arc::new(
            serde_json::from_str(include_str!("worlds/settings-undo.json")).expect("an undo world"),
        ));
    }
    let mut folds = Folds::default();
    folds.keep(
        &Folds::advanced(section.table_key().unwrap_or_default()),
        advanced,
    );
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(1000.0, height))
            .with_render_cursor(false)
            .build_ui_state(
                |ui, (state, folds): &mut (prw_window::settings::SettingsState, Folds)| {
                    prw_window::settings::Settings {
                        state,
                        folds,
                        tabs: prw_window::keys::TabNames::default(),
                        chat_tabs: prw_window::framelayout::ChatTabSide::Top,
                    }
                    .ui(ui);
                },
                (state, folds),
            );
    harness.run_steps(6);
    harness.render().expect("draw Settings")
}

#[test]
fn settings_tools_pictures() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    std::fs::create_dir_all(&folder).unwrap();
    for (name, section, height, advanced, undo) in [
        (
            "settings-repos.png",
            Section::ReposRules,
            2400.0,
            true,
            false,
        ),
        ("settings-claude.png", Section::Claude, 1500.0, true, false),
        ("settings-undo.png", Section::General, 700.0, false, true),
    ] {
        settings_tools_shot(section, height, advanced, undo)
            .save(Path::new(&folder).join(name))
            .unwrap();
    }
}

pub(crate) fn asks_open(app: &mut App) {
    open_tickets(app, &["API-301", "API-303"]);
    app.state
        .folds
        .keep(&Folds::draft("API-301", "jira-comment-API-301.md"), true);
}

fn asks_picture(picture: &str, press: impl FnOnce(&mut Harness<'static, App>) + 'static) {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let layout = crate::common::watching::fresh(&format!("look-{picture}.json"));
    let mut data = world();
    data.jira_signed_in = true;
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(1600.0, 1500.0))
            .with_render_cursor(false)
            .build_eframe(move |_cc| {
                let mut prw = served(data, ASKS_WORLD, REVIEWS_WORLD);
                prw.needed = Some(NEEDED_WORLD);
                let mut app = App::new(layout, Box::new(prw));
                app.focus_pane(Pane::Tickets);
                asks_open(&mut app);
                app
            });
    harness.run_steps(8);
    press(&mut harness);
    harness.run_steps(4);
    save_picture(&mut harness, Path::new(&folder), picture);
}

#[test]
fn my_tickets_asks_picture() {
    asks_picture("my-tickets-asks.png", |_| {});
}

#[test]
fn reviews_stages_picture() {
    reviews_shot(
        "reviews-stages.png",
        Pane::Reviews,
        eframe::egui::vec2(1600.0, 900.0),
        REVIEWS_CARDS_WORLD,
        middle_closed,
        |harness| {
            harness
                .query_all_by_label("Stages")
                .next()
                .expect("a row has Stages")
                .click();
        },
    );
}

#[test]
fn reviews_did_picture() {
    reviews_shot(
        "reviews-did.png",
        Pane::Reviews,
        eframe::egui::vec2(1600.0, 900.0),
        REVIEWS_CARDS_WORLD,
        |app| picked_in_detail(app, "api#209"),
        |harness| {
            harness.get_by_label("What it did").click();
            harness.run_steps(6);
            harness.get_by_label("Code").click();
        },
    );
}

#[test]
fn review_queue_raise_picture() {
    sized_shot(
        "review-queue-raise.png",
        Pane::Queue,
        eframe::egui::vec2(1600.0, 640.0),
        middle_closed,
        |harness| {
            harness.get_by_label("PR reviews: one more worker").click();
        },
    );
}

#[test]
fn settings_uninstall_picture() {
    sized_shot(
        "settings-uninstall.png",
        Pane::Settings,
        eframe::egui::vec2(1600.0, 700.0),
        middle_closed,
        |harness| {
            harness.get_by_label("Uninstall PR Watch").click();
        },
    );
}

#[test]
fn sessions_under_tickets_picture() {
    tickets_shot(TICKETS_WORLD, "sessions-under-tickets.png", |app| {
        app.focus_pane(Pane::Sessions);
    });
}

#[test]
fn myprs_stopped_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let folder = Path::new(&folder);
    let stopped_world = || {
        let mut prs = world();
        let card = &mut prs.band.cards[0];
        card.colour = CardColour::Amber;
        card.word = "Stopped by you".into();
        card.icon = None;
        card.tip = None;
        card.fact = Some(Fact {
            text: "left at Fixing · 2 findings open".into(),
            ..Fact::default()
        });
        card.go = None;
        card.auto.auto_fix = true;
        card.stopped = Some(StoppedInfo {
            left: "Fixing".into(),
            stays: "Its staged and unsaved files stay in your checkout.".into(),
        });
        prs.band.counts = vec![Count {
            count: 1,
            word: "stopped".into(),
            strong: false,
        }];
        prs
    };
    let selected = stopped_world().band.cards[0].key.clone();
    render_world(stopped_world(), true, folder, "myprs-stopped.png");

    let key_narrow = selected.clone();
    let feed_narrow = served(stopped_world(), TICKETS_WORLD, REVIEWS_WORLD);
    let mut narrow = pane_window_with(
        "myprs-stopped-narrow.png",
        Pane::Detail,
        eframe::egui::vec2(520.0, 900.0),
        feed_narrow,
        move |app| {
            app.state.selected = Some(key_narrow);
            app.close_pane(Pane::List);
            app.close_pane(Pane::Sessions);
        },
    );
    narrow.run_steps(4);
    save_picture(&mut narrow, folder, "myprs-stopped-narrow.png");

    let (feed_refused, held) = served(stopped_world(), TICKETS_WORLD, REVIEWS_WORLD).holding();
    let mut refused = pane_window_with(
        "myprs-stopped-refused.png",
        Pane::Detail,
        eframe::egui::vec2(1600.0, 900.0),
        feed_refused,
        move |app| {
            app.state.selected = Some(selected);
        },
    );
    refused
        .get_by_role_and_label(eframe::egui::Role::Link, "Resume")
        .click();
    refused.run_steps(2);
    if let Some(reply) = held.lock().unwrap().pop() {
        let _ = reply.send(Err(
            "Cannot resume: a teammate claimed this PR, Sam Reed.".into()
        ));
    }
    refused.run_steps(4);
    save_picture(&mut refused, folder, "myprs-stopped-refused.png");
}

#[test]
fn chat_box_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let render_box = |name: &str, text: &str, press: &str| {
        let (prw, _) = common::watching::Watching::new();
        let mut harness =
            common::watching::window_sized(name, prw, eframe::egui::vec2(720.0, 560.0));
        harness.state_mut().close_pane(Pane::List);
        harness.state_mut().close_pane(Pane::Detail);
        harness
            .state_mut()
            .open_chat(prw_window::chatstate::ChatUse::clean());
        harness.run_steps(10);
        if !text.is_empty() {
            harness.get_by_label("Message").click();
            harness.run_steps(2);
            harness.event(eframe::egui::Event::Paste(text.into()));
            harness.run_steps(4);
        }
        if !press.is_empty() {
            harness.get_by_label(press).click();
            harness.run_steps(4);
        }
        harness.render().expect("draw chat box")
    };
    let empty = render_box("look-chat-box-empty.json", "", "");
    let lines = render_box(
        "look-chat-box-lines.json",
        "First line of the message\nSecond line\nThird line",
        "",
    );
    let menu = render_box("look-chat-box-model.json", "", "Opus \u{b7} medium");
    let width = empty.width() + lines.width() + menu.width();
    let height = empty.height().max(lines.height()).max(menu.height());
    let mut all = RgbaImage::new(width, height);
    let mut left = 0;
    for frame in [&empty, &lines, &menu] {
        for (x, y, px) in frame.enumerate_pixels() {
            all.put_pixel(left + x, y, *px);
        }
        left += frame.width();
    }
    std::fs::create_dir_all(&folder).unwrap();
    all.save(Path::new(&folder).join("chat-box.png")).unwrap();
}

#[test]
fn reviews_card_merge_after_picture() {
    let mut world: serde_json::Value =
        serde_json::from_str(REVIEWS_CARDS_WORLD).expect("a valid reviews cards world");
    world["band"]["bands"][0]["rows"][0]["card"]["mergeAfter"] = serde_json::json!({
        "lead": "Merge after ", "key": "API-8006", "url": "https://jira.example/browse/API-8006",
        "rest": " · Testing", "text": "Merge after API-8006 · Testing", "hover": ""
    });
    reviews_shot(
        "reviews-card-merge-after.png",
        Pane::Reviews,
        eframe::egui::vec2(1600.0, 900.0),
        Box::leak(world.to_string().into_boxed_str()),
        |app| picked_in_detail(app, "api#212"),
        |_| {},
    );
}

#[test]
fn appearance_read_failure_says_so_plainly_and_retries() {
    use egui_kittest::kittest::NodeT;
    use prw_window::appearance::Appearance;
    use prw_window::prw::Prw;
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::{self, Receiver};
    use std::sync::{Arc, Mutex};

    enum Reply {
        Disconnect,
        Answer(Result<Appearance, String>),
        Hold(Receiver<Result<Appearance, String>>),
    }

    struct LookPrw {
        calls: Arc<AtomicUsize>,
        replies: Arc<Mutex<VecDeque<Reply>>>,
    }

    impl Prw for LookPrw {
        fn reviews(&self) -> Receiver<Result<prw_window::reviews::Reviews, String>> {
            mpsc::channel().1
        }
        fn sessions(
            &self,
            _page: usize,
        ) -> Receiver<Result<prw_window::sessions::SessionsAnswer, String>> {
            mpsc::channel().1
        }
        fn session_screen(
            &self,
            _id: String,
            _since: String,
        ) -> Receiver<Result<prw_window::sessions::Screen, String>> {
            mpsc::channel().1
        }
        fn activity(
            &self,
            _ask: prw_window::activity::ActivityAsk,
        ) -> Receiver<Result<prw_window::activity::ActivityAnswer, String>> {
            mpsc::channel().1
        }
        fn logs(
            &self,
            _ask: prw_window::logs::LogsAsk,
        ) -> Receiver<Result<prw_window::logs::LogsAnswer, String>> {
            mpsc::channel().1
        }
        fn tickets(
            &self,
            _read: prw_window::tickets::TicketsRead,
        ) -> Receiver<Result<prw_window::tickets::Tickets, String>> {
            mpsc::channel().1
        }
        fn welcome(&self) -> Receiver<Result<Welcome, String>> {
            mpsc::channel().1
        }
        fn my_prs(&self) -> Receiver<Result<MyPrs, String>> {
            mpsc::channel().1
        }
        fn look(&self) -> Receiver<Result<Appearance, String>> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let next = self.replies.lock().unwrap().pop_front();
            match next {
                Some(Reply::Disconnect) | None => mpsc::channel().1,
                Some(Reply::Answer(ans)) => {
                    let (tx, rx) = mpsc::channel();
                    let _ = tx.send(ans);
                    rx
                }
                Some(Reply::Hold(rx)) => rx,
            }
        }
        fn accounts(&self) -> Receiver<Result<prw_window::accounts::Accounts, String>> {
            let (tx, rx) = mpsc::channel();
            let _ = tx.send(Ok(prw_window::accounts::Accounts::default()));
            rx
        }
    }

    let (hold_tx, hold_rx) = mpsc::channel();
    let calls = Arc::new(AtomicUsize::new(0));
    let replies = Arc::new(Mutex::new(VecDeque::from([
        Reply::Disconnect,
        Reply::Answer(Err("boom".into())),
        Reply::Hold(hold_rx),
    ])));
    let prw = LookPrw {
        calls: Arc::clone(&calls),
        replies: Arc::clone(&replies),
    };
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("look-read-retry.json");
    let _ = std::fs::remove_file(&layout);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(1280.0, 800.0))
            .build_eframe(|_cc| App::new(layout, Box::new(prw)));
    harness.state_mut().state.settings.section = Section::General;
    harness.state_mut().focus_pane(Pane::Settings);
    harness.run_steps(6);

    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(harness
        .query_by_label("Could not read your appearance settings")
        .is_some());
    assert!(harness
        .query_all_by_label_contains("ended without an answer")
        .all(|node| {
            let text = node.accesskit_node().value().unwrap_or_default();
            !text.contains("look") && !text.contains("appearance")
        }));
    assert!(harness.query_by_label_contains("the look").is_none());
    assert!(harness.query_by_label("Try again").is_some());

    harness.get_by_label("Try again").click();
    harness.run_steps(4);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert!(harness
        .query_by_label("Could not read your appearance settings")
        .is_some());
    assert!(harness.query_by_label_contains("boom").is_none());

    harness.get_by_label("Try again").click();
    harness.run_steps(2);
    assert_eq!(calls.load(Ordering::SeqCst), 3);
    assert!(
        harness
            .query_by_label("Could not read your appearance settings")
            .is_none(),
        "line gone while retry is in flight"
    );
    assert!(harness.query_by_label("Try again").is_none());

    let _ = hold_tx.send(Ok(Appearance::default()));
    harness.run_steps(4);
    assert_eq!(calls.load(Ordering::SeqCst), 3);
    assert!(harness
        .query_by_label("Could not read your appearance settings")
        .is_none());
    assert!(harness.query_all_by_label("Dark theme").next().is_some());
}

#[cfg(feature = "dev")]
mod developer {
    use super::*;
    use prw_window::uikit::{UiKit, UiKitState};

    fn ui_kit_shot(part_id: &'static str) -> RgbaImage {
        let mut state = UiKitState::new();
        state.select(part_id);
        let mut harness =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
                .with_size(eframe::egui::vec2(1040.0, 920.0))
                .with_render_cursor(false)
                .build_ui_state(
                    |ui, state: &mut UiKitState| {
                        UiKit { state }.ui(ui);
                    },
                    state,
                );
        harness.run();
        harness.render().expect("draw the UI kit pane")
    }

    #[test]
    fn ui_kit_picture() {
        let Some(folder) = std::env::var_os("PRW_PICTURES") else {
            return;
        };
        let shots: Vec<RgbaImage> = ["plain-button", "table-parts", "dropdown", "step-bar"]
            .into_iter()
            .map(ui_kit_shot)
            .collect();
        let width = shots.iter().map(RgbaImage::width).max().unwrap_or(0);
        let total_height: u32 = shots.iter().map(RgbaImage::height).sum();
        let mut stacked = RgbaImage::new(width, total_height);
        let mut y = 0;
        for shot in &shots {
            for (sx, sy, px) in shot.enumerate_pixels() {
                stacked.put_pixel(sx, y + sy, *px);
            }
            y += shot.height();
        }
        std::fs::create_dir_all(&folder).unwrap();
        stacked.save(Path::new(&folder).join("ui-kit.png")).unwrap();
    }
}

#[test]
fn welcome_many_rows_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let mut harness = welcome_window_at(
        "look-welcome-many-rows.json",
        include_str!("worlds/welcome-many-rows.json"),
        eframe::egui::vec2(640.0, 520.0),
    );
    harness.run_steps(4);
    save_picture(&mut harness, Path::new(&folder), "welcome-many-rows.png");
}

fn settings_bar_shot(picture: &str) {
    sized_shot(
        picture,
        Pane::Settings,
        eframe::egui::vec2(1600.0, 700.0),
        move |app| {
            app.state.settings.section = Section::General;
        },
        |harness| {
            let modal = harness.state().pane_rect(Pane::Settings).unwrap();
            harness.hover_at(eframe::egui::pos2(modal.right() - 18.0, modal.center().y));
            harness.run_steps(6);
        },
    );
}

#[test]
fn settings_scroll_bar_hover_picture() {
    settings_bar_shot("settings-scroll-bar-dark.png");
}

#[test]
fn settings_scroll_bar_hover_light_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    prw_types::clock::fix("2026-11-23T14:46:00Z");
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("look-settings-bar-light.json");
    let _ = std::fs::remove_file(&layout);
    let light_palette = prw_ui::themes::Scheme::pick("spring", false).palette;
    let mut light = prw_ui::kit_harness::builder(light_palette, crate::common::setup)
        .with_size(eframe::egui::vec2(1600.0, 700.0))
        .with_render_cursor(false)
        .build_eframe(move |_cc| {
            let mut app = App::new(
                layout,
                Box::new(served(world(), TICKETS_WORLD, REVIEWS_WORLD)),
            );
            app.focus_pane(Pane::Settings);
            app.state.settings.section = Section::General;
            app
        });
    light.run_steps(8);
    let modal = light.state().pane_rect(Pane::Settings).unwrap();
    light.hover_at(eframe::egui::pos2(modal.right() - 18.0, modal.center().y));
    light.run_steps(12);
    save_picture(
        &mut light,
        Path::new(&folder),
        "settings-scroll-bar-light.png",
    );
}
