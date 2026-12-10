use egui::{vec2, Color32};
use egui_kittest::Harness;
use prw_ui::icons::Icon;

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "macOS only: needs a GPU")]
fn dev_tab_icons_paint_ink() {
    let icons = [
        Icon::Gauge,
        Icon::List,
        Icon::Bug,
        Icon::Terminal,
        Icon::Notebook,
        Icon::Magnifier,
        Icon::Bell,
        Icon::DevChat,
    ];
    for icon in icons {
        let mut harness = Harness::builder()
            .with_size(vec2(32.0, 32.0))
            .build_ui(move |ui| {
                egui_extras::install_image_loaders(ui.ctx());
                let rect = egui::Rect::from_min_size(egui::pos2(4.0, 4.0), vec2(24.0, 24.0));
                icon.paint(ui, rect, Color32::WHITE);
            });
        harness.run_steps(4);
        let image = harness.render().expect("render icon");
        let bg = *image.get_pixel(0, 0);
        let ink = image.pixels().filter(|p| **p != bg).count();
        assert!(ink > 10, "{icon:?} painted only {ink} pixels");
    }
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "macOS only: needs a GPU")]
fn dev_chat_icon_paints_more_ink_than_comment() {
    let paint_ink = |icon: Icon| -> usize {
        let mut harness = Harness::builder()
            .with_size(vec2(32.0, 32.0))
            .build_ui(move |ui| {
                egui_extras::install_image_loaders(ui.ctx());
                let rect = egui::Rect::from_min_size(egui::pos2(4.0, 4.0), vec2(24.0, 24.0));
                icon.paint(ui, rect, Color32::WHITE);
            });
        harness.run_steps(4);
        let image = harness.render().expect("render icon");
        let bg = *image.get_pixel(0, 0);
        image.pixels().filter(|p| **p != bg).count()
    };
    let comment_ink = paint_ink(Icon::Comment);
    let dev_chat_ink = paint_ink(Icon::DevChat);
    assert!(
        dev_chat_ink > comment_ink,
        "DevChat ({dev_chat_ink} px) should paint more ink than Comment ({comment_ink} px)"
    );
}
