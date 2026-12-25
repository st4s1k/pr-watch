use crate::common;
use crate::look;
#[cfg(feature = "plus")]
use crate::traypictures::{self, PanelShot};
#[cfg(feature = "plus")]
use crate::{appearance, chatpictures, topbar};

use common::fixed::{Fixed, REVIEWS_CARDS_WORLD, TICKETS_WORLD};
#[cfg(feature = "plus")]
use common::fixed::{
    ASKS_WORLD, NEEDED_WORLD, REVIEWS_WORLD, STAGES_TICKETS_WORLD, STARTED_WORLD, WORLD,
};
use common::watching::fix_clock;
#[cfg(feature = "plus")]
use common::windowed::{drawn_window, first_card, save_image, window_served};
use common::windowed::{dress, save_window, served, unversioned};
#[cfg(feature = "plus")]
use eframe::egui::Role;
use eframe::egui::{vec2, Vec2};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_ui::themes::Mode;
#[cfg(feature = "plus")]
use prw_ui::themes::Scheme;
use prw_window::app::App;
#[cfg(feature = "plus")]
use prw_window::appearance::Appearance;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
#[cfg(feature = "plus")]
use prw_window::panelstate::PanelGo;
#[cfg(feature = "plus")]
use prw_window::rowactions::Show;
#[cfg(feature = "plus")]
use prw_window::settings::Section;
use prw_window::tool::Tool;
#[cfg(feature = "plus")]
use prw_window::updateline::Show as UpdateShow;
#[cfg(feature = "plus")]
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const WINDOW: Vec2 = vec2(1600.0, 900.0);
const STANDARD_PICTURE: &str = "docs/using/pr-watch-standard.png";
#[cfg(feature = "plus")]
const PANEL: &str = include_str!("worlds/panel.json");
#[cfg(feature = "plus")]
const PANEL_OFF: &str = include_str!("worlds/panel-off.json");

#[cfg(feature = "plus")]
struct Row {
    path: &'static str,
    source: Source,
}

#[cfg(feature = "plus")]
enum Source {
    Scene(fn(Option<&Path>)),
    Standard,
    Dev,
    Hand,
}

#[cfg(feature = "plus")]
impl Source {
    fn scene_kind(&self) -> &'static str {
        match self {
            Source::Scene(_) => "app",
            Source::Standard => "standard",
            Source::Dev => "dev",
            Source::Hand => "hand",
        }
    }
}

#[cfg(feature = "plus")]
const ROWS: [Row; 42] = [
    Row {
        path: "docs/configuration/advanced/settings-advanced.png",
        source: Source::Scene(settings_advanced),
    },
    Row {
        path: "docs/configuration/general/settings-general.png",
        source: Source::Scene(|t| settings_at(t, Section::General)),
    },
    Row {
        path: "docs/configuration/github/settings-github.png",
        source: Source::Scene(settings_github),
    },
    Row {
        path: "docs/configuration/jira/settings-jira.png",
        source: Source::Scene(|t| settings_at(t, Section::Accounts)),
    },
    Row {
        path: "docs/configuration/my-prs/settings-my-prs.png",
        source: Source::Scene(|t| settings_at(t, Section::MyPrs)),
    },
    Row {
        path: "docs/configuration/repos-and-rules/settings-new-rule.png",
        source: Source::Scene(new_rule),
    },
    Row {
        path: "docs/configuration/repos-and-rules/settings-repos-and-rules.png",
        source: Source::Scene(|t| settings_at(t, Section::ReposRules)),
    },
    Row {
        path: "docs/configuration/reviews/settings-reviews.png",
        source: Source::Scene(|t| settings_at(t, Section::Reviews)),
    },
    Row {
        path: "docs/configuration/tickets/settings-tickets.png",
        source: Source::Scene(|t| settings_at(t, Section::Tickets)),
    },
    Row {
        path: "docs/configuration/usage/settings-usage.png",
        source: Source::Scene(usage),
    },
    Row {
        path: "docs/development/architecture.png",
        source: Source::Hand,
    },
    Row {
        path: "docs/development/devboard.png",
        source: Source::Dev,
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
        path: "docs/using/activity/activity.png",
        source: Source::Scene(activity),
    },
    Row {
        path: "docs/using/cards/cards-map.png",
        source: Source::Scene(cards_map),
    },
    Row {
        path: "docs/using/cards/cards.png",
        source: Source::Scene(cards),
    },
    Row {
        path: "docs/using/dashboard-all.png",
        source: Source::Scene(dashboard_all),
    },
    Row {
        path: "docs/using/dashboard-tab.png",
        source: Source::Scene(one_repo),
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
        source: Source::Scene(header),
    },
    Row {
        path: "docs/using/logs/logs.png",
        source: Source::Scene(logs),
    },
    Row {
        path: "docs/using/menu-bar-panel/menu-bar-panel-states.png",
        source: Source::Scene(menu_bar_panel_states),
    },
    Row {
        path: "docs/using/menu-bar-panel/menu-bar-panel.png",
        source: Source::Scene(menu_bar_panel),
    },
    Row {
        path: "docs/using/my-prs/my-prs-chat.png",
        source: Source::Scene(my_prs_chat),
    },
    Row {
        path: "docs/using/my-prs/my-prs-live-line-hover.png",
        source: Source::Scene(my_prs_live_line_hover),
    },
    Row {
        path: "docs/using/my-prs/my-prs-live-line.png",
        source: Source::Scene(my_prs_live_line),
    },
    Row {
        path: "docs/using/my-prs/my-prs-map.png",
        source: Source::Scene(my_prs_map),
    },
    Row {
        path: "docs/using/my-prs/my-prs-tickets.png",
        source: Source::Scene(ticket_in_progress),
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
        path: STANDARD_PICTURE,
        source: Source::Standard,
    },
    Row {
        path: "docs/using/recent/recent.png",
        source: Source::Scene(recent),
    },
    Row {
        path: "docs/using/repos/repos.png",
        source: Source::Scene(repos),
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
        source: Source::Scene(ticket_needed),
    },
    Row {
        path: "docs/using/updates/updates-whats-new.png",
        source: Source::Scene(whats_new),
    },
];

