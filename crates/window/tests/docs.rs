use crate::common;
use crate::traypictures::PanelShot;
use crate::{appearance, chatpictures, look, topbar};

use common::fixed::{
    Fixed, REVIEWS_CARDS_WORLD, REVIEWS_WORLD, STAGES_TICKETS_WORLD, TICKETS_WORLD, WORLD,
};
use common::windowed::{drawn_window, save_image, save_window, served, window_served};
use eframe::egui::{vec2, Role, Vec2};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_ui::theme;
use prw_ui::themes::{Mode, Scheme};
use prw_window::app::App;
use prw_window::appearance::Appearance;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::rowactions::Show;
use prw_window::settings::Section;
use prw_window::updateline::Show as UpdateShow;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const WINDOW: Vec2 = vec2(1600.0, 900.0);

struct Row {
    path: &'static str,
    source: Source,
}

enum Source {
    Scene(fn(Option<&Path>)),
    Hand,
    Missing,
}

const ROWS: [Row; 45] = [
    Row {
        path: "docs/configuration/advanced/settings-advanced.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/configuration/automation/settings-automation.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/configuration/checking/settings-checking.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/configuration/general/settings-general.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/configuration/github/settings-github.png",
        source: Source::Scene(settings_github),
    },
    Row {
        path: "docs/configuration/jira/settings-jira.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/configuration/my-prs/settings-my-prs.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/configuration/phone/settings-phone.png",
        source: Source::Scene(settings_phone),
    },
    Row {
        path: "docs/configuration/repos-and-rules/settings-new-rule.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/configuration/repos-and-rules/settings-repos-and-rules.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/configuration/reviews/settings-reviews.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/configuration/tickets/settings-tickets.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/configuration/updates/settings-updates.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/configuration/usage/settings-usage.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/how-it-works/ticket-states/states.svg",
        source: Source::Hand,
    },
    Row {
        path: "docs/install/dashboard-update.png",
        source: Source::Scene(update_dialog),
    },
    Row {
        path: "docs/install/setup-wizard.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/activity/activity.png",
        source: Source::Scene(activity),
    },
    Row {
        path: "docs/using/cards/cards-map.png",
        source: Source::Scene(cards_map),
    },
    Row {
        path: "docs/using/cards/cards.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/dashboard-all.png",
        source: Source::Scene(dashboard_all),
    },
    Row {
        path: "docs/using/dashboard-tab.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/errors/errors.png",
        source: Source::Scene(errors),
    },
    Row {
        path: "docs/using/header/header-check-menu.png",
        source: Source::Scene(header_check_menu),
    },
    Row {
        path: "docs/using/header/header-check-steps.png",
        source: Source::Scene(header_check_steps),
    },
    Row {
        path: "docs/using/header/header.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/logs/logs.png",
        source: Source::Scene(logs),
    },
    Row {
        path: "docs/using/menu-bar-panel/menu-bar-panel-states.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/menu-bar-panel/menu-bar-panel.png",
        source: Source::Scene(menu_bar_panel),
    },
    Row {
        path: "docs/using/my-prs/my-prs-chat.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/my-prs/my-prs-map.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/my-prs/my-prs-tickets.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/my-prs/my-prs.png",
        source: Source::Scene(my_prs),
    },
    Row {
        path: "docs/using/my-tickets-map.png",
        source: Source::Scene(my_tickets_map),
    },
    Row {
        path: "docs/using/my-tickets.png",
        source: Source::Scene(my_tickets),
    },
    Row {
        path: "docs/using/new-ticket.png",
        source: Source::Scene(new_ticket),
    },
    Row {
        path: "docs/using/phone/phone.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/recent/recent.png",
        source: Source::Scene(recent),
    },
    Row {
        path: "docs/using/repos/repos.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/review-queue/review-queue.png",
        source: Source::Scene(review_queue),
    },
    Row {
        path: "docs/using/themes/themes.png",
        source: Source::Scene(themes),
    },
    Row {
        path: "docs/using/ticket-needed.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/ticket-workflow/skill-how-it-works.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/updates/updates-whats-new.png",
        source: Source::Scene(whats_new),
    },
    Row {
        path: "docs/using/window.png",
        source: Source::Scene(dashboard_all),
    },
];

fn world() -> MyPrs {
    MyPrs::parse(WORLD).expect("valid my-prs world fixture")
}

