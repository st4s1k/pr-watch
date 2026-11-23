#![allow(clippy::disallowed_methods)]
// The window's pictures, drawn headless by egui_kittest. With `PRW_PICTURES=<folder>` it writes `frame.png` (the
// default layout, three panes docked, one split and one tabbed), `ui-kit.png` (Plain button, Table parts and
// Step bar in their five states), `icon.png` (the 512 px SVG icon beside today's app/Icon.swift icon),
// `my-prs.png` (My PRs rows from a test world) and `my-prs-offline.png` (the offline cover over the list) and
// `my-prs-review-running.png` (an opened card whose review runs: the bar, nine steps, Pause and Stop) and
// `my-prs-story-folded.png` (the band grouped by ticket: an open story with its subtasks, a closed ticket, a plain
// card and No ticket), `add-repo.png` (the Add repo dialog over the window, filtered to "api"),
// `settings-github.png` (Settings › GitHub), `settings-jira-signed-out.png` (Settings › Jira while signed out),
// `settings-keys.png` (Settings › Keys with one key changed), `settings-keys-conflict.png` (the question a key that
// another action holds asks), `welcome-all-missing.png` (the Welcome tab with every row), `welcome-jira-token.png`
// (the Welcome tab with the Jira row only), `search-actions.png` (the search popup over the window, on "tab") and
// `search-mixed.png` (the popup with Jira signed in, on a word that finds a setting, a PR and tickets) and
// `my-tickets.png` (the My tickets pane from a test world, its first story opened), `my-tickets-waiting.png` (the
// band of rows that wait for you) and `my-tickets-started-no-pr.png` (a started ticket opened to its five steps, its
// plan and Stop, and a started story with the bar of its worked subtask above its subtasks), `my-tickets-buttons.png`
// (a row of every button weight, one card open at its foot) and `ticket-start.png` (Start's dialog over the pane),
// `errors.png` (the Errors tab: Health all green, two open errors, the resolved ones and a row's details) and `health.png`
// (the same tab after Check again: one check turned red, lit, with its fix), `activity.png` (the Activity tab on its
// first page), `logs.png` (the Logs pane on Events, two days, with "3 new" over them), `sessions.png` (the Sessions pane
// with a row of each kind), `session-screen.png` (a live session's screen open in its dialog) and `reviews.png` (the PR
// reviews pane with a band of each kind), `reviews-card.png` (an opened Author's turn card, a Ready card with Approve) and
// `claim-row.png` (My tickets rows of a claim: by a session that is idle, by one that works, by a terminal),
// `reviews-running.png` (a running review opened, with its nine steps) and `reviews-busy.png` (PR reviews with the question
// every busy worker asks, over a queued card's line) and `review-queue.png` (the Review queue: a review that runs, one a
// Pause holds, two PRs that wait and one of yours) and `usage.png` (Usage: the lines, the sessions, the week chart and the
// limits), `usage-day.png` (the same pane on the day view) and `draft-diff.png` (a New ticket edit's body as a diff).
// `update-line.png`, `update-button.png` and `update-dialog.png` (the top bar's update line and button, and the dialog a press
// opens).
// Without it nothing is drawn, so a plain test run opens no GPU and writes nothing.
// Dark only: Spring Night is the one theme until Part 23 adds light palettes.
mod common;

use common::fixed::*;
use eframe::egui::os::OperatingSystem;
use eframe::egui::{Key, Modifiers};
use egui_kittest::{kittest::Queryable, Harness};
use image::{Rgba, RgbaImage};
use prw_window::accounts::{Access, Accounts};
use prw_window::addrepo::AddRepo;
use prw_window::app::App;
use prw_window::busyask::{BusyAsk, BusyQuestion, BusyWay};
use prw_window::draftbody::DraftBody;
use prw_window::folds::Folds;
use prw_window::icon::AppIcon;
use prw_window::myprs::{Cover, MyPrs};
use prw_window::pane::Pane;

use prw_window::rowactions::Show;
use prw_window::search::{Scope, Search};
use prw_window::settings::Section;
use prw_window::startask::StartAsk;
use prw_window::uikit::{UiKit, UiKitState};
use prw_window::updateline::{Show as UpdateShow, UpdateLine};
use prw_window::welcome::Welcome;
use prw_window::window::Window;
use std::path::{Path, PathBuf};

fn world() -> MyPrs {
    MyPrs::parse(WORLD).expect("valid my-prs world fixture")
}