#[cfg(feature = "plus")]
fn world() -> MyPrs {
    serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture")
}

#[cfg(feature = "plus")]
fn unversioned_panel(world: &str) -> serde_json::Value {
    let mut world: serde_json::Value = serde_json::from_str(world).expect("a panel world");
    world["version"] = "".into();
    world["update"] = serde_json::Value::Null;
    world
}

fn spring_night(harness: &mut Harness<'static, App>) {
    dress(harness, Mode::Dark, "springnight");
}

#[cfg(feature = "plus")]
fn feed(tickets: &'static str, reviews: &'static str) -> Fixed {
    let mut data = world();
    data.jira_signed_in = true;
    unversioned(served(data, tickets, reviews))
}

#[cfg(feature = "plus")]
fn plain() -> Fixed {
    feed(TICKETS_WORLD, REVIEWS_WORLD)
}

#[cfg(feature = "plus")]
fn settings_feed() -> Fixed {
    let mut feed = plain();
    feed.look = Some(Appearance {
        mode: Mode::Dark,
        dark: "springnight".into(),
        ..Appearance::default()
    });
    feed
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

#[cfg(feature = "plus")]
fn keep_top(harness: &mut Harness<'static, App>, target: Option<&Path>) {
    harness.run_steps(6);
    if let Some(target) = target {
        let full = harness.render().expect("draw the window");
        save_image(&topbar::top_of(&full), target);
    }
}

#[cfg(feature = "plus")]
use plus_scenes::*;

#[cfg(feature = "plus")]
mod plus_scenes {
    use super::*;

    pub(super) fn pane(
        target: Option<&Path>,
        pane: Pane,
        size: Vec2,
        set_up: impl FnOnce(&mut App) + 'static,
    ) {
        keep(&mut opened(pane, size, plain(), set_up), target);
    }

    pub(super) fn dashboard_all(target: Option<&Path>) {
        let mut harness = drawn_window(plain(), first_card());
        spring_night(&mut harness);
        keep(&mut harness, target);
    }

    fn first_card_open() -> Harness<'static, App> {
        let first = first_card();
        opened(Pane::List, WINDOW, plain(), move |app| {
            app.frame.open_tool(Tool::Detail);
            app.state.selected = first;
        })
    }

    fn finding_open() -> Harness<'static, App> {
        let mut harness = first_card_open();
        harness
            .get_by_label_contains("Retry cap is never enforced")
            .click();
        harness.run_steps(4);
        harness
    }

    pub(super) fn my_prs(target: Option<&Path>) {
        keep(&mut finding_open(), target);
    }

    pub(super) fn my_prs_chat(target: Option<&Path>) {
        let mut harness = finding_open();
        harness.get_by_label_contains("Ask \u{203a}").click();
        keep(&mut harness, target);
    }

    fn live_line_open() -> Harness<'static, App> {
        let mut data = world();
        data.band.cards[0].steps[1] = prw_window::myprs::CardStep {
            name: "Fix".into(),
            state: "run".into(),
            word: "running".into(),
            fact: "on it · 6 min".into(),
            lead: "on it · ".into(),
            clock: "6 min".into(),
            since: "2026-11-23T14:40:00Z".into(),
            life: "active".into(),
            doing: "Running the upload tests".into(),
            doing_since: "2026-11-23T14:45:20Z".into(),
            doing_clock: "40 s".into(),
            said: "The retry cap holds on 504 now; next I check that the…".into(),
            session: "API-12-api-221-fix".into(),
            session_name: "Fixing".into(),
            url: String::new(),
            label: String::new(),
        };
        let first = data.band.cards.first().map(|card| card.key.clone());
        let feed = unversioned(window_served(data));
        let mut harness = drawn_window(feed, first);
        spring_night(&mut harness);
        harness
    }

    pub(super) fn my_prs_live_line(target: Option<&Path>) {
        keep(&mut live_line_open(), target);
    }

    pub(super) fn my_prs_live_line_hover(target: Option<&Path>) {
        let mut harness = live_line_open();
        harness
            .get_by_role_and_label(Role::Link, "Running the upload tests")
            .hover();
        harness.run_steps(4);
        keep(&mut harness, target);
    }

    pub(super) fn my_prs_map(target: Option<&Path>) {
        let mut harness = first_card_open();
        harness
            .query_all_by_label("Stages")
            .next()
            .expect("the opened PR has Stages")
            .click();
        keep(&mut harness, target);
    }

    pub(super) fn new_rule(target: Option<&Path>) {
        let mut harness = opened(Pane::Settings, WINDOW, settings_feed(), |app| {
            app.state.settings.section = Section::ReposRules;
        });
        common::scrolled_click(&mut harness, "Rules");
        harness.run_steps(3);
        common::scrolled_click(&mut harness, "+ Add rule");
        keep(&mut harness, target);
    }

    pub(super) fn usage(target: Option<&Path>) {
        pane(target, Pane::Usage, WINDOW, |_| {});
    }

    pub(super) fn cards(target: Option<&Path>) {
        let feed = feed(TICKETS_WORLD, REVIEWS_CARDS_WORLD);
        keep(
            &mut opened(Pane::Reviews, WINDOW, feed, look::middle_closed),
            target,
        );
    }

    pub(super) fn repos(target: Option<&Path>) {
        pane(target, Pane::List, WINDOW, |app| {
            app.toggle_tool(Tool::Repos);
        });
    }

    pub(super) fn one_repo(target: Option<&Path>) {
        pane(target, Pane::List, WINDOW, |app| {
            app.toggle_tool(Tool::Repos);
            app.state.repo_filter = Some("api".into());
        });
    }

    pub(super) fn header(target: Option<&Path>) {
        let mut harness = opened(Pane::List, WINDOW, plain(), |_| {});
        harness.run_steps(6);
        if let Some(target) = target {
            let full = harness.render().expect("draw the window");
            let bar = image::imageops::crop_imm(&full, 0, 0, full.width(), 34).to_image();
            save_image(&bar, target);
        }
    }

    pub(super) fn ticket_in_progress(target: Option<&Path>) {
        let feed = feed(STARTED_WORLD, REVIEWS_WORLD);
        let mut harness = opened(Pane::Tickets, WINDOW, feed, |app| {
            look::open_tickets(app, &["API-191", "API-180", "API-182"]);
        });
        keep(&mut harness, target);
    }

    pub(super) fn ticket_needed(target: Option<&Path>) {
        let mut feed = feed(ASKS_WORLD, REVIEWS_WORLD);
        feed.needed = Some(NEEDED_WORLD);
        let size = vec2(1600.0, 1500.0);
        keep(
            &mut opened(Pane::Tickets, size, feed, look::asks_open),
            target,
        );
    }

    fn panel_state(
        base: &str,
        change: impl FnOnce(&mut serde_json::Value),
        go: Option<PanelGo>,
    ) -> PanelShot {
        let mut world = unversioned_panel(base);
        change(&mut world);
        PanelShot::new(&world.to_string(), go)
    }

    pub(super) fn menu_bar_panel_states(target: Option<&Path>) {
        let picked = |tile: &str| Some(PanelGo::Pick(tile.into()));
        let nothing_waits = |world: &mut serde_json::Value| {
            for tile in world["tiles"].as_array_mut().into_iter().flatten() {
                tile["count"] = 0.into();
                tile["rows"] = serde_json::json!([]);
            }
            world["needsYou"] = 0.into();
            world["line"] = "Nothing waits for you".into();
            world["panelLine"] = "Nothing waits for you".into();
        };
        let manual = |world: &mut serde_json::Value| {
            world["manual"] = true.into();
            world["interval"] = 0.into();
        };
        let mut states = [
            panel_state(PANEL, nothing_waits, None),
            panel_state(PANEL, |_| {}, picked("me")),
            panel_state(PANEL, |_| {}, picked("reviewing")),
            panel_state(PANEL, |_| {}, picked("queued")),
            panel_state(PANEL, |_| {}, picked("mine")),
            panel_state(PANEL, |_| {}, Some(PanelGo::Power)),
            panel_state(PANEL, manual, None),
            panel_state(PANEL_OFF, |_| {}, None),
        ];
        if let Some(target) = target {
            let pictures: Vec<_> = states.iter_mut().map(PanelShot::picture).collect();
            save_image(&traypictures::side_by_side(&pictures), target);
        }
    }

    pub(super) fn settings_github_scene() -> Harness<'static, App> {
        let mut harness = opened(Pane::Settings, WINDOW, settings_feed(), |app| {
            app.state.settings.section = Section::Accounts;
            look::access_checked(app);
        });
        harness.run_steps(6);
        harness
    }

    pub(super) fn settings_github(target: Option<&Path>) {
        keep(&mut settings_github_scene(), target);
    }

    pub(super) fn settings_advanced_scene() -> Harness<'static, App> {
        let mut harness = settings_at_scene(Section::General);
        harness
            .get_all_by_label("Advanced")
            .last()
            .expect("the Advanced fold")
            .scroll_to_me();
        harness.run_steps(3);
        harness
            .get_all_by_label("Advanced")
            .last()
            .expect("the Advanced fold")
            .click();
        harness.run_steps(4);
        harness.get_by_label("Update from branch").scroll_to_me();
        harness.run_steps(3);
        harness
    }

    pub(super) fn settings_advanced(target: Option<&Path>) {
        keep(&mut settings_advanced_scene(), target);
    }

    pub(super) fn settings_at_scene(section: Section) -> Harness<'static, App> {
        let mut harness = opened(Pane::Settings, WINDOW, settings_feed(), move |app| {
            app.state.settings.section = section;
        });
        harness.run_steps(6);
        harness
    }

    pub(super) fn settings_at(target: Option<&Path>, section: Section) {
        keep(&mut settings_at_scene(section), target);
    }

    pub(super) fn update_dialog(target: Option<&Path>) {
        pane(target, Pane::List, vec2(1600.0, 760.0), |app| {
            look::update_open(app);
            if let Some(line) = app.state.update.answer.as_mut() {
                line.show = UpdateShow::None;
                line.dialog.sub = line.dialog.sub.replace("st4s1k/", "acme/");
            }
        });
    }

    pub(super) fn whats_new(target: Option<&Path>) {
        pane(target, Pane::List, WINDOW, |app| {
            app.open_whats_new("v1.261.16");
        });
    }

    fn tall(target: Option<&Path>, shown: Pane, set_up: impl FnOnce(&mut App) + 'static) {
        pane(target, shown, look::TALL_SIZE, look::tall_bottom(set_up));
    }

    pub(super) fn activity(target: Option<&Path>) {
        tall(target, Pane::Activity, look::middle_closed);
    }

    pub(super) fn errors(target: Option<&Path>) {
        tall(target, Pane::Errors, look::errors_set_up);
    }

    pub(super) fn logs(target: Option<&Path>) {
        tall(target, Pane::Logs, look::middle_closed);
    }

    pub(super) fn recent(target: Option<&Path>) {
        pane(
            target,
            Pane::Recent,
            vec2(1400.0, 560.0),
            look::recent_alone,
        );
    }

    pub(super) fn review_queue(target: Option<&Path>) {
        pane(
            target,
            Pane::Queue,
            vec2(1600.0, 640.0),
            look::middle_closed,
        );
    }

    pub(super) fn cards_map(target: Option<&Path>) {
        let feed = feed(TICKETS_WORLD, REVIEWS_CARDS_WORLD);
        let mut harness = opened(Pane::Reviews, WINDOW, feed, look::middle_closed);
        harness
            .get_by_role_and_label(Role::Button, "Open Detail for api#209")
            .click();
        harness.run_steps(4);
        harness
            .query_all_by_label("Stages")
            .next()
            .expect("detail has Stages")
            .click();
        keep(&mut harness, target);
    }

    pub(super) fn header_check_menu(target: Option<&Path>) {
        let mut harness = opened(Pane::List, WINDOW, plain(), |_| {});
        harness
            .get_by_role_and_label(Role::ComboBox, "Every")
            .click();
        keep_top(&mut harness, target);
    }

    pub(super) fn header_check_steps(target: Option<&Path>) {
        let mut harness = opened(Pane::List, WINDOW, plain(), |_| {});
        harness.get_by_label_contains(" ago").click();
        keep_top(&mut harness, target);
    }

    pub(super) fn my_tickets(target: Option<&Path>) {
        pane(target, Pane::Tickets, WINDOW, |app| {
            look::open_tickets(app, &["API-31", "API-32"]);
        });
    }

    pub(super) fn my_tickets_map(target: Option<&Path>) {
        let feed = feed(STAGES_TICKETS_WORLD, REVIEWS_WORLD);
        let mut harness = opened(Pane::Tickets, WINDOW, feed, |app| {
            look::open_tickets(app, &["API-212"]);
            app.state.show = Some(Show::Stages("API-214".into()));
        });
        keep(&mut harness, target);
    }

    pub(super) fn new_ticket(target: Option<&Path>) {
        let mut harness = opened(Pane::List, vec2(1400.0, 900.0), plain(), |_| {});
        chatpictures::show_chat(&mut harness, true);
        keep(&mut harness, target);
    }

    pub(super) fn menu_bar_panel(target: Option<&Path>) {
        let mut panel = panel_state(PANEL, |_| {}, None);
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

    pub(super) fn themes(target: Option<&Path>) {
        let Some(target) = target else {
            drop(themed(&Scheme::ALL[0]));
            return;
        };
        let sheet =
            appearance::sheet_of_themes(|scheme| themed(scheme).render().expect("draw the window"));
        save_image(&sheet, target);
    }
}