fn unversioned(mut feed: Fixed) -> Fixed {
    if let Some(panel) = feed.panel.as_mut() {
        panel.version.clear();
        panel.update = None;
    }
    feed
}

fn unversioned_panel() -> String {
    let mut world: serde_json::Value =
        serde_json::from_str(include_str!("worlds/panel.json")).expect("a panel world");
    world["version"] = "".into();
    world["update"] = serde_json::Value::Null;
    world.to_string()
}

fn spring_night(harness: &mut Harness<'static, App>) {
    dress(harness, Mode::Dark, "springnight");
}

fn dress(harness: &mut Harness<'static, App>, mode: Mode, theme_id: &str) {
    let look = Appearance {
        mode,
        dark: theme_id.into(),
        light: theme_id.into(),
    };
    harness.state_mut().keep_look(look.clone());
    theme::install(&harness.ctx, look.shown(None).palette);
    harness.run_steps(4);
}

fn fix_clock() {
    prw_types::clock::fix("2026-11-23T14:46:00Z");
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
}

fn feed(tickets: &'static str, reviews: &'static str) -> Fixed {
    let mut data = world();
    data.jira_signed_in = true;
    unversioned(served(data, tickets, reviews))
}

fn plain() -> Fixed {
    feed(TICKETS_WORLD, REVIEWS_WORLD)
}

fn opened(
    pane: Pane,
    size: Vec2,
    feed: Fixed,
    set_up: impl FnOnce(&mut App) + 'static,
) -> Harness<'static, App> {
    let mut harness = look::pane_window_with("docs", pane, size, feed, set_up);
    spring_night(&mut harness);
    harness
}

fn keep(harness: &mut Harness<'static, App>, target: Option<&Path>) {
    harness.run_steps(6);
    if let Some(target) = target {
        save_window(harness, target);
    }
}

fn keep_top(harness: &mut Harness<'static, App>, target: Option<&Path>) {
    harness.run_steps(6);
    if let Some(target) = target {
        let full = harness.render().expect("draw the window");
        save_image(&topbar::top_of(&full), target);
    }
}

fn pane(target: Option<&Path>, pane: Pane, size: Vec2, set_up: impl FnOnce(&mut App) + 'static) {
    keep(&mut opened(pane, size, plain(), set_up), target);
}

fn first_card() -> Option<String> {
    world().band.cards.first().map(|card| card.key.clone())
}

fn dashboard_all(target: Option<&Path>) {
    let mut harness = drawn_window(unversioned(window_served(world())), first_card());
    spring_night(&mut harness);
    keep(&mut harness, target);
}

fn my_prs(target: Option<&Path>) {
    let first = first_card();
    let set_up = move |app: &mut App| app.state.selected = first;
    let mut harness = opened(Pane::List, WINDOW, plain(), set_up);
    harness
        .get_by_label_contains("Retry cap is never enforced")
        .click();
    keep(&mut harness, target);
}

fn settings_github(target: Option<&Path>) {
    pane(target, Pane::Settings, WINDOW, look::access_checked);
}

fn settings_at(target: Option<&Path>, section: Section) {
    pane(target, Pane::Settings, WINDOW, move |app| {
        app.state.settings.section = section;
    });
}

fn settings_phone(target: Option<&Path>) {
    settings_at(target, Section::Phone);
}

fn update_dialog(target: Option<&Path>) {
    pane(target, Pane::List, vec2(1600.0, 760.0), |app| {
        look::update_open(app);
        if let Some(line) = app.state.update.answer.as_mut() {
            line.show = UpdateShow::None;
            line.dialog.sub = line.dialog.sub.replace("st4s1k/", "acme/");
        }
    });
}

fn whats_new(target: Option<&Path>) {
    pane(target, Pane::List, WINDOW, |app| {
        app.open_whats_new("v1.261.16");
    });
}

fn tall(target: Option<&Path>, shown: Pane, set_up: impl FnOnce(&mut App) + 'static) {
    pane(target, shown, look::TALL_SIZE, look::tall_bottom(set_up));
}

fn activity(target: Option<&Path>) {
    tall(target, Pane::Activity, look::middle_closed);
}

fn errors(target: Option<&Path>) {
    tall(target, Pane::Errors, look::errors_set_up);
}

fn logs(target: Option<&Path>) {
    tall(target, Pane::Logs, look::middle_closed);
}

