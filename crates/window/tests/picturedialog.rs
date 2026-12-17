use eframe::egui::{vec2, ImageSource};
use egui_kittest::kittest::Queryable;
use prw_window::picturedialog::PictureDialog;
use std::io::Cursor;

fn png_bytes(width: u32, height: u32) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(width, height, image::Rgba([40, 80, 120, 255]));
    let mut bytes = Vec::new();
    img.write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .unwrap();
    bytes
}

fn header_width(width: u32, height: u32, uri: &'static str) -> f32 {
    let slot = Some(PictureDialog {
        name: "shot.png".into(),
        source: ImageSource::Bytes {
            uri: uri.into(),
            bytes: png_bytes(width, height).into(),
        },
    });
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(vec2(1400.0, 900.0))
            .build_ui_state(
                |ui, state: &mut Option<PictureDialog>| {
                    PictureDialog::show(ui.ctx(), state);
                },
                slot,
            );
    harness.run_steps(6);
    let title = harness
        .get_by_role_and_label(eframe::egui::accesskit::Role::Label, "shot.png")
        .rect();
    let close = harness.get_by_label("Close the picture").rect();
    close.right() - title.left()
}

#[test]
fn narrow_image_modal_hugs_image_width() {
    let span = header_width(320, 200, "bytes://picture-dialog-narrow.png");
    assert!(
        (300.0..=360.0).contains(&span),
        "expected modal header width near 320 pt, got {span}"
    );
}

#[test]
fn tiny_image_modal_keeps_title_floor() {
    let span = header_width(80, 80, "bytes://picture-dialog-tiny.png");
    assert!(
        (240.0..=280.0).contains(&span),
        "expected modal header width near 260 pt floor, got {span}"
    );
}
