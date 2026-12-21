use crate::common;

use common::fixed::Fixed;
use common::watching::{update_world, window, Watching};
use eframe::egui::Role;
use egui_kittest::{kittest::Queryable, Harness};
use prw_window::app::App;
use prw_window::framelayout::FrameLayout;
use prw_window::icon::AppIcon;
use prw_window::mainview::MainView;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::panel::PanelAnswer;
use prw_window::settings::Section;
use prw_window::updateline::Show;
use prw_window::welcome::{MissingRow, Welcome};
use std::path::PathBuf;
use std::sync::Arc;

fn temp_layout(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("editions");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(format!("{}-{name}.json", std::process::id()));
    let _ = std::fs::remove_file(&file);
    file
}

fn fixed_harness(
    name: &str,
    fixed: Fixed,
) -> (Harness<'static, App>, Arc<std::sync::Mutex<Vec<String>>>) {
    let calls = Arc::clone(&fixed.calls);
    let layout = temp_layout(name);
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, common::setup)
        .with_size(eframe::egui::vec2(1400.0, 900.0))
        .with_accessibility_check(true)
        .build_eframe(move |_cc| App::new(layout, Box::new(fixed)));
    harness.run_steps(4);
    (harness, calls)
}

#[test]
fn mainview_reviews_only_without_plus() {
    let views = MainView::shown(true, true);
    let layout = FrameLayout::default();
    if cfg!(feature = "plus") {
        assert!(views.contains(&MainView::MyPrs));
        assert!(views.contains(&MainView::MyTickets));
        assert_eq!(layout.view, MainView::MyPrs);
        assert!(Pane::List.in_view_menu(true));
        assert!(Pane::Tickets.in_view_menu(true));
        assert_eq!(Section::visible().len(), 8);
        assert!(Section::visible().contains(&Section::Accounts));
        assert!(Section::visible().contains(&Section::MyPrs));
        assert!(Section::visible().contains(&Section::Tickets));
    } else {
        assert_eq!(views, [MainView::Reviews]);
        assert_eq!(layout.view, MainView::Reviews);
        assert!(!Pane::List.in_view_menu(true));
        assert!(!Pane::Tickets.in_view_menu(true));
        assert_eq!(Section::visible().len(), 6);
        assert!(Section::visible().contains(&Section::Accounts));
        assert!(!Section::visible().contains(&Section::MyPrs));
        assert!(!Section::visible().contains(&Section::Tickets));
    }
}

#[test]
fn status_bar_hides_my_prs_without_plus() {
    let (prw, _) = Watching::new();
    let harness = window("editions-status.json", prw);
    assert!(harness
        .query_all_by_label_contains("PR reviews:")
        .next()
        .is_some());
    if cfg!(feature = "plus") {
        assert!(harness
            .query_all_by_label_contains("My PRs:")
            .next()
            .is_some());
    } else {
        assert!(harness
            .query_all_by_label_contains("My PRs:")
            .next()
            .is_none());
    }
}

#[test]
fn welcome_skips_jira_without_plus() {
    let mut fixed = Fixed::new(MyPrs::default(), "{}", "{}");
    fixed.welcome = Some(Welcome {
        rows: vec![
            MissingRow {
                key: "repo".into(),
                title: "No repo is watched".into(),
                say: "Add a repo so PR Watch has PRs to watch.".into(),
                button: "Add repo".into(),
                ..MissingRow::default()
            },
            MissingRow {
                key: "jira".into(),
                title: "Jira: no login saved".into(),
                say: "Tickets stay hidden until you save your Jira login.".into(),
                button: "Open Settings › Jira".into(),
                ..MissingRow::default()
            },
        ],
    });
    let (mut harness, _) = fixed_harness("welcome", fixed);
    harness.state_mut().focus_pane(Pane::Welcome);
    harness.run_steps(4);

    assert!(harness.query_by_label("No repo is watched").is_some());
    if cfg!(feature = "plus") {
        assert!(harness.query_by_label("Jira: no login saved").is_some());
    } else {
        assert!(harness.query_by_label("Jira: no login saved").is_none());
    }
}

#[test]
fn usage_pane_active_without_plus() {
    let (prw, _) = Watching::new();
    let mut harness = window("editions-usage.json", prw);
    harness.state_mut().focus_pane(Pane::Usage);
    harness.run_steps(6);

    assert!(harness
        .query_all_by_label_contains("PR Watch may use")
        .next()
        .is_some());
    assert!(harness
        .query_all_by_label_contains("Stop PR Watch when I'm at")
        .next()
        .is_some());
    assert!(harness.query_all_by_label("Week").next().is_some());
}

