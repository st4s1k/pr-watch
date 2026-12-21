use egui_kittest::{kittest::Queryable, Harness};
use prw_window::accounts::{Access, Accounts};
use prw_window::addrepo::SeenRepo;
use prw_window::app::App;
use prw_window::menuaction::MenuAction;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::prw::{CardAction, Prw};
use prw_window::uikit::{UiKit, UiKitState};
use std::path::PathBuf;
use std::sync::mpsc;

struct Quiet;

impl Prw for Quiet {
    fn reviews(&self) -> std::sync::mpsc::Receiver<Result<prw_window::reviews::Reviews, String>> {
        std::sync::mpsc::channel().1
    }

    fn sessions(
        &self,
        _page: usize,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::sessions::SessionsAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn session_screen(
        &self,
        _id: String,
        _since: String,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::sessions::Screen, String>> {
        std::sync::mpsc::channel().1
    }

    fn activity(
        &self,
        _ask: prw_window::activity::ActivityAsk,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::activity::ActivityAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn logs(
        &self,
        _ask: prw_window::logs::LogsAsk,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::logs::LogsAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn tickets(
        &self,
        _read: prw_window::tickets::TicketsRead,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::tickets::Tickets, String>> {
        std::sync::mpsc::channel().1
    }

    fn welcome(&self) -> std::sync::mpsc::Receiver<Result<prw_window::welcome::Welcome, String>> {
        std::sync::mpsc::channel().1
    }

    fn keys(
        &self,
    ) -> std::sync::mpsc::Receiver<Result<std::collections::BTreeMap<String, String>, String>> {
        std::sync::mpsc::channel().1
    }

    fn keep_keys(
        &self,
        _keys: std::collections::BTreeMap<String, String>,
    ) -> std::sync::mpsc::Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    fn check_now(&self) -> mpsc::Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn my_prs(&self) -> mpsc::Receiver<Result<MyPrs, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(MyPrs::default()));
        receive
    }

    fn card_action(&self, _action: CardAction) -> mpsc::Receiver<Result<String, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(String::new()));
        receive
    }

    fn seen_repos(&self) -> mpsc::Receiver<Result<Vec<SeenRepo>, String>> {
        mpsc::channel().1
    }

    fn add_repo(&self, _repo: String) -> mpsc::Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn accounts(&self) -> mpsc::Receiver<Result<Accounts, String>> {
        mpsc::channel().1
    }

    fn set_setting(&self, _key: String, _value: String) -> mpsc::Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn check_access(&self) -> mpsc::Receiver<Result<Access, String>> {
        mpsc::channel().1
    }

    fn test_jira(
        &self,
        _site: String,
        _email: String,
        _token: String,
    ) -> mpsc::Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn save_jira_login(
        &self,
        _email: String,
        _token: String,
    ) -> mpsc::Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn errors(
        &self,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::errors::ErrorsAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn acknowledge_errors(
        &self,
        _which: prw_window::errors::Acknowledge,
    ) -> std::sync::mpsc::Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    fn health(
        &self,
        _fresh: bool,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::health::Health, String>> {
        std::sync::mpsc::channel().1
    }

    fn reveal(
        &self,
        _reveal: prw_window::errors::Reveal,
    ) -> std::sync::mpsc::Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }
}

fn fresh_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("uikit")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn harness_in(name: &str) -> (Harness<'static, App>, PathBuf) {
    let dir = fresh_dir(name);
    let file = dir.join("layout.json");
    let app = App::new(file, Box::new(Quiet));
    let harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
        .with_size(eframe::egui::vec2(1400.0, 900.0))
        .with_accessibility_check(true)
        .build_eframe(|_cc| app);
    (harness, dir)
}

fn open_ui_kit(harness: &mut Harness<'static, App>) {
    harness.run();
    harness
        .state_mut()
        .menu_action(MenuAction::Show(Pane::UiKit));
    harness.run();
}

#[test]
fn view_menu_opens_ui_kit_and_shows_all_four_blocks() {
    let (mut harness, _) = harness_in("open");
    assert!(
        !harness.state().on_screen(Pane::UiKit),
        "UI kit is closed by default"
    );

    open_ui_kit(&mut harness);

    assert!(
        harness.state().on_screen(Pane::UiKit),
        "Show UI kit opens the pane"
    );
    harness.get_by_role_and_label(eframe::egui::Role::Window, "UI kit");
    assert!(harness.query_by_label("What it is").is_some());
    assert!(harness.query_by_label("Made of").is_some());
    assert!(harness.query_by_label("Part of").is_some());
    assert!(harness.query_by_label("Used in").is_some());
    assert!(harness
        .query_by_role_and_label(eframe::egui::Role::Label, "Settings")
        .is_some());
    assert!(harness.query_by_label("How it looks").is_some());
    assert!(
        harness
            .query_all_by_label_contains("None. ")
            .next()
            .is_some(),
        "a state the part cannot have shows its None. reason"
    );
}

#[test]
fn editing_a_setting_redraws_the_part_live() {
    let (mut harness, dir) = harness_in("edit");
    open_ui_kit(&mut harness);
    let before_files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();

    let field = harness.get_by_label("words (Normal)");
    field.focus();
    field.type_text(" live");
    harness.step();
    harness.step();

    assert!(
        harness.query_by_label("Check now live").is_some(),
        "the preview redraws with the edited setting text"
    );

    let after_files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert_eq!(
        before_files, after_files,
        "editing a UI kit setting writes no file"
    );
}

#[test]
fn full_width_parts_keep_setting_fields_inside_pane() {
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(1040.0, 920.0))
            .with_accessibility_check(true)
            .build_ui_state(
                |ui, state: &mut UiKitState| {
                    UiKit { state }.ui(ui);
                },
                UiKitState::new(),
            );
    harness.run();
    let max_x = harness.ctx.viewport_rect().right();

    for (part_title, field_label) in [
        ("Fold header", "title (Normal)"),
        ("Facts grid", "label (Normal)"),
    ] {
        harness
            .get_by_role_and_label(eframe::egui::Role::Button, part_title)
            .scroll_to_me();
        harness.run();
        harness
            .get_by_role_and_label(eframe::egui::Role::Button, part_title)
            .click();
        harness.run();
        let rect = harness.get_by_label(field_label).rect();
        assert!(
            rect.right() <= max_x,
            "{part_title} field `{field_label}` clipped past viewport right ({} > {max_x})",
            rect.right()
        );
    }
}

#[test]
fn view_menu_opens_ui_kit_with_usable_geometry_and_unclipped_fields() {
    let (mut harness, _) = harness_in("geometry");
    open_ui_kit(&mut harness);

    let pane_rect = harness
        .state()
        .pane_rect(Pane::UiKit)
        .expect("UI kit pane has a laid-out rect");
    assert!(
        pane_rect.width() >= 600.0,
        "UI kit opened from View should have usable width, got {} px",
        pane_rect.width()
    );

    let heading = harness.get_by_label("What it is").rect();
    assert!(
        heading.left() >= pane_rect.left()
            && heading.right() <= pane_rect.right()
            && heading.width() > 0.0,
        "UI kit right page must be visible inside pane ({heading:?} not in {pane_rect:?})"
    );

    for (part_id, part_title, field_label) in [
        ("plain-button", "Plain button", "words (Normal)"),
        ("fold-header", "Fold header", "title (Normal)"),
        ("facts-grid", "Facts grid", "label (Normal)"),
        ("week-chart", "Week chart", "used (Normal)"),
        ("area-under", "Area under line", "peak (Normal)"),
    ] {
        harness.state_mut().state.ui_kit.select(part_id);
        harness.run();
        let rect = harness.get_by_label(field_label).rect();
        assert!(
            rect.left() >= pane_rect.left()
                && rect.right() <= pane_rect.right()
                && rect.width() > 0.0,
            "{part_title} field `{field_label}` clipped outside UI kit pane ({rect:?} vs {pane_rect:?})"
        );
    }
}

#[test]
fn every_place_of_every_part_is_a_pane_title() {
    let titles: Vec<&str> = Pane::ALL.iter().map(|pane| pane.title()).collect();
    let state = UiKitState::new();
    for part in state.catalog().parts() {
        for place in part.places() {
            assert!(
                titles.contains(place),
                "{} names `{place}`, which is no pane title",
                part.id()
            );
        }
    }
}

#[test]
fn a_part_with_a_place_names_it_and_one_without_says_none_yet() {
    let (mut harness, _) = harness_in("places");
    open_ui_kit(&mut harness);
    harness
        .get_all_by_label("Plain button")
        .next()
        .unwrap()
        .click();
    harness.run();
    assert!(harness.query_by_label("My PRs, Settings").is_some());
    harness
        .get_all_by_label("Walk button")
        .next()
        .unwrap()
        .click();
    harness.run();
    assert!(harness.query_by_label("No app place yet.").is_some());
}