#[cfg(feature = "plus")]
#[test]
fn docs_pictures() {
    fix_clock();
    let folder = std::env::var_os("PRW_PICTURES").map(PathBuf::from);
    let mut seen: BTreeMap<Vec<u8>, &str> = BTreeMap::new();
    for row in &ROWS {
        let Source::Scene(draw) = row.source else {
            continue;
        };
        let target = folder.as_ref().map(|folder| folder.join(row.path));
        draw(target.as_deref());
        if let Some(target) = target {
            assert!(target.is_file(), "{} was not drawn", row.path);
            let bytes = std::fs::read(&target)
                .unwrap_or_else(|why| panic!("could not read {}: {why}", target.display()));
            if let Some(first) = seen.insert(bytes, row.path) {
                panic!("duplicate drawn picture: {first} and {}", row.path);
            }
        }
    }
}

#[cfg(feature = "plus")]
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
            found.insert(from_root.to_string_lossy().replace('\\', "/"));
        }
    }
}

#[cfg(feature = "plus")]
#[derive(serde::Deserialize)]
struct ManifestEntry {
    version: String,
    scene: String,
    sha256: String,
}

#[cfg(feature = "plus")]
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

    let manifest_path = root.join("docs/screenshots.json");
    let manifest_text = std::fs::read_to_string(&manifest_path)
        .unwrap_or_else(|why| panic!("missing {}: {why}", manifest_path.display()));
    let manifest: BTreeMap<String, ManifestEntry> = serde_json::from_str(&manifest_text)
        .unwrap_or_else(|why| panic!("invalid {}: {why}", manifest_path.display()));
    let manifest_keys: BTreeSet<String> = manifest.keys().cloned().collect();
    let missing_in_manifest: Vec<&String> = found.difference(&manifest_keys).collect();
    let extra_in_manifest: Vec<&String> = manifest_keys.difference(&found).collect();
    assert!(
        missing_in_manifest.is_empty() && extra_in_manifest.is_empty(),
        "docs/screenshots.json mismatch: missing {missing_in_manifest:?}; extra {extra_in_manifest:?}"
    );
    for row in &ROWS {
        let entry = &manifest[row.path];
        assert!(
            matches!(entry.scene.as_str(), "app" | "standard" | "dev" | "hand"),
            "{}: invalid scene {:?}",
            row.path,
            entry.scene
        );
        assert_eq!(
            entry.scene,
            row.source.scene_kind(),
            "{}: manifest scene does not match ROWS",
            row.path
        );
        assert!(
            !entry.version.trim().is_empty(),
            "{}: version must be non-empty",
            row.path
        );
        assert!(
            !entry.sha256.trim().is_empty(),
            "{}: sha256 must be non-empty",
            row.path
        );
    }
}