fn render_window(name: &str, data: MyPrs, select_first: bool, folder: &Path, file: &str) {
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_file(&layout);
    let first = select_first
        .then(|| data.band.cards.first().map(|c| c.key.clone()))
        .flatten();
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1600.0, 900.0))
        .with_context_setup(Window::setup)
        .with_render_cursor(false)
        .build_eframe(move |_cc| {
            let mut app = App::new(
                layout,
                Box::new(Fixed::new(data, TICKETS_WORLD, REVIEWS_WORLD)),
            );
            app.state.selected = first;
            app
        });
    harness.run_steps(3);
    let image = harness.render().expect("draw the window");
    std::fs::create_dir_all(folder).unwrap();
    image.save(folder.join(file)).unwrap();
}

#[test]
fn frame_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    render_window(
        "look-frame.json",
        world(),
        true,
        Path::new(&folder),
        "frame.png",
    );
}

#[test]
fn my_prs_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    render_window(
        "look-my-prs.json",
        world(),
        true,
        Path::new(&folder),
        "my-prs.png",
    );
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
    render_window(
        "look-my-prs-offline.json",
        offline,
        false,
        Path::new(&folder),
        "my-prs-offline.png",
    );
}

#[test]
fn my_prs_review_running_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let running = MyPrs::parse(include_str!("worlds/my-prs-review-running.json"))
        .expect("valid running-review world fixture");
    render_window(
        "look-my-prs-review-running.json",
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
    let grouped = MyPrs::parse(include_str!("worlds/my-prs-story-folded.json"))
        .expect("valid grouped world fixture");
    render_window(
        "look-my-prs-story-folded.json",
        grouped,
        true,
        Path::new(&folder),
        "my-prs-story-folded.png",
    );
}

#[test]
fn add_repo_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("look-add-repo.json");
    let _ = std::fs::remove_file(&layout);
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1600.0, 900.0))
        .with_context_setup(Window::setup)
        .with_render_cursor(false)
        .build_eframe(move |_cc| {
            let mut app = App::new(
                layout,
                Box::new(Fixed::new(world(), TICKETS_WORLD, REVIEWS_WORLD)),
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
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("look-settings-github.json");
    let _ = std::fs::remove_file(&layout);
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1600.0, 900.0))
        .with_context_setup(Window::setup)
        .with_render_cursor(false)
        .build_eframe(move |_cc| {
            let mut app = App::new(
                layout,
                Box::new(Fixed::new(world(), TICKETS_WORLD, REVIEWS_WORLD)),
            );
            app.focus_pane(Pane::Settings);
            app.state.settings.access = Some(Access {
                ok: true,
                message: "GitHub access is fine. gh is logged in as me, and 2 repos read.".into(),
                fields: Default::default(),
                lines: Vec::new(),
            });
            app
        });
    harness.run_steps(3);
    let image = harness.render().expect("draw the window");
    std::fs::create_dir_all(&folder).unwrap();
    image
        .save(Path::new(&folder).join("settings-github.png"))
        .unwrap();
}

#[test]
fn settings_jira_signed_out_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let layout =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("look-settings-jira-signed-out.json");
    let _ = std::fs::remove_file(&layout);
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1600.0, 900.0))
        .with_context_setup(Window::setup)
        .with_render_cursor(false)
        .build_eframe(move |_cc| {
            let mut app = App::new(
                layout,
                Box::new(Fixed::new(world(), TICKETS_WORLD, REVIEWS_WORLD)),
            );
            app.focus_pane(Pane::Settings);
            app.state.settings.section = Section::Jira;
            app
        });
    harness.run_steps(3);
    let image = harness.render().expect("draw the window");
    std::fs::create_dir_all(&folder).unwrap();
    image
        .save(Path::new(&folder).join("settings-jira-signed-out.png"))
        .unwrap();
}

/// The My tickets pane drawn from `tickets` (a world file), with the rows of `opened` open, saved as `picture`.
fn tickets_picture(tickets: &'static str, picture: &str, opened: &'static [&str]) {
    tickets_shot(tickets, picture, move |app| {
        for key in opened {
            app.state.folds.keep(&Folds::ticket(key), true);
        }
    });
}