fn recent(target: Option<&Path>) {
    pane(
        target,
        Pane::Recent,
        vec2(1400.0, 560.0),
        look::recent_alone,
    );
}

fn review_queue(target: Option<&Path>) {
    pane(
        target,
        Pane::Queue,
        vec2(1600.0, 640.0),
        look::middle_closed,
    );
}

fn cards_map(target: Option<&Path>) {
    let feed = feed(TICKETS_WORLD, REVIEWS_CARDS_WORLD);
    let mut harness = opened(Pane::Reviews, WINDOW, feed, look::middle_closed);
    harness
        .query_all_by_label("Stages")
        .next()
        .expect("a row has Stages")
        .click();
    keep(&mut harness, target);
}

fn header_check_menu(target: Option<&Path>) {
    let mut harness = opened(Pane::List, WINDOW, plain(), |_| {});
    harness
        .get_by_role_and_label(Role::ComboBox, "Every")
        .click();
    keep_top(&mut harness, target);
}

fn header_check_steps(target: Option<&Path>) {
    let mut harness = opened(Pane::List, WINDOW, plain(), |_| {});
    harness.get_by_label_contains(" ago").click();
    keep_top(&mut harness, target);
}

fn my_tickets(target: Option<&Path>) {
    pane(target, Pane::Tickets, WINDOW, |app| {
        look::open_tickets(app, &["API-31", "API-32"]);
    });
}

fn my_tickets_map(target: Option<&Path>) {
    let feed = feed(STAGES_TICKETS_WORLD, REVIEWS_WORLD);
    let mut harness = opened(Pane::Tickets, WINDOW, feed, |app| {
        look::open_tickets(app, &["API-212"]);
        app.state.show = Some(Show::Stages("API-214".into()));
    });
    keep(&mut harness, target);
}

fn new_ticket(target: Option<&Path>) {
    let mut harness = opened(Pane::List, vec2(1400.0, 900.0), plain(), |_| {});
    chatpictures::show_chat(&mut harness, true);
    keep(&mut harness, target);
}

fn menu_bar_panel(target: Option<&Path>) {
    let mut panel = PanelShot::new(&unversioned_panel(), None);
    if let Some(target) = target {
        save_image(&panel.picture(), target);
    }
}

fn themed(scheme: &Scheme) -> Harness<'static, App> {
    let mut harness = drawn_window(unversioned(window_served(world())), first_card());
    let mode = if scheme.dark { Mode::Dark } else { Mode::Light };
    dress(&mut harness, mode, scheme.id);
    harness
}

fn themes(target: Option<&Path>) {
    let Some(target) = target else {
        drop(themed(&Scheme::ALL[0]));
        return;
    };
    let sheet =
        appearance::sheet_of_themes(|scheme| themed(scheme).render().expect("draw the window"));
    save_image(&sheet, target);
}

#[test]
fn docs_pictures() {
    fix_clock();
    let folder = std::env::var_os("PRW_PICTURES").map(PathBuf::from);
    for row in &ROWS {
        let Source::Scene(draw) = row.source else {
            continue;
        };
        let target = folder.as_ref().map(|folder| folder.join(row.path));
        draw(target.as_deref());
        if let Some(target) = target {
            assert!(target.is_file(), "{} was not drawn", row.path);
        }
    }
}

fn pictures_under(folder: &Path, root: &Path, found: &mut BTreeSet<String>) {
    for entry in std::fs::read_dir(folder).expect("a docs folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            pictures_under(&path, root, found);
        } else if path
            .extension()
            .is_some_and(|kind| kind == "png" || kind == "svg")
        {
            let from_root = path.strip_prefix(root).expect("under the root");
            found.insert(from_root.to_string_lossy().into_owned());
        }
    }
}

#[test]
fn every_docs_picture_has_a_row() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut found = BTreeSet::new();
    pictures_under(&root.join("docs"), &root, &mut found);
    let listed: BTreeSet<String> = ROWS.iter().map(|row| row.path.to_string()).collect();
    let unlisted: Vec<&String> = found.difference(&listed).collect();
    let gone: Vec<&String> = listed.difference(&found).collect();
    assert!(
        unlisted.is_empty() && gone.is_empty(),
        "pictures with no row: {unlisted:?}; rows whose picture is gone: {gone:?}"
    );
}
