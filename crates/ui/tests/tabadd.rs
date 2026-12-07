use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::tabs::{TabGo, TabMark, TabStrip};

#[test]
fn the_strips_plus_adds_at_once() {
    let mut harness = Harness::new_ui_state(
        |ui, heard: &mut Vec<TabGo>| {
            egui_extras::install_image_loaders(ui.ctx());
            let tabs = [("Chat".to_string(), TabMark::None)];
            heard.extend(
                TabStrip {
                    tabs: &tabs,
                    picked: 0,
                    dot: None,
                }
                .show(ui),
            );
        },
        Vec::new(),
    );
    harness.get_by_label("New chat").click();
    harness.run();
    assert_eq!(harness.state().as_slice(), [TabGo::Add]);
}