#[test]
fn safety_net_banner_shows_only_when_plus_and_not_dismissed() {
    let base_panel =
        || serde_json::from_str::<PanelAnswer>(include_str!("worlds/panel.json")).unwrap();
    let mut clean = Fixed::new(MyPrs::default(), "{}", "{}");
    clean.panel = Some(base_panel());
    let (clean_harness, _) = fixed_harness("banner-clean", clean);
    assert!(clean_harness
        .query_by_label("Install PR Watch Plus")
        .is_none());

    let mut flagged = Fixed::new(MyPrs::default(), "{}", "{}");
    flagged.panel = Some(PanelAnswer {
        plus_migration: Some(true),
        ..base_panel()
    });
    let (mut harness, calls) = fixed_harness("banner-shown", flagged);
    harness.get_by_label(
        "My PRs and Jira tickets moved to PR Watch Plus. Your settings and data are safe.",
    );
    harness.get_by_label("Install PR Watch Plus");
    harness.get_by_label("Keep reviews only").click();
    harness.run_steps(4);

    assert!(calls
        .lock()
        .unwrap()
        .iter()
        .any(|call| call == "POST /api/action migration-plus-dismiss"));
}

#[test]
fn bridge_update_dialog_offers_plus_and_reviews_only() {
    let (prw, seen) = Watching::new();
    let mut line = update_world();
    line.show = Show::Button;
    line.why = None;
    line.migrate_to_plus = true;
    let mut harness = window(
        "editions-bridge-dialog.json",
        prw.update_answers(vec![Ok(line)]),
    );
    harness.run_steps(4);
    harness
        .get_by_role_and_label(Role::Button, "Update")
        .click();
    harness.run_steps(6);

    harness.get_by_role_and_label(Role::Button, "Switch to PR Watch (reviews only)");
    harness
        .get_by_role_and_label(Role::Button, "Update to PR Watch Plus")
        .click();
    harness.run_steps(6);

    assert_eq!(
        seen.lock().unwrap().update_editions,
        vec![Some("plus".into())]
    );
}

#[test]
fn icon_plus_distinct_svg() {
    assert_ne!(AppIcon::PLUS_SVG, AppIcon::SVG);
    #[cfg(feature = "dev")]
    {
        assert_ne!(AppIcon::PLUS_SVG, AppIcon::DEV_SVG);
        assert_eq!(AppIcon::active_svg(), AppIcon::DEV_SVG);
    }
    #[cfg(all(feature = "plus", not(feature = "dev")))]
    assert_eq!(AppIcon::active_svg(), AppIcon::PLUS_SVG);
    #[cfg(not(feature = "plus"))]
    assert_eq!(AppIcon::active_svg(), AppIcon::SVG);
    assert!(AppIcon::render_rgba(AppIcon::PLUS_SVG, 64).is_ok());
}

#[test]
fn install_plus_banner_guards_in_flight_shows_progress_and_surfaces_error() {
    let base_panel =
        serde_json::from_str::<PanelAnswer>(include_str!("worlds/panel.json")).unwrap();
    let (mut fixed, held) = Fixed::new(MyPrs::default(), "{}", "{}").holding_install_plus();
    fixed.panel = Some(PanelAnswer {
        plus_migration: Some(true),
        ..base_panel
    });
    let (mut harness, calls) = fixed_harness("banner-install-guard", fixed);

    harness.get_by_label("Install PR Watch Plus").click();
    harness.run_steps(4);

    assert_eq!(
        calls
            .lock()
            .unwrap()
            .iter()
            .filter(|call| *call == "POST /api/update/plus")
            .count(),
        1
    );
    harness.get_by_label("Installing PR Watch Plus\u{2026}");
    assert!(
        harness.query_by_label("Install PR Watch Plus").is_none(),
        "button must stay hidden/disabled while install_plus is in flight"
    );
    assert!(
        harness.query_by_label("Keep reviews only").is_none(),
        "dismiss must be guarded while install_plus is in flight"
    );

    let sender = held.lock().unwrap().pop().expect("held sender");
    let _ = sender.send(Err("download failed".into()));
    harness.run_steps(4);

    harness.get_by_label("download failed");
    harness.get_by_label("Install PR Watch Plus");
    harness.get_by_label("Keep reviews only");
}