#[cfg(feature = "plus")]
#[test]
fn settings_github_shows_accounts() {
    let harness = settings_github_scene();
    harness.get_by_label("GitHub access is fine. 2 repos read.");
}

#[cfg(feature = "plus")]
#[test]
fn settings_advanced_shows_open_fold() {
    let harness = settings_advanced_scene();
    harness.get_by_label("Update from branch");
}

#[cfg(feature = "plus")]
fn assert_no_appearance_error(name: &str, harness: &Harness<'static, App>) {
    assert!(
        harness
            .query_by_label_contains("Could not read your appearance settings")
            .is_none(),
        "{name} scene showed appearance read error"
    );
}

#[cfg(feature = "plus")]
#[test]
fn settings_scenes_have_no_appearance_error() {
    assert_no_appearance_error("github", &settings_github_scene());
    assert_no_appearance_error("advanced", &settings_advanced_scene());
    assert_no_appearance_error("general", &settings_at_scene(Section::General));
}

#[cfg(feature = "plus")]
#[test]
fn every_row_has_a_scene() {
    let drawn_by_hand = [
        "docs/development/architecture.png",
        "docs/how-it-works/ticket-states/states.svg",
    ];
    let without: Vec<&str> = ROWS
        .iter()
        .filter(|row| matches!(row.source, Source::Hand))
        .map(|row| row.path)
        .collect();
    assert_eq!(without, drawn_by_hand);
}

