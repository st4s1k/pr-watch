use crate::common;

use common::fixed::{Fixed, WORLD};
use common::windowed::{drawn_window, save_window, window_served};
use egui_kittest::Harness;
use prw_ui::theme;
use prw_ui::themes::Mode;
use prw_window::app::App;
use prw_window::appearance::Appearance;
use prw_window::myprs::MyPrs;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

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
        source: Source::Missing,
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
        source: Source::Missing,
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
        source: Source::Missing,
    },
    Row {
        path: "docs/install/setup-wizard.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/activity/activity.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/cards/cards-map.png",
        source: Source::Missing,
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
        source: Source::Missing,
    },
    Row {
        path: "docs/using/header/header-check-menu.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/header/header-check-steps.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/header/header.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/logs/logs.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/menu-bar-panel/menu-bar-panel-states.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/menu-bar-panel/menu-bar-panel.png",
        source: Source::Missing,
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
        source: Source::Missing,
    },
    Row {
        path: "docs/using/my-tickets-map.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/my-tickets.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/new-ticket.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/phone/phone.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/recent/recent.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/repos/repos.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/review-queue/review-queue.png",
        source: Source::Missing,
    },
    Row {
        path: "docs/using/themes/themes.png",
        source: Source::Missing,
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
        source: Source::Missing,
    },
    Row {
        path: "docs/using/window.png",
        source: Source::Missing,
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

fn spring_night(harness: &mut Harness<'static, App>) {
    let look = Appearance {
        mode: Mode::Dark,
        dark: "springnight".into(),
        ..Appearance::default()
    };
    harness.state_mut().keep_look(look.clone());
    theme::install(&harness.ctx, look.shown(None).palette);
    harness.run_steps(4);
}

fn fix_clock() {
    prw_types::clock::fix("2026-11-23T14:46:00Z");
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
}

fn dashboard_all(target: Option<&Path>) {
    let data = world();
    let first = data.band.cards.first().map(|card| card.key.clone());
    let mut harness = drawn_window(unversioned(window_served(data)), first);
    spring_night(&mut harness);
    if let Some(target) = target {
        save_window(&mut harness, target);
    }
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
