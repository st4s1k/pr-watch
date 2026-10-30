// The stuck state in the header bar, left of the load (the maintainer, 2026-10-30: "this could be in the top thingy
// where Live is"): a check and "Nothing stuck", or a red-outlined "N stuck" button that opens the list, one line each.
use crate::controls::{action_button, Kind};
use crate::icons::Icon;
use crate::read::{list, text};
use crate::theme::{regular, Tone, BODY, CONTROL_CORNER, RED, TEXT};
use crate::widths;
use crate::Board;
use eframe::egui::{Label, Popup, RichText, Stroke, Ui};
use serde_json::Value;

const ICON: f32 = 16.0;

/// What is stuck, one sentence each: a text as it is, else the entry's title
pub fn sentences(read: &Value) -> Vec<String> {
    list(&read["stuck"]).iter().map(|x| x.as_str().unwrap_or(text(x, "title")).to_string()).collect()
}

fn words(n: usize) -> String {
    if n == 0 { "Nothing stuck".into() } else { format!("{n} stuck") }
}

/// How wide the part is drawn, from its words: the header's fit counts on it
pub fn width(ui: &Ui, n: usize) -> f32 {
    let words = widths::width(ui.ctx(), &words(n), regular(BODY));
    let s = ui.spacing();
    if n == 0 {
        words + ICON + s.item_spacing.x
    } else {
        words + ICON + s.icon_spacing + 2.0 * s.button_padding.x
    }
}

/// The part, drawn inside the header's right-to-left layout
pub fn show(ui: &mut Ui, b: &Board) {
    let all = sentences(&b.read);
    if all.is_empty() {
        ui.label(RichText::new(words(0)).color(TEXT));
        ui.add(Icon::Fine.image(ICON, Tone::Good.colour()));
        return;
    }
    let r = ui
        .scope(|ui| {
            let edge = Stroke::new(1.0, RED.linear_multiply(0.5));
            let w = &mut ui.style_mut().visuals.widgets;
            for state in [&mut w.inactive, &mut w.hovered, &mut w.active] {
                state.bg_stroke = edge;
                state.corner_radius = CONTROL_CORNER.into();
            }
            action_button(ui, Icon::Alert, &words(all.len()), Kind::Danger)
        })
        .inner
        .on_hover_text("What is stuck");
    Popup::from_toggle_button_response(&r).show(|ui| {
        ui.set_max_width(430.0);
        for s in &all {
            ui.horizontal_top(|ui| {
                ui.add(Icon::Alert.image(ICON, RED));
                ui.add(Label::new(RichText::new(s).color(TEXT)).wrap());
            });
        }
    });
}
