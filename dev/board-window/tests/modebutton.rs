use crate::common;
use eframe::egui::{self, accesskit::Role, vec2};
use egui_kittest::kittest::Queryable;
use prw_dev::away::Away;
use prw_dev::modebutton::ModeButton;
use prw_dev::{header, Board};
use prw_ui::theme::{self, Palette};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("modebutton-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn file(&self) -> PathBuf {
        self.0.join("dev-mode.json")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn set_up(ctx: &egui::Context) {
    theme::install(ctx, &theme::SPRING_NIGHT);
    prw_dev::fonts::Fonts::install(ctx);
    egui_extras::install_image_loaders(ctx);
}

#[test]
fn away_reads_and_toggles_dev_mode_file() {
    let dir = TempDir::new("away-file");
    let away = Away { file: dir.file() };
    assert!(!away.is_away());

    away.set_mode("away").unwrap();
    assert!(away.is_away());
    assert_eq!(away.mode().as_deref(), Some("away"));

    away.set_mode("normal").unwrap();
    assert!(!away.is_away());
    assert_eq!(away.mode(), None);
}

#[test]
fn mode_button_renders_lowercase_and_toggles_file_and_state() {
    let dir = TempDir::new("toggle");
    let file = dir.file();
    let mut board = Board::new(common::saved());
    board.away_file = Some(file.clone());

    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, set_up)
        .with_size(vec2(240.0, 80.0))
        .with_pixels_per_point(2.0)
        .build_ui_state(
            |ui, b: &mut Board| {
                b.logic(ui.ctx());
                ModeButton::show(ui, b, false);
            },
            board,
        );
    harness.run_steps(3);
    harness
        .get_by_role_and_label(Role::Button, "normal")
        .click();
    harness.run_steps(3);

    assert!(harness.state().snap.away);
    assert!(Away { file: file.clone() }.is_away());
    harness.get_by_role_and_label(Role::Button, "away").click();
    harness.run_steps(3);

    assert!(!harness.state().snap.away);
    assert!(!Away { file }.is_away());
    assert!(harness
        .query_by_role_and_label(Role::Button, "normal")
        .is_some());
}

#[test]
fn standalone_header_shows_mode_toggle_and_accounts_for_width() {
    let mut r = common::saved();
    r["away"] = json!(true);
    let mut board = Board::new(r);
    let dir = TempDir::new("header");
    board.away_file = Some(dir.file());

    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, set_up)
        .with_size(vec2(1200.0, 80.0))
        .with_pixels_per_point(2.0)
        .build_ui_state(
            |ui, b: &mut Board| {
                b.logic(ui.ctx());
                header::Header::show(ui, b);
            },
            board,
        );
    harness.run_steps(3);
    assert!(harness
        .query_by_role_and_label(Role::Button, "away")
        .is_some());
}

#[test]
fn mode_button_contrast_passes_in_light_and_dark_themes() {
    let light = Palette::spring_d2();
    for palette in [&light, &theme::SPRING_NIGHT] {
        for away in [false, true] {
            let on_chrome = ModeButton::colour(away, palette, true);
            assert!(
                theme::contrast(on_chrome, palette.chrome) >= 4.5,
                "chrome contrast too low for away={away}: {}",
                theme::contrast(on_chrome, palette.chrome)
            );
            let on_surface = ModeButton::colour(away, palette, false);
            assert!(
                theme::contrast(on_surface, palette.bg) >= 4.5,
                "surface contrast too low for away={away}: {}",
                theme::contrast(on_surface, palette.bg)
            );
        }
    }
}
