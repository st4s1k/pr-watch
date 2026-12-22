use super::fixed::{Fixed, REVIEWS_WORLD, TICKETS_WORLD, WORLD};
use eframe::egui::vec2;
use egui_kittest::Harness;
use image::RgbaImage;
use prw_ui::theme;
use prw_ui::themes::Mode;
use prw_window::app::App;
use prw_window::appearance::Appearance;
use prw_window::myprs::MyPrs;
use prw_window::panel::PanelAnswer;
use std::path::Path;

pub fn served(prs: MyPrs, tickets: &'static str, reviews: &'static str) -> Fixed {
    let mut feed = Fixed::new(prs, tickets, reviews);
    let panel = serde_json::from_str::<PanelAnswer>(include_str!("../worlds/panel.json"));
    feed.panel = Some(panel.expect("valid panel world fixture"));
    feed
}

pub fn window_served(prs: MyPrs) -> Fixed {
    served(prs, TICKETS_WORLD, REVIEWS_WORLD)
}

pub fn drawn_window(feed: Fixed, selected: Option<String>) -> Harness<'static, App> {
    let layout = super::fresh("windowed.json");
    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, super::setup)
        .with_size(vec2(1600.0, 900.0))
        .with_render_cursor(false)
        .build_eframe(move |_cc| {
            let mut app = App::new(layout, Box::new(feed));
            if selected.is_some() {
                app.frame.open_tool(prw_window::tool::Tool::Detail);
            }
            app.state.selected = selected;
            app
        });
    harness.run_steps(3);
    harness
}

pub fn save_image(image: &RgbaImage, target: &Path) {
    if let Some(folder) = target.parent() {
        std::fs::create_dir_all(folder).expect("a folder for the picture");
    }
    image.save(target).expect("save the picture");
}

pub fn save_window<S>(harness: &mut Harness<'static, S>, target: &Path) {
    let image = harness.render().expect("draw the window");
    save_image(&image, target);
}

pub fn render_window(feed: Fixed, selected: Option<String>, target: &Path) {
    save_window(&mut drawn_window(feed, selected), target);
}

pub fn unversioned(mut feed: Fixed) -> Fixed {
    if let Some(panel) = feed.panel.as_mut() {
        panel.version.clear();
        panel.update = None;
    }
    feed
}

pub fn dress(harness: &mut Harness<'static, App>, mode: Mode, theme_id: &str) {
    let look = Appearance {
        mode,
        dark: theme_id.into(),
        light: theme_id.into(),
        ..Appearance::default()
    };
    harness.state_mut().keep_look(look.clone());
    theme::install(&harness.ctx, look.shown(None).palette);
    harness.run_steps(4);
}

pub fn first_card() -> Option<String> {
    let prs = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture");
    prs.band.cards.first().map(|card| card.key.clone())
}