#[cfg(feature = "dev")]
pub(crate) mod developer {
    use super::*;

    pub(crate) const DEVBOARD: &str = include_str!("worlds/devboard.json");

    pub(crate) fn devboard(world: &str) -> prw_dev::Board {
        let mut read: serde_json::Value =
            serde_json::from_str(world).expect("valid devboard world fixture");
        let settings = prw_dev::reader::settings::Settings {
            auto_scale_workers: true,
            ..prw_dev::reader::settings::Settings::default()
        };
        read["settings"] = serde_json::to_value(settings).expect("serialize devboard settings");
        prw_dev::Board::new(read)
    }

    fn devboard_scene(target: Option<&Path>) {
        let mut harness = opened(Pane::Lanes, WINDOW, plain(), move |app| {
            app.frame.set_dev_tools(true);
            app.state.dev_panes.set_board(devboard(DEVBOARD));
            app.frame.open_tool(Tool::BuildUsage);
        });
        keep(&mut harness, target);
    }

    #[test]
    fn dev_pictures() {
        fix_clock();
        let folder = std::env::var_os("PRW_PICTURES").map(PathBuf::from);
        for row in &ROWS {
            if !matches!(row.source, Source::Dev) {
                continue;
            }
            let target = folder.as_ref().map(|folder| folder.join(row.path));
            devboard_scene(target.as_deref());
            if let Some(target) = target {
                assert!(target.is_file(), "{} was not drawn", row.path);
            }
        }
    }
}

