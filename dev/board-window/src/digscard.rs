use crate::cards::{section, Head};
use crate::icons::Icon;
use crate::loops::digs::{Dig, DigWorld, Real};
use crate::parts::{fact, Fact};
use crate::read::{gate_wait, lanes};
use crate::theme::{
    regular, semibold, Tone, BAR_GAP, BODY, CONTROL_HIGH, NO_GAP, SMALL_GAP, TEXT, TEXT3,
};
use crate::Board;
use eframe::egui::{vec2, Align, Label, Layout, RichText, Sense, TextWrapMode, Ui, UiBuilder};

pub struct DigsCard;

impl DigsCard {
    const KEY: &str = "DIGS";

    fn tone(state: &str) -> Tone {
        if state == Dig::PARKED {
            Tone::Warn
        } else {
            Tone::Plain
        }
    }

    fn heading_facts(all: &[Dig]) -> Vec<Fact> {
        [Dig::RUNNING, Dig::QUEUED, Dig::PARKED]
            .into_iter()
            .filter_map(|state| {
                let count = all.iter().filter(|d| d.state == state).count();
                (count > 0).then(|| fact(count, state, Self::tone(state)))
            })
            .collect()
    }

    pub fn show(ui: &mut Ui, b: &mut Board) {
        let Some(tools) = b.tools.clone() else { return };
        let all = b
            .digs
            .get_or_insert_with(|| Real::at(&tools).digs())
            .clone();
        let waits = lanes(&b.read)
            .iter()
            .find(|l| l.key == "tools")
            .and_then(gate_wait);
        let head = Head::new(Self::KEY, "Digs")
            .facts(Self::heading_facts(&all))
            .icon(Some(Icon::Log));
        section(
            ui,
            b,
            false,
            head,
            |_, _| {},
            |ui, _| {
                ui.add_space(SMALL_GAP);
                if all.is_empty() {
                    ui.add(Label::new(
                        RichText::new("No digs waiting.")
                            .font(regular(BODY))
                            .color(TEXT3),
                    ));
                }
                for d in &all {
                    Self::row(ui, d, waits.as_deref());
                }
            },
        );
    }

    fn row(ui: &mut Ui, d: &Dig, waits: Option<&str>) {
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), CONTROL_HIGH), Sense::hover());
        let mut inner = ui.new_child(
            UiBuilder::new()
                .max_rect(rect.shrink2(vec2(SMALL_GAP, NO_GAP)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        inner.spacing_mut().item_spacing.x = BAR_GAP;
        inner.add(
            Label::new(RichText::new(&d.topic).font(semibold(BODY)).color(TEXT))
                .wrap_mode(TextWrapMode::Extend),
        );
        let word = waits.filter(|_| d.state == Dig::QUEUED).unwrap_or(&d.state);
        let colour = if d.state == Dig::PARKED {
            Tone::Warn.colour()
        } else {
            TEXT3
        };
        inner.add(
            Label::new(RichText::new(word).font(regular(BODY)).color(colour))
                .wrap_mode(TextWrapMode::Extend),
        );
    }
}
