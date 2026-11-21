// The window's pictures, drawn headless by egui_kittest. With `PRW_PICTURES=<folder>` it writes `frame.png` (the
// default layout, three panes docked, one split and one tabbed) and `ui-kit.png` (Plain button, Table parts and
// Dropdown in their five states). Without it nothing is drawn, so a plain test run opens no GPU and writes nothing.
// Dark only: Spring Night is the one theme until Part 13 adds light palettes.
use egui_kittest::Harness;
use image::RgbaImage;
use prw_window::app::App;
use prw_window::prw::Prw;
use prw_window::uikit::{UiKit, UiKitState};
use prw_window::window::Window;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

/// A `prw` that is never asked
struct Quiet;

impl Prw for Quiet {
    fn check_now(&self) -> Receiver<String> {
        mpsc::channel().1
    }
}

#[test]
fn frame_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("look-layout.json");
    let _ = std::fs::remove_file(&layout);
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1600.0, 900.0))
        .with_context_setup(Window::setup)
        .build_eframe(|_cc| App::new(layout, Box::new(Quiet)));
    harness.run();
    let image = harness.render().expect("draw the window");
    std::fs::create_dir_all(&folder).unwrap();
    image.save(Path::new(&folder).join("frame.png")).unwrap();
}

/// Renders the UI kit pane for one part (Spring Night dark only; light palettes arrive in Part 13).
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
    let shots: Vec<RgbaImage> = ["plain-button", "table-parts", "dropdown"]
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