/// The same pane, set up by `set_up` before its first frame.
fn tickets_shot(tickets: &'static str, picture: &str, set_up: impl FnOnce(&mut App) + 'static) {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("look-{picture}.json"));
    let _ = std::fs::remove_file(&layout);
    let mut data = world();
    data.jira_signed_in = true;
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1600.0, 900.0))
        .with_context_setup(Window::setup)
        .with_render_cursor(false)
        .build_eframe(move |_cc| {
            let mut app = App::new(layout, Box::new(Fixed::new(data, tickets, REVIEWS_WORLD)));
            app.focus_pane(Pane::Tickets);
            set_up(&mut app);
            app
        });
    harness.run_steps(8);
    save_picture(&mut harness, Path::new(&folder), picture);
}
#[test]
fn my_tickets_picture() {
    tickets_picture(TICKETS_WORLD, "my-tickets.png", &["API-31"]);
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
fn ticket_start_picture() {
    tickets_shot(ACTIONS_WORLD, "ticket-start.png", |app| {
        let title = "Audit log for limit changes";
        app.state.starting = Some(StartAsk::new("API-201", title, "1.0", false));
    });
}

/// The Errors tab over the errors world, set up by `set_up` before its first frame, then `press` on the drawn window.
/// A picture of the window with `pane` shown: `set_up` changes the window before its first frames, `press` the harness after
/// them. The clock is fixed, so the days and ages in it read the same on every run.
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

/// `pane_shot` in a window of this size.
fn sized_shot(
    picture: &str,
    pane: Pane,
    size: eframe::egui::Vec2,
    set_up: impl FnOnce(&mut App) + 'static,
    press: impl FnOnce(&mut Harness<'static, App>),
) {
    reviews_shot(picture, pane, size, REVIEWS_WORLD, set_up, press);
}

/// `sized_shot` with this world as what `/api/reviews` gives.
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
    std::env::set_var("PRW_NOW", "2026-11-23T14:46:00Z");
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("look-{picture}.json"));
    let _ = std::fs::remove_file(&layout);
    let mut harness = Harness::builder()
        .with_size(size)
        .with_context_setup(Window::setup)
        .with_render_cursor(false)
        .build_eframe(move |_cc| {
            let mut app = App::new(
                layout,
                Box::new(Fixed::new(world(), TICKETS_WORLD, reviews)),
            );
            app.focus_pane(pane);
            set_up(&mut app);
            app
        });
    harness.run_steps(8);
    press(&mut harness);
    harness.run_steps(6);
    save_picture(&mut harness, Path::new(&folder), picture);
}

fn errors_shot(
    picture: &str,
    set_up: impl FnOnce(&mut App) + 'static,
    press: impl FnOnce(&mut Harness<'static, App>),
) {
    pane_shot(picture, Pane::Errors, set_up, press);
}

/// Two open errors and the resolved ones folded open, the first with its details; Health all green.
#[test]
fn errors_picture() {
    errors_shot(
        "errors.png",
        |app| {
            app.state.errors.resolved_open = true;
            app.state.errors.details.insert("e1".into());
        },
        |_| {},
    );
}

/// After Check again: the skills check turned red (lit, with its fix), and the line says one changed.
#[test]
fn health_picture() {
    errors_shot(
        "health.png",
        |_| {},
        |harness| harness.get_by_label("Check again").click(),
    );
}

/// Activity on its first page: both filters, the week's models open, a row of each kind and the pager.
#[test]
fn activity_picture() {
    pane_shot("activity.png", Pane::Activity, |_| {}, |_| {});
}

/// Logs on Events in a low window, the list scrolled a little down: three days of rows under their days, and "3 new" over
/// them, as the lines that came on top while the view was further down.
#[test]
fn logs_picture() {
    sized_shot(
        "logs.png",
        Pane::Logs,
        eframe::egui::vec2(1600.0, 440.0),
        |app| {
            app.close_pane(Pane::List);
            app.close_pane(Pane::Detail);
        },
        |harness| {
            let logs = &mut harness.state_mut().state.logs;
            logs.scroll.to = Some(60.0);
            logs.events.fresh = 3;
        },
    );
}

/// PR reviews with room for every band: Your turn with two PRs, Reviewing now with a calm review, a stuck lock and a
/// paused one, Queued with a long title, Author's turn with red checks, and Quiet and Not reviewed folded at the foot.
#[test]
fn reviews_picture() {
    sized_shot(
        "reviews.png",
        Pane::Reviews,
        eframe::egui::vec2(1600.0, 900.0),
        |app| {
            app.close_pane(Pane::List);
            app.close_pane(Pane::Detail);
        },
        |_| {},
    );
}

/// PR reviews with an Author's turn card opened (a change request, a conflict, three failing checks and "+2 more", how the
/// last review ended and Approve again) above a Ready card with its Approve, and Your turn showing its card.
#[test]
fn reviews_card_picture() {
    reviews_shot(
        "reviews-card.png",
        Pane::Reviews,
        eframe::egui::vec2(1600.0, 900.0),
        REVIEWS_CARDS_WORLD,
        |app| {
            app.close_pane(Pane::List);
            app.close_pane(Pane::Detail);
            app.state.reviews.flip_open("api#209");
            app.state.reviews.flip_open("api#216");
        },
        |_| {},
    );
}

/// PR reviews with the question every busy worker asks over the window: Pause the review that started last, Add another
/// worker or Wait at the front, "Do this every time" and Cancel, above a queued card's line and its Queued word.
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
            app.close_pane(Pane::List);
            app.close_pane(Pane::Detail);
            app.state.reviews.flip_open("api#216");
            app.state.busy = Some(BusyAsk::new(question));
        },
        |_| {},
    );
}

