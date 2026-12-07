use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_window::app::App;

pub fn press(harness: &mut Harness<'static, App>) {
    harness
        .get_all_by_label("New chat")
        .find(|node| node.accesskit_node().role() == Role::Button)
        .expect("the +")
        .click();
    harness.run_steps(4);
}

pub fn plus(harness: &mut Harness<'static, App>) {
    press(harness);
    #[cfg(feature = "dev")]
    harness
        .get_all_by_label("New chat")
        .last()
        .expect("the menu's New chat")
        .click();
    harness.run_steps(10);
}
