#![allow(clippy::disallowed_methods)]
// The window's pictures, drawn headless by egui_kittest. With `PRW_PICTURES=<folder>` it writes `frame.png` (the
// default layout, three panes docked, one split and one tabbed), `ui-kit.png` (Plain button, Table parts and
// Dropdown in their five states), and `icon.png` (the 512 px SVG icon beside today's app/Icon.swift icon).
// Without it nothing is drawn, so a plain test run opens no GPU and writes nothing.
// Dark only: Spring Night is the one theme until Part 13 adds light palettes.
use egui_kittest::Harness;
use image::{Rgba, RgbaImage};
use prw_window::app::App;
use prw_window::icon::AppIcon;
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
