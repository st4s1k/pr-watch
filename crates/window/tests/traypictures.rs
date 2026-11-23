#![allow(clippy::disallowed_methods)]
// The menu-bar icon's pictures (part 33), drawn headless by egui_kittest. With `PRW_PICTURES=<folder>` it writes `tray-icon.png`
// (each look of the icon, made from the SVG, beside today's template from app/Icon.swift: a light menu bar with the Swift
// icon and ours, and a dark one with ours) and `menu-panel.png` (the panel on a working day, shut down, and asking before
// Shut down). Without it nothing is drawn, so a plain test run opens no GPU and writes nothing. Dark only: Spring Night is the
// one theme until part 37.
#[path = "common/panelled.rs"]
mod panelled;
#[cfg(target_os = "macos")]
#[path = "common/swifticon.rs"]
mod swifticon;

use eframe::egui;
use egui_kittest::Harness;
use image::{imageops, RgbaImage};
use prw_window::menuicon::{Badge, IconLook, Ink, MenuIcon};
use prw_window::panelstate::{PanelGo, PanelState};
use prw_window::panelview::PanelView;
use prw_window::window::Window;
use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

const WORLD: &str = include_str!("worlds/panel.json");
const OFF: &str = include_str!("worlds/panel-off.json");

/// The panel over `world`, `go` pressed first when there is one, as the picture of the panel's window: a state, the harness that
/// drew it and its height in points.
fn panel_picture(world: &str, go: Option<PanelGo>) -> RgbaImage {
    let (prw, _) = panelled::Panelled::new(&[world]);
    let mut state = PanelState::default();
    state.poll(&prw, 0.0);
    state.poll(&prw, 0.0);
    if let Some(go) = go {
        state.go(go, &prw);
    }
    let height = Rc::new(Cell::new(0.0f32));
    let measured = height.clone();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(300.0, 640.0))
        .with_context_setup(Window::setup)
        .with_render_cursor(false)
        .build_ui(move |ui| {
            PanelView::show(ui, &state, false);
            measured.set(ui.min_rect().height());
        });
    harness.run_steps(6);
    let full = harness.render().expect("draw the panel");
    let scale = full.width() as f32 / 300.0;
    let high = ((height.get() * scale).ceil() as u32).min(full.height());
    imageops::crop_imm(&full, 0, 0, full.width(), high).to_image()
}

#[test]
fn menu_panel_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let panels = [
        panel_picture(WORLD, None),
        panel_picture(OFF, None),
        panel_picture(WORLD, Some(PanelGo::Power)),
    ];
    let pad = 24u32;
    let width = panels.iter().map(|p| p.width()).sum::<u32>() + pad * (panels.len() as u32 + 1);
    let height = panels.iter().map(|p| p.height()).max().unwrap() + pad * 2;
    let mut sheet = RgbaImage::from_pixel(width, height, image::Rgba([22, 24, 30, 255]));
    let mut x = pad;
    for panel in &panels {
        imageops::overlay(&mut sheet, panel, i64::from(x), i64::from(pad));
        x += panel.width() + pad;
    }
    std::fs::create_dir_all(&folder).unwrap();
    sheet
        .save(Path::new(&folder).join("menu-panel.png"))
        .unwrap();
}

/// The looks of the icon, by the names `app/Icon.swift`'s driver draws them under.
fn looks() -> [(&'static str, IconLook); 6] {
    let off = Some(Badge::Off);
    [
        ("plain", IconLook::default()),
        (
            "off",
            IconLook {
                badge: off,
                dot: false,
                grey: false,
            },
        ),
        (
            "dot",
            IconLook {
                badge: None,
                dot: true,
                grey: false,
            },
        ),
        (
            "both",
            IconLook {
                badge: off,
                dot: true,
                grey: false,
            },
        ),
        (
            "off-grey",
            IconLook {
                badge: off,
                dot: false,
                grey: true,
            },
        ),
        (
            "dot-grey",
            IconLook {
                badge: None,
                dot: true,
                grey: true,
            },
        ),
    ]
}

/// A picture of an icon at 72 px, over a menu bar of `bar`, enlarged to `to` px.
fn over_bar(icon: &RgbaImage, bar: [u8; 4], to: u32) -> RgbaImage {
    let mut cell = RgbaImage::from_pixel(icon.width(), icon.height(), image::Rgba(bar));
    imageops::overlay(&mut cell, icon, 0, 0);
    imageops::resize(&cell, to, to, imageops::FilterType::Nearest)
}

#[cfg(target_os = "macos")]
#[test]
fn tray_icon_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let work = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("prw-tray-picture-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).unwrap();
    let today = swifticon::draw(&work);
    let _ = std::fs::remove_dir_all(&work);
    let side = swifticon::SIDE;
    let (light, dark) = ([236, 236, 238, 255], [44, 44, 48, 255]);
    let ours = |look: &IconLook, ink: Ink| {
        let rgba = MenuIcon::rgba(look, ink, side).expect("draw the icon");
        RgbaImage::from_raw(side, side, rgba).expect("a square of pixels")
    };
    // the icon on a dark bar: a template is tinted white by the menu bar
    let tinted = |image: &RgbaImage| {
        let mut out = image.clone();
        for pixel in out.pixels_mut() {
            pixel[0] = 255;
            pixel[1] = 255;
            pixel[2] = 255;
        }
        out
    };
    let cell = 144u32;
    let names = looks();
    let mut cells: Vec<(String, RgbaImage)> = Vec::new();
    for (name, look) in &names {
        let swift = today
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, image)| image)
            .unwrap();
        cells.push((format!("{name}: today"), over_bar(swift, light, cell)));
        cells.push((
            format!("{name}: ours"),
            over_bar(&ours(look, Ink::Dark), light, cell),
        ));
        let on_dark = if MenuIcon::template(look) {
            tinted(&ours(look, Ink::Dark))
        } else {
            ours(look, Ink::Light)
        };
        cells.push((
            format!("{name}: ours, dark bar"),
            over_bar(&on_dark, dark, cell),
        ));
    }
    let pad = 16u32;
    let columns = 3u32;
    let rows = names.len() as u32;
    let width = pad + columns * (cell + pad);
    let height = pad + rows * (cell + pad);
    let mut sheet = RgbaImage::from_pixel(width, height, image::Rgba([22, 24, 30, 255]));
    for (n, (_, image)) in cells.iter().enumerate() {
        let (col, row) = (n as u32 % columns, n as u32 / columns);
        imageops::overlay(
            &mut sheet,
            image,
            i64::from(pad + col * (cell + pad)),
            i64::from(pad + row * (cell + pad)),
        );
    }
    std::fs::create_dir_all(&folder).unwrap();
    sheet
        .save(Path::new(&folder).join("tray-icon.png"))
        .unwrap();
}
