use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::tabs::{TabGo, TabMark, TabStrip};

fn strip(extra: &'static [&'static str]) -> Harness<'static, Vec<TabGo>> {
    Harness::new_ui_state(
        move |ui, heard: &mut Vec<TabGo>| {
            egui_extras::install_image_loaders(ui.ctx());
            let tabs = [("Chat".to_string(), TabMark::None)];
            heard.extend(
                TabStrip {
                    tabs: &tabs,
                    picked: 0,
                    extra,
                }
                .show(ui),
            );
        },
        Vec::new(),
    )
}

#[test]
fn with_no_extra_kind_the_plus_adds_at_once() {
    let mut harness = strip(&[]);
    harness.get_by_label("New chat").click();
    harness.run();
    assert_eq!(harness.state().as_slice(), [TabGo::Add]);
}

#[test]
fn with_an_extra_kind_the_plus_opens_a_menu_and_returns_the_picked_one() {
    for (row, picked) in [("New chat", TabGo::Add), ("Dev chat", TabGo::Extra(0))] {
        let mut harness = strip(&["Dev chat"]);
        harness.get_by_label("New chat").click();
        harness.run();
        assert_eq!(harness.state().as_slice(), []);
        harness
            .get_all_by_label(row)
            .last()
            .expect("the menu row")
            .click();
        harness.run();
        assert_eq!(harness.state().as_slice(), [picked]);
    }
}
