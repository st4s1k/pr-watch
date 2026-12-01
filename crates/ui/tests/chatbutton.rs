use egui::{vec2, Context};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_ui::chatbutton::ChatButton;
use prw_ui::theme::{self, SPRING_NIGHT};

fn set_up(ctx: &Context) {
    theme::install(ctx, &SPRING_NIGHT);
    egui_extras::install_image_loaders(ctx);
}

fn names(words: bool, unread: bool) -> Vec<&'static str> {
    let mut harness = Harness::builder()
        .with_size(vec2(200.0, 60.0))
        .with_context_setup(set_up)
        .build_ui(move |ui| {
            let _ = ChatButton {
                about: "API-31",
                words,
                unread,
            }
            .show(ui);
        });
    harness.run();
    ["Chat about API-31", "Chat about API-31, new messages"]
        .into_iter()
        .filter(|name| harness.query_by_label(name).is_some())
        .collect()
}

#[test]
fn the_chat_button_is_named_by_its_thing_and_says_new_messages() {
    assert_eq!(names(false, false), ["Chat about API-31"]);
    assert_eq!(names(true, false), ["Chat about API-31"]);
    assert_eq!(
        names(false, true),
        ["Chat about API-31, new messages"],
        "new words end the name"
    );
    assert_eq!(names(true, true), ["Chat about API-31, new messages"]);
}