/// PR reviews with a running review opened: its checks that run, its facts, the nine steps and Pause, Stop and Open terminal.
#[test]
fn reviews_running_picture() {
    reviews_shot(
        "reviews-running.png",
        Pane::Reviews,
        eframe::egui::vec2(1600.0, 900.0),
        REVIEWS_CARDS_WORLD,
        |app| {
            app.close_pane(Pane::List);
            app.close_pane(Pane::Detail);
            app.state.reviews.flip_open("web#81");
        },
        |_| {},
    );
}

/// Sessions with room for the world's rows: a running review with its watch line, an open private review, a rogue host in
/// red, a session of yours and an ended review, then the pager.
#[test]
fn sessions_picture() {
    sized_shot(
        "sessions.png",
        Pane::Sessions,
        eframe::egui::vec2(1600.0, 640.0),
        |app| {
            app.close_pane(Pane::List);
            app.close_pane(Pane::Detail);
        },
        |_| {},
    );
}

/// The Review queue: PR reviews with a review that runs (its "Next" line, Pause and Stop), one a Pause holds (Resume and Stop),
/// a PR that waits for its author and one a limit holds (Copy as prompt, Open in my session), and My PRs with one PR queued,
/// the notes under both, and the status bar's two items.
#[test]
fn review_queue_picture() {
    sized_shot(
        "review-queue.png",
        Pane::Queue,
        eframe::egui::vec2(1600.0, 640.0),
        |app| {
            app.close_pane(Pane::List);
            app.close_pane(Pane::Detail);
        },
        |_| {},
    );
}

/// The room Usage has in its pictures: the panes beside it and the strip under it closed.
fn usage_room(app: &mut App) {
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

/// Usage on the week view: the lines `prw` words, the sessions' table, the chart (the budget line, the go-on line, the use so
/// far, the path at its usual pace and a ring where passes pause and go on) and the limits, with the resume row on.
#[test]
fn usage_picture() {
    sized_shot(
        "usage.png",
        Pane::Usage,
        eframe::egui::vec2(1400.0, 1100.0),
        usage_room,
        |_| {},
    );
}

/// Usage on the day view, picked in the chart's dropdown: this Mac's Monday hour by hour, and what the day says.
#[test]
fn usage_day_picture() {
    sized_shot(
        "usage-day.png",
        Pane::Usage,
        eframe::egui::vec2(1400.0, 1100.0),
        usage_room,
        |harness| {
            harness
                .get_by_role_and_label(eframe::egui::Role::ComboBox, "Chart view")
                .click();
            harness.run_steps(3);
            harness.get_by_label("Day").click();
            harness.run_steps(2);
            harness.event(eframe::egui::Event::PointerGone); // no hairline from where the click was
        },
    );
}

/// A live screen open in its dialog over the window: coloured text, a dim run, an underlined link and a lit word.
#[test]
fn session_screen_picture() {
    pane_shot(
        "session-screen.png",
        Pane::Sessions,
        |app| {
            app.close_pane(Pane::List);
            app.close_pane(Pane::Detail);
        },
        |harness| {
            harness.get_by_label_contains("api #212 · review").click();
        },
    );
}

/// Settings › Keys on a Mac (so the keys draw as ⌘), with the keys read; `Fixed` has one changed.
fn keys_window(name: &str) -> Harness<'static, App> {
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_file(&layout);
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1600.0, 900.0))
        .with_context_setup(Window::setup)
        .with_os(OperatingSystem::Mac)
        .with_render_cursor(false)
        .build_eframe(move |_cc| {
            let mut app = App::new(
                layout,
                Box::new(Fixed::new(world(), TICKETS_WORLD, REVIEWS_WORLD)),
            );
            app.focus_pane(Pane::Settings);
            app.state.settings.section = Section::Keys;
            app
        });
    harness.run_steps(3);
    harness
}

