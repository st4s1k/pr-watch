use crate::cards::{part, section, Head};
use crate::parts::{fact, Fact};
use crate::prioritypill::PriorityPill;
use crate::reader::items::Priority;
use crate::theme::{
    regular, semibold, Tone, BODY, CONTROL_CORNER, CONTROL_HIGH, STRIPE, TEXT, TEXT2, TEXT3,
};
use crate::topics::{grouped, open, state_word, Topic};
use crate::Board;
use eframe::egui::{
    self, vec2, Align, Frame, Label, Layout, Margin, RichText, Sense, TextWrapMode, Ui, UiBuilder,
};

pub struct TopicsCard;

impl TopicsCard {
    const KEY: &str = "TOPICS";
    const CLOSED: &str = "TOPICS CLOSED";

    fn heading_facts(all: &[Topic]) -> Vec<Fact> {
        const ORDER: [&str; 5] = ["open", "digging", "waiting", "settled", "closed"];
        let mut counts: Vec<(&str, usize)> = Vec::new();
        for word in all.iter().map(|t| state_word(&t.state)) {
            match counts.iter_mut().find(|(w, _)| *w == word) {
                Some((_, n)) => *n += 1,
                None => counts.push((word, 1)),
            }
        }
        counts.sort_by_key(|(w, _)| ORDER.iter().position(|o| o == w).unwrap_or(ORDER.len()));
        let levels = [Priority::Urgent, Priority::High]
            .into_iter()
            .filter_map(|level| {
                let count = all
                    .iter()
                    .filter(|t| t.level() == Some(level) && !t.closed())
                    .count();
                (count > 0).then(|| Fact {
                    lit: true,
                    ..fact(count, level.word(), PriorityPill(level).tone())
                })
            });
        levels
            .chain(counts.into_iter().map(|(w, n)| {
                fact(
                    n,
                    w,
                    if w == "waiting" {
                        Tone::Warn
                    } else {
                        Tone::Plain
                    },
                )
            }))
            .collect()
    }

    pub fn show(ui: &mut Ui, b: &mut Board) {
        let Some(tools) = b.tools.clone() else { return };
        let all = b.topics.get_or_insert_with(|| open(&tools)).clone();
        let head = Head::new(Self::KEY, "Topics").facts(Self::heading_facts(&all));
        let (live, closed) = grouped(all);
        section(
            ui,
            b,
            false,
            &head,
            |_, _| {},
            |ui, b| {
                ui.add_space(6.0);
                if live.is_empty() && closed.is_empty() {
                    ui.add(Label::new(
                        RichText::new("No open topics.")
                            .font(regular(BODY))
                            .color(TEXT3),
                    ));
                }
                for t in &live {
                    Self::row(ui, b, t);
                }
                if !closed.is_empty() {
                    if b.later_seen.insert(Self::CLOSED.into())
                        && !b.touched.contains_key(Self::CLOSED)
                    {
                        b.folded.insert(Self::CLOSED.into());
                    }
                    let head = Head::new(Self::CLOSED, "Closed").facts(vec![fact(
                        closed.len(),
                        "closed",
                        Tone::Plain,
                    )]);
                    part(
                        ui,
                        b,
                        live.is_empty(),
                        &head,
                        |_, _| {},
                        |ui, b| {
                            for t in &closed {
                                Self::row(ui, b, t);
                            }
                        },
                    );
                }
            },
        );
    }

    fn row(ui: &mut Ui, b: &mut Board, t: &Topic) {
        let open = b
            .opened
            .as_ref()
            .is_some_and(|(k, n)| k == Self::KEY && *n == t.stem);
        let (rect, res) =
            ui.allocate_exact_size(vec2(ui.available_width(), CONTROL_HIGH), Sense::click());
        res.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::accesskit::Role::Button,
                true,
                format!("topic {}", t.stem),
            )
        });
        if res.hovered() || open {
            ui.painter().rect_filled(rect, CONTROL_CORNER, STRIPE);
        }
        let mut inner = ui.new_child(
            UiBuilder::new()
                .max_rect(rect.shrink2(vec2(6.0, 0.0)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        inner.spacing_mut().item_spacing.x = 10.0;
        if let Some(level) = t.level().filter(|_| !t.closed()) {
            PriorityPill(level).show(&mut inner);
        }
        inner.add(
            Label::new(RichText::new(&t.name).font(semibold(BODY)).color(TEXT))
                .wrap_mode(TextWrapMode::Extend),
        );
        let word = state_word(&t.state);
        let waiting = word == "waiting";
        let state = RichText::new(word).font(regular(BODY)).color(if waiting {
            Tone::Warn.colour()
        } else {
            TEXT3
        });
        inner.add(Label::new(state).wrap_mode(TextWrapMode::Extend));
        inner.add(Label::new(RichText::new(&t.line).font(regular(BODY)).color(TEXT2)).truncate());
        if res.clicked() {
            b.opened = (!open).then(|| (Self::KEY.to_string(), t.stem.clone()));
        }
        if open {
            Frame::new()
                .inner_margin(Margin::symmetric(6, 3))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.add(
                        Label::new(RichText::new(&t.line).font(regular(BODY)).color(TEXT)).wrap(),
                    );
                    ui.add(Label::new(
                        RichText::new(format!("~/.pr-watch-dev/topics/{}.md", t.stem))
                            .font(regular(BODY))
                            .color(TEXT3),
                    ));
                });
        }
    }
}

#[cfg(test)]
#[path = "tests/topicscard.rs"]
mod tests;
