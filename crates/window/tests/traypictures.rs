use crate::panelled;

use eframe::egui;
use egui_kittest::Harness;
use image::{imageops, RgbaImage};
use num_traits::ToPrimitive;
use prw_window::menuicon::{Badge, IconLook, Ink, MenuIcon};
use prw_window::panelstate::{PanelGo, PanelState};
use prw_window::panelview::PanelView;
use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

const WORLD: &str = include_str!("worlds/panel.json");
const OFF: &str = include_str!("worlds/panel-off.json");

pub(crate) struct PanelShot {
    harness: Harness<'static>,
    height: Rc<Cell<f32>>,
}

impl PanelShot {
    pub(crate) fn new(world: &str, go: Option<PanelGo>) -> PanelShot {
        Self::in_theme(&prw_ui::theme::SPRING_NIGHT, world, go)
    }

    pub(crate) fn in_theme(
        palette: &'static prw_ui::theme::Palette,
        world: &str,
        go: Option<PanelGo>,
    ) -> PanelShot {
        let (prw, _) = panelled::Panelled::new(&[world]);
        let mut state = PanelState::default();
        state.poll(&prw, 0.0);
        state.poll(&prw, 0.0);
        if let Some(go) = go {
            state.go(go, &prw);
        }
        let height = Rc::new(Cell::new(0.0f32));
        let measured = Rc::clone(&height);
        let mut harness = prw_ui::kit_harness::builder(palette, crate::common::setup)
            .with_size(egui::vec2(300.0, 640.0))
            .with_render_cursor(false)
            .build_ui(move |ui| {
                PanelView::show(ui, &state, false);
                measured.set(ui.min_rect().height());
            });
        harness.run_steps(6);
        PanelShot { harness, height }
    }

    pub(crate) fn picture(&mut self) -> RgbaImage {
        let full = self.harness.render().expect("draw the panel");
        let scale = full.width().to_f32().unwrap_or_default() / 300.0;
        let high = (self.height.get() * scale)
            .ceil()
            .to_u32()
            .unwrap_or(u32::MAX)
            .min(full.height());
        imageops::crop_imm(&full, 0, 0, full.width(), high).to_image()
    }
}

pub(crate) fn side_by_side(panels: &[RgbaImage]) -> RgbaImage {
    let pad = 24u32;
    let width = panels.iter().map(image::ImageBuffer::width).sum::<u32>()
        + pad * (u32::try_from(panels.len()).unwrap_or(u32::MAX) + 1);
    let tallest = panels.iter().map(image::ImageBuffer::height).max();
    let height = tallest.unwrap_or_default() + pad * 2;
    let mut sheet = RgbaImage::from_pixel(width, height, image::Rgba([22, 24, 30, 255]));
    let mut x = pad;
    for panel in panels {
        imageops::overlay(&mut sheet, panel, i64::from(x), i64::from(pad));
        x += panel.width() + pad;
    }
    sheet
}

#[test]
fn menu_panel_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let sheet = side_by_side(&[
        PanelShot::in_theme(&prw_ui::theme::SPRING_NIGHT, WORLD, None).picture(),
        PanelShot::in_theme(&prw_ui::themes::LIGHT, WORLD, None).picture(),
        PanelShot::new(OFF, None).picture(),
        PanelShot::new(WORLD, Some(PanelGo::Power)).picture(),
    ]);
    std::fs::create_dir_all(&folder).unwrap();
    sheet
        .save(Path::new(&folder).join("menu-panel.png"))
        .unwrap();
}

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

fn over_bar(icon: &RgbaImage, bar: [u8; 4], to: u32) -> RgbaImage {
    let mut cell = RgbaImage::from_pixel(icon.width(), icon.height(), image::Rgba(bar));
    imageops::overlay(&mut cell, icon, 0, 0);
    imageops::resize(&cell, to, to, imageops::FilterType::Nearest)
}

#[test]
fn tray_icon_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let side = 72;
    let (light, dark) = ([236, 236, 238, 255], [44, 44, 48, 255]);
    let ours = |look: &IconLook, ink: Ink| {
        let rgba = MenuIcon::rgba(look, ink, side).expect("draw the icon");
        RgbaImage::from_raw(side, side, rgba).expect("a square of pixels")
    };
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
        cells.push((
            format!("{name}: light bar"),
            over_bar(&ours(look, Ink::Dark), light, cell),
        ));
        let on_dark = if MenuIcon::template(look) {
            tinted(&ours(look, Ink::Dark))
        } else {
            ours(look, Ink::Light)
        };
        cells.push((format!("{name}: dark bar"), over_bar(&on_dark, dark, cell)));
    }
    let pad = 16u32;
    let columns = 2u32;
    let rows = u32::try_from(names.len()).unwrap_or(u32::MAX);
    let width = pad + columns * (cell + pad);
    let height = pad + rows * (cell + pad);
    let mut sheet = RgbaImage::from_pixel(width, height, image::Rgba([22, 24, 30, 255]));
    for (n, (_, image)) in cells.iter().enumerate() {
        let n = u32::try_from(n).unwrap_or(u32::MAX);
        let (col, row) = (n % columns, n / columns);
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