#[cfg(not(feature = "plus"))]
pub(crate) mod standard {
    use super::*;

    fn standard_scene(target: Option<&Path>) -> Harness<'static, App> {
        let feed = unversioned(served(MyPrs::default(), TICKETS_WORLD, REVIEWS_CARDS_WORLD));
        let mut harness = opened(Pane::Reviews, WINDOW, feed, |app| {
            look::middle_closed(app);
            app.frame.open_tool(Tool::Usage);
        });
        harness.run_steps(4);
        keep(&mut harness, target);
        harness
    }

    #[test]
    fn standard_pictures() {
        fix_clock();
        let folder = std::env::var_os("PRW_PICTURES").map(PathBuf::from);
        let target = folder.as_ref().map(|folder| folder.join(STANDARD_PICTURE));
        let harness = standard_scene(target.as_deref());
        assert!(harness
            .query_all_by_label_contains("My PRs")
            .next()
            .is_none());
        assert!(harness
            .query_all_by_label_contains("My tickets")
            .next()
            .is_none());
        assert!(harness.query_by_label("Daily budget").is_some());
        assert!(harness.query_by_label("Builds").is_none());
        if let Some(target) = target {
            assert!(target.is_file(), "{STANDARD_PICTURE} was not drawn");
        }
    }
}
