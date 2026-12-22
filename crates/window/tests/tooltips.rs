use crate::common;

use eframe::egui;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;

use prw_window::chat::{Activity, CommandTrace};
use prw_window::chatactivity::ActivityView;
use prw_window::checksteps::CheckSteps;
use prw_window::panel::{PanelCheck, PanelLine, PanelSpan, PanelStep};
use prw_window::presetsection::PresetsSection;
use prw_window::repostool::{RefRow, Refs, ReposAnswer, ReposState};
use std::sync::Arc;

const LONG: &str = "architecture: skipped: reading architecture took over eight seconds and the answer was cut to stay on time for the whole check";
const COMMAND: &str = "cargo nextest run -p prw-window --no-fail-fast --features plus,dev -E 'test(/^long::/)' --status-level all";
const PRESET: &str = "a-preset-with-a-very-long-name-that-cannot-fit-in-its-column-at-all";
const PATH: &str = "/Users/someone/work/decisions-and-more";

fn builder<S>(width: f32) -> egui_kittest::HarnessBuilder<S> {
    prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(width, 300.0))
}

fn check() -> PanelCheck {
    PanelCheck {
        steps: vec![PanelStep {
            name: "Read GitHub".into(),
            state: "done".into(),
            lines: vec![PanelLine {
                text: LONG.into(),
                amber: true,
                bar: Some(PanelSpan {
                    from: 0.1,
                    to: 0.9,
                    slow: true,
                }),
            }],
            ..PanelStep::default()
        }],
        ..PanelCheck::default()
    }
}

#[test]
fn a_cut_check_line_shows_one_tooltip() {
    let check = check();
    let mut harness = builder(380.0).build_ui(move |ui| {
        CheckSteps {
            check: &check,
            press: prw_window::checksteps::CheckPress::Ready,
        }
        .ui(ui);
    });
    harness.run();
    let nodes = harness.get_all_by_label_contains("architecture: skipped");
    assert_eq!(nodes.count(), 1, "the line, before any hover");
    harness
        .get_by_label_contains("architecture: skipped")
        .hover();
    harness.run_steps(6);
    assert_eq!(
        harness
            .get_all_by_label_contains("architecture: skipped")
            .count(),
        2,
        "the line and one tooltip"
    );
}

#[test]
fn a_cut_command_shows_one_tooltip() {
    let activity = Activity {
        commands: vec![CommandTrace {
            command: COMMAND.into(),
            failed: false,
        }],
        ..Activity::default()
    };
    let mut harness = builder(300.0).build_ui(move |ui| {
        ActivityView {
            activity: &activity,
        }
        .done_fold(ui, true);
    });
    harness.run();
    harness.get_by_label_contains("cargo nextest").hover();
    harness.run_steps(6);
    assert_eq!(
        harness.get_all_by_label_contains("cargo nextest").count(),
        2,
        "the command and one tooltip"
    );
}

fn presets(name: &str) -> Harness<'static, ReposState> {
    let mut state = ReposState::default();
    state.feed.answer = Some(Arc::new(ReposAnswer {
        refs: Refs {
            rows: vec![RefRow {
                name: name.into(),
                path: PATH.into(),
                ..RefRow::default()
            }],
            ..Refs::default()
        },
        ..ReposAnswer::default()
    }));
    builder(420.0).build_ui_state(
        |ui, state: &mut ReposState| {
            PresetsSection { state }.refs(ui, &mut Vec::new());
        },
        state,
    )
}

fn texts_with(harness: &Harness<'static, ReposState>, part: &str) -> Vec<String> {
    harness
        .get_all_by_role(egui::Role::Label)
        .filter_map(|node| node.accesskit_node().value())
        .filter(|text| text.contains(part))
        .collect()
}

#[test]
fn a_cut_preset_name_shows_one_tooltip_with_its_name_and_path() {
    let mut harness = presets(PRESET);
    harness.run();
    harness
        .get_by_role_and_label(egui::Role::Label, PRESET)
        .hover();
    harness.run_steps(6);
    assert_eq!(
        texts_with(&harness, PRESET),
        vec![PRESET.to_string(), format!("{PRESET}\n{PATH}")],
        "the name, then one tooltip with the name and the path"
    );
}

#[test]
fn an_uncut_preset_name_shows_its_path_only() {
    let mut harness = presets("short");
    harness.run();
    harness
        .get_by_role_and_label(egui::Role::Label, "short")
        .hover();
    harness.run_steps(6);
    assert_eq!(texts_with(&harness, PATH), vec![PATH.to_string()]);
}

fn folder() -> Option<std::path::PathBuf> {
    std::env::var_os("PRW_PICTURES").map(std::path::PathBuf::from)
}

fn save<S>(harness: &mut Harness<'static, S>, folder: &std::path::Path, name: &str) {
    std::fs::create_dir_all(folder).unwrap();
    harness
        .render()
        .expect("draw the hover")
        .save(folder.join(name))
        .expect("save the picture");
}

#[test]
fn tooltip_pictures() {
    let Some(folder) = folder() else { return };
    let check = check();
    let mut steps = builder(380.0).build_ui(move |ui| {
        CheckSteps {
            check: &check,
            press: prw_window::checksteps::CheckPress::Ready,
        }
        .ui(ui);
    });
    steps.run();
    steps.get_by_label_contains("architecture: skipped").hover();
    steps.run_steps(6);
    save(&mut steps, &folder, "cut-check-line.png");
    let mut cut = presets(PRESET);
    cut.run();
    cut.get_by_role_and_label(egui::Role::Label, PRESET).hover();
    cut.run_steps(6);
    save(&mut cut, &folder, "cut-preset-name.png");
}