fn save_picture(harness: &mut Harness<'static, App>, folder: &Path, file: &str) {
    let image = harness.render().expect("draw the window");
    std::fs::create_dir_all(folder).unwrap();
    image.save(folder.join(file)).unwrap();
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
    harness.get_by_label("Key of Next tab").click();
    harness.run_steps(2);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::K);
    harness.run_steps(3);
    save_picture(
        &mut harness,
        Path::new(&folder),
        "settings-keys-conflict.png",
    );
}

/// The Welcome tab in the window, drawn from `rows`, the answer `prw` gave (`Fixed` answers no Welcome read).
fn welcome_window(name: &str, rows: &str) -> Harness<'static, App> {
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_file(&layout);
    let rows = Welcome::parse(rows).expect("valid welcome world fixture");
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1600.0, 900.0))
        .with_context_setup(Window::setup)
        .with_render_cursor(false)
        .build_eframe(move |_cc| {
            let mut app = App::new(
                layout,
                Box::new(Fixed::new(world(), TICKETS_WORLD, REVIEWS_WORLD)),
            );
            app.state.welcome.answer = Some(rows);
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

/// The window with the search popup open on `scope` and `query` typed. `data` is what My PRs reads.
fn search_window(name: &str, data: MyPrs, query: &str) -> Harness<'static, App> {
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_file(&layout);
    let query = query.to_string();
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1600.0, 900.0))
        .with_context_setup(Window::setup)
        .with_render_cursor(false)
        .build_eframe(move |_cc| {
            let mut app = App::new(
                layout,
                Box::new(Fixed::new(data, TICKETS_WORLD, REVIEWS_WORLD)),
            );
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

/// Renders the UI kit pane for one part (Spring Night dark only; light palettes arrive in Part 23).
fn ui_kit_shot(part_id: &'static str) -> RgbaImage {
    let mut state = UiKitState::new();
    state.select(part_id);
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1040.0, 920.0))
        .with_context_setup(Window::setup)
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
    // Spring Night (dark) only; light themes ship in Part 13.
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

#[cfg(target_os = "macos")]
fn swift_icon_512() -> RgbaImage {
    let work = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("prw-look-icon-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).unwrap();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let driver = work.join("main.swift");
    let bin = work.join("draw-icon");
    let png = work.join("swift.png");
    std::fs::write(
        &driver,
        "import Foundation\nexit(writeIcon(to: CommandLine.arguments[1]))\n",
    )
    .unwrap();
    let compiled = std::process::Command::new("swiftc")
        .args(["-O", "-swift-version", "5", "-o"])
        .arg(&bin)
        .arg(repo.join("app/Icon.swift"))
        .arg(&driver)
        .output()
        .expect("run swiftc");
    assert!(
        compiled.status.success(),
        "swiftc failed: {}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let ran = std::process::Command::new(&bin)
        .arg(&png)
        .output()
        .expect("run draw-icon");
    assert!(
        ran.status.success(),
        "draw-icon failed: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let full = image::open(&png).unwrap().to_rgba8();
    let _ = std::fs::remove_dir_all(&work);
    image::imageops::resize(&full, 512, 512, image::imageops::FilterType::Lanczos3)
}

#[test]
fn icon_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let svg_rgba = AppIcon::render_rgba(AppIcon::SVG, 512).expect("render SVG at 512 px");
    let svg_img = RgbaImage::from_raw(512, 512, svg_rgba).expect("valid 512 px RGBA buffer");

    #[cfg(target_os = "macos")]
    let canvas = {
        let swift_img = swift_icon_512();
        let pad = 24u32;
        let gap = 24u32;
        let width = pad * 2 + 512 * 2 + gap;
        let height = pad * 2 + 512;
        let mut out = RgbaImage::from_pixel(width, height, Rgba([22, 24, 30, 255]));
        image::imageops::overlay(&mut out, &svg_img, i64::from(pad), i64::from(pad));
        image::imageops::overlay(
            &mut out,
            &swift_img,
            i64::from(pad + 512 + gap),
            i64::from(pad),
        );
        out
    };
    #[cfg(not(target_os = "macos"))]
    let canvas = svg_img;

    std::fs::create_dir_all(&folder).unwrap();
    canvas.save(Path::new(&folder).join("icon.png")).unwrap();
}

/// An edit's New ticket draft body as a diff: the count line, a fold of three unchanged lines, a reworded line with its
/// changed word marked on both sides, four added lines, and the unchanged lines between and after.
#[test]
fn draft_diff_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let draft = DraftBody::parse(DRAFT_DIFF_WORLD).expect("valid draft-diff world fixture");
    let mut open = std::collections::HashSet::new();
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(760.0, 420.0))
        .with_context_setup(Window::setup)
        .with_render_cursor(false)
        .build_ui(move |ui| {
            let fill = ui.visuals().panel_fill;
            ui.painter().rect_filled(ui.max_rect(), 0.0, fill);
            draft.show(ui, &mut open);
        });
    harness.run_steps(6);
    let image = harness.render().expect("draw the draft");
    std::fs::create_dir_all(&folder).unwrap();
    image
        .save(Path::new(&folder).join("draft-diff.png"))
        .unwrap();
}

/// The Stages map or Expand of a ticket over My tickets: the window opens on the world of the stages worlds, `show` is the
/// press on the row's Stages or Expand, and `press` presses on the drawn window, as a person would, before the picture.
fn stages_picture(
    picture: &str,
    show: Show,
    press: impl FnOnce(&mut Harness<'static, App>) + 'static,
) {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("look-{picture}.json"));
    let _ = std::fs::remove_file(&layout);
    let mut data = world();
    data.jira_signed_in = true;
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1600.0, 900.0))
        .with_context_setup(Window::setup)
        .with_render_cursor(false)
        .build_eframe(move |_cc| {
            let mut app = App::new(
                layout,
                Box::new(Fixed::new(data, STAGES_TICKETS_WORLD, REVIEWS_WORLD)),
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

/// The window with the update `line` from `prw` already in, its dialog open when `open`: the top bar's line (or button) and
/// the dialog with the release's notes.
fn update_shot(picture: &str, size: eframe::egui::Vec2, line: UpdateLine, open: bool) {
    pane_shot_over(picture, size, move |app| {
        app.state.update.answer = Some(line);
        if open {
            app.state.update.open();
        }
    });
}

/// The window at `size` in its first layout, set up by `set_up` before its first frame.
fn pane_shot_over(
    picture: &str,
    size: eframe::egui::Vec2,
    set_up: impl FnOnce(&mut App) + 'static,
) {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("look-{picture}.json"));
    let _ = std::fs::remove_file(&layout);
    let mut harness = Harness::builder()
        .with_size(size)
        .with_context_setup(Window::setup)
        .with_render_cursor(false)
        .build_eframe(move |_cc| {
            let mut app = App::new(
                layout,
                Box::new(Fixed::new(world(), TICKETS_WORLD, REVIEWS_WORLD)),
            );
            set_up(&mut app);
            app
        });
    harness.run_steps(8);
    save_picture(&mut harness, Path::new(&folder), picture);
}

/// A release that waits: the top bar's line, a green download icon, "v1.261.17 available" and the reason in grey.
#[test]
fn update_line_picture() {
    let line = UpdateLine::parse(UPDATE_WORLD).expect("valid update line world fixture");
    update_shot(
        "update-line.png",
        eframe::egui::vec2(1600.0, 360.0),
        line,
        false,
    );
}

/// Auto-update off: the Update button stays in the top bar, with no reason.
#[test]
fn update_button_picture() {
    let line = UpdateLine {
        show: UpdateShow::Button,
        why: None,
        ..UpdateLine::parse(UPDATE_WORLD).expect("valid update line world fixture")
    };
    update_shot(
        "update-button.png",
        eframe::egui::vec2(1600.0, 360.0),
        line,
        false,
    );
}

/// A press on the line: the dialog "Update available" over the window, with the reason and the notes of two releases.
#[test]
fn update_dialog_picture() {
    let line = UpdateLine::parse(UPDATE_WORLD).expect("valid update line world fixture");
    update_shot(
        "update-dialog.png",
        eframe::egui::vec2(1600.0, 760.0),
        line,
        true,
    );
}

/// Settings on `section` with its Advanced fold open, drawn `height` tall: the pane alone, with the world's fields read.
fn settings_section_shot(section: Section, height: f32) -> RgbaImage {
    let mut state = prw_window::settings::SettingsState::new();
    state.section = section;
    state.fields.answer = Some(
        prw_window::fields::Fields::parse(include_str!("worlds/settings-fields.json")).unwrap(),
    );
    state.accounts = Accounts::parse(include_str!("worlds/settings.json")).ok();
    let mut folds = Folds::default();
    folds.keep(
        &Folds::advanced(section.table_key().unwrap_or_default()),
        true,
    );
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1000.0, height))
        .with_context_setup(Window::setup)
        .with_render_cursor(false)
        .build_ui_state(
            |ui, (state, folds): &mut (prw_window::settings::SettingsState, Folds)| {
                prw_window::settings::Settings { state, folds }.ui(ui);
            },
            (state, folds),
        );
    harness.run_steps(6);
    harness.render().expect("draw Settings")
}

/// Every section of Settings that `prw` fills, each with its Advanced fold open, in two columns.
#[test]
fn settings_all_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let columns: [&[(Section, f32)]; 2] = [
        &[
            (Section::Automation, 1000.0),
            (Section::Checking, 800.0),
            (Section::General, 560.0),
            (Section::MyPrs, 480.0),
            (Section::Advanced, 480.0),
        ],
        &[
            (Section::Reviews, 2000.0),
            (Section::Tickets, 600.0),
            (Section::Updates, 560.0),
        ],
    ];
    let tall = columns
        .iter()
        .map(|column| column.iter().map(|(_, height)| *height as u32).sum::<u32>())
        .max()
        .unwrap_or(0);
    let mut sheet = RgbaImage::from_pixel(2000, tall, Rgba([0x14, 0x16, 0x1a, 0xff]));
    for (at, column) in columns.iter().enumerate() {
        let mut y = 0;
        for (section, height) in *column {
            let shot = settings_section_shot(*section, *height);
            image::imageops::overlay(&mut sheet, &shot, at as i64 * 1000, y as i64);
            y += *height as i64 as u32;
        }
    }
    std::fs::create_dir_all(&folder).unwrap();
    sheet
        .save(Path::new(&folder).join("settings-all.png"))
        .unwrap();
}

/// PR reviews closed by the merged PRs of others, as `/api/merged` gives them: today's lines and the older fold open, one line
/// whose branch is gone, one whose branch `prw` could not delete, and (the pointer on it, so its Delete branch shows) one an
/// open PR is on, so its Delete branch cannot work.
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

/// The same list with the pointer on a line whose branch can go: its red Delete branch (with the commits pushed after the
/// merge) and ×.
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

/// Delete merged branches… asks once: each branch it deletes, each it keeps and why, Cancel focused.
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

/// My PRs closed by the merged PRs of yours.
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

/// PR reviews at 1600 x 900 with the older fold of the merged list open, then `press` in the harness.
fn merged_shot(
    picture: &str,
    press: impl FnOnce(&mut Harness<'static, App>),
    set_up: impl FnOnce(&mut App) + 'static,
) {
    pane_shot(
        picture,
        Pane::Reviews,
        move |app| {
            for pane in [
                Pane::List,
                Pane::Detail,
                Pane::Recent,
                Pane::Logs,
                Pane::Sessions,
            ] {
                app.close_pane(pane);
            }
            // the bands fold, so the merged list stands in view
            for band in ["me", "reviewing", "queued", "author", "done", "skipped"] {
                app.state.folds.keep(&Folds::band(band), false);
            }
            app.state.folds.keep(&Folds::merged("prs"), true);
            set_up(app);
        },
        press,
    );
}

/// Recent in the strip under the panes, with a line of each look: a new PR, a push, a failed one with a path cut to its file
/// (the whole text on hover), a released hold and an update, and the pager of three pages.
#[test]
fn recent_picture() {
    sized_shot(
        "recent.png",
        Pane::Recent,
        eframe::egui::vec2(1400.0, 560.0),
        |app| {
            for pane in [Pane::List, Pane::Detail, Pane::Logs, Pane::Sessions] {
                app.close_pane(pane);
            }
        },
        |_| {},
    );
}

/// Settings on `section` over the world of every tool, drawn `height` tall: the pane alone, each tool read as `prw` words it.
fn settings_tools_shot(section: Section, height: f32, advanced: bool, undo: bool) -> RgbaImage {
    use prw_window::prw::Told;
    let told = |text: &str| Told {
        ok: true,
        body: serde_json::from_str(text).expect("a tool world"),
    };
    let mut state = prw_window::settings::SettingsState::new();
    state.section = section;
    state.fields.answer = Some(
        prw_window::fields::Fields::parse(include_str!("worlds/settings-fields.json")).unwrap(),
    );
    state.accounts = Accounts::parse(include_str!("worlds/settings.json")).ok();
    let tools = &mut state.tools;
    tools
        .repos
        .feed
        .take(&told(include_str!("worlds/settings-repos.json")));
    tools
        .claude
        .feed
        .take(&told(include_str!("worlds/settings-claude.json")));
    tools
        .phone
        .feed
        .take(&told(include_str!("worlds/settings-phone.json")));
    tools
        .statuses
        .feed
        .take(&told(include_str!("worlds/settings-statuses.json")));
    if undo {
        tools.undo.open = true;
        tools
            .undo
            .feed
            .take(&told(include_str!("worlds/settings-undo.json")));
    }
    let mut folds = Folds::default();
    folds.keep(
        &Folds::advanced(section.table_key().unwrap_or_default()),
        advanced,
    );
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1000.0, height))
        .with_context_setup(Window::setup)
        .with_render_cursor(false)
        .build_ui_state(
            |ui, (state, folds): &mut (prw_window::settings::SettingsState, Folds)| {
                prw_window::settings::Settings { state, folds }.ui(ui);
            },
            (state, folds),
        );
    harness.run_steps(6);
    harness.render().expect("draw Settings")
}

/// Repos & rules, Claude Code, Phone and Undo last save's dialog, each over the world of its tool: `settings-repos.png`,
/// `settings-claude.png`, `settings-phone.png` and `settings-undo.png`.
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
        ("settings-phone.png", Section::Phone, 520.0, false, false),
        ("settings-undo.png", Section::Checking, 700.0, false, true),
    ] {
        settings_tools_shot(section, height, advanced, undo)
            .save(Path::new(&folder).join(name))
            .unwrap();
    }
}

/// My tickets over the world of tickets that ask: the question of the first opened with its draft, the plan with Build it, the
/// dialog of the third opened, the question for others opened at the top and the asks for a ticket under their rows. `press` presses
/// on the drawn window, as a person would, before the picture.
fn asks_picture(picture: &str, press: impl FnOnce(&mut Harness<'static, App>) + 'static) {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("look-{picture}.json"));
    let _ = std::fs::remove_file(&layout);
    let mut data = world();
    data.jira_signed_in = true;
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1600.0, 1500.0))
        .with_context_setup(Window::setup)
        .with_render_cursor(false)
        .build_eframe(move |_cc| {
            let mut prw = Fixed::new(data, ASKS_WORLD, REVIEWS_WORLD);
            prw.needed = Some(NEEDED_WORLD);
            let mut app = App::new(layout, Box::new(prw));
            app.focus_pane(Pane::Tickets);
            for key in ["API-301", "API-303"] {
                app.state.folds.keep(&Folds::ticket(key), true);
            }
            app.state
                .folds
                .keep(&Folds::question("API-301", "q1"), true);
            app.state
                .folds
                .keep(&Folds::draft("API-301", "jira-comment-API-301.md"), true);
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
fn ticket_decision_picture() {
    asks_picture("ticket-decision.png", |harness| {
        harness
            .get_all_by_label("Expand ticket")
            .next()
            .unwrap()
            .click();
        harness.run_steps(4);
        harness.get_by_label("Add a decision").click();
    });
}

/// PR reviews with Stages pressed on its first row: the dialog of that PR's map, its rounds under Reviewing now.
#[test]
fn reviews_stages_picture() {
    reviews_shot(
        "reviews-stages.png",
        Pane::Reviews,
        eframe::egui::vec2(1600.0, 900.0),
        REVIEWS_CARDS_WORLD,
        |app| {
            app.close_pane(Pane::List);
            app.close_pane(Pane::Detail);
        },
        |harness| {
            harness
                .query_all_by_label("Stages")
                .next()
                .expect("a row has Stages")
                .click();
        },
    );
}

/// What the review did, pressed on a finished review's card: its steps, the picked step's rows (the app's own faint) and the
/// picker over the PR's runs.
#[test]
fn reviews_did_picture() {
    reviews_shot(
        "reviews-did.png",
        Pane::Reviews,
        eframe::egui::vec2(1600.0, 900.0),
        REVIEWS_CARDS_WORLD,
        |app| {
            app.close_pane(Pane::List);
            app.close_pane(Pane::Detail);
            app.state.reviews.flip_open("api#209");
        },
        |harness| {
            harness.get_by_label("What it did").click();
            harness.run_steps(6);
            harness.get_by_label("Code").click();
        },
    );
}

/// The Review queue with a raise asked: what a worker would cost, and Cancel or the yes.
#[test]
fn review_queue_raise_picture() {
    sized_shot(
        "review-queue-raise.png",
        Pane::Queue,
        eframe::egui::vec2(1600.0, 640.0),
        |app| {
            app.close_pane(Pane::List);
            app.close_pane(Pane::Detail);
        },
        |harness| {
            harness.get_by_label("PR reviews: one more worker").click();
        },
    );
}

/// The question Uninstall PR Watch asks first.
#[test]
fn settings_uninstall_picture() {
    sized_shot(
        "settings-uninstall.png",
        Pane::Settings,
        eframe::egui::vec2(1600.0, 700.0),
        |app| {
            app.close_pane(Pane::List);
            app.close_pane(Pane::Detail);
        },
        |harness| {
            harness.get_by_label("Uninstall PR Watch").click();
        },
    );
}
