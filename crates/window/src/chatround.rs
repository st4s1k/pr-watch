use crate::chatmessage::{MessageGo, BUBBLE_SHARE};
use eframe::egui::{CornerRadius, Frame, Id, Margin, RichText, Stroke, TextEdit, Ui};
pub use prw_answers::chat::{RoundCard, RoundItem};
use prw_types::clock;
use prw_ui::controls;
use prw_ui::splitrow::SplitRow;
use prw_ui::theme::{self, Palette};
use prw_ui::widgets;
use serde_json::{json, Value};

const RULE: f32 = 3.0;
const SEND_ROOM: f32 = 64.0;
const ANOTHER: &str = "Or type another answer\u{2026}";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RoundState {
    #[default]
    Ready,
    Acting,
}

pub trait RoundCardShow {
    fn show(&self, ui: &mut Ui, key: &str, state: RoundState) -> Option<MessageGo>;
}

impl RoundCardShow for RoundCard {
    fn show(&self, ui: &mut Ui, key: &str, state: RoundState) -> Option<MessageGo> {
        RoundView(self).show(ui, key, state)
    }
}

struct RoundView<'a>(&'a RoundCard);

impl RoundView<'_> {
    fn show(&self, ui: &mut Ui, key: &str, state: RoundState) -> Option<MessageGo> {
        let t = theme::tokens(ui.ctx());
        let wide = (ui.available_width() - theme::SMALL_GAP * 2.0).max(0.0) * BUBBLE_SHARE;
        let (fill, edge) = if self.0.open {
            (t.raised, t.amber)
        } else {
            (t.bg, t.edge)
        };
        Frame::new()
            .fill(fill)
            .stroke(Stroke::new(theme::KIT_STROKE, edge))
            .corner_radius(CornerRadius::same(theme::CARD_CORNER))
            .inner_margin(Margin::symmetric(
                theme::SMALL_MARGIN,
                theme::TIGHT_MARGIN * 2,
            ))
            .show(ui, |ui| {
                ui.set_width(wide);
                if self.0.open {
                    self.asking(ui, t, key, state)
                } else {
                    self.settled(ui, t);
                    None
                }
            })
            .inner
    }

    fn head(&self, key: &str, left: usize) -> String {
        let all = self.0.items.len();
        if left < all {
            format!("{key} asks \u{b7} {left} of {all} left")
        } else if all == 1 {
            format!("{key} asks \u{b7} 1 question")
        } else {
            format!("{key} asks \u{b7} {all} questions")
        }
    }

    fn asking(&self, ui: &mut Ui, t: &Palette, key: &str, state: RoundState) -> Option<MessageGo> {
        let open: Vec<&RoundItem> = self
            .0
            .items
            .iter()
            .filter(|one| one.said.is_empty())
            .collect();
        let untouched = open.len() == self.0.items.len();
        let single = self.0.items.len() == 1;
        let mut go = None;
        ui.label(RichText::new(self.head(key, open.len())).color(t.amber));
        for (at, item) in self.0.items.iter().enumerate() {
            if at > 0 {
                ui.separator();
            }
            if !item.said.is_empty() {
                Self::answered(ui, t, item, &mut go);
                continue;
            }
            let words = if single {
                item.text.clone()
            } else {
                format!("{}. {}", item.n + 1, item.text)
            };
            ui.label(
                RichText::new(words)
                    .font(theme::semibold(theme::BODY))
                    .color(t.text),
            );
            if !item.recommended.is_empty() {
                Self::recommended(ui, t, item);
            }
            if !untouched {
                Self::another(ui, item, state, &mut go);
            } else if !single && !item.recommended.is_empty() {
                Self::accept(ui, item, &mut go);
            }
        }
        let offered: Vec<Value> = open
            .iter()
            .filter(|one| !one.recommended.is_empty())
            .map(|one| json!({"n": one.n, "accept": true}))
            .collect();
        if !single && untouched {
            ui.separator();
        }
        ui.horizontal(|ui| {
            if single && untouched {
                if widgets::main_button(ui, "Accept recommended").clicked() {
                    go = Some(MessageGo::Round(json!(offered)));
                }
            } else if offered.len() > 1 {
                let words = format!("Accept all ({})", offered.len());
                if widgets::main_button(ui, &words).clicked() {
                    go = Some(MessageGo::Round(json!(offered)));
                }
            }
            if widgets::link(ui, "Reply in chat", false).clicked() {
                go = Some(MessageGo::Reply);
            }
        });
        go
    }

    fn recommended(ui: &mut Ui, t: &Palette, item: &RoundItem) {
        let shown = Frame::new()
            .fill(t.well)
            .corner_radius(CornerRadius::same(theme::CARD_CORNER))
            .inner_margin(Margin::symmetric(
                theme::SMALL_MARGIN,
                theme::TIGHT_MARGIN * 2,
            ))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::TIGHT_GAP;
                    ui.label(
                        RichText::new("Recommended:")
                            .font(theme::semibold(theme::BODY))
                            .color(t.muted),
                    );
                    ui.label(
                        RichText::new(&item.recommended)
                            .font(theme::semibold(theme::BODY))
                            .color(t.text),
                    );
                });
                if !item.why.is_empty() {
                    ui.label(RichText::new(&item.why).color(t.muted));
                }
            });
        let rect = shown.response.rect;
        ui.painter().vline(
            rect.left() + RULE / 2.0,
            rect.y_range(),
            Stroke::new(RULE, t.green_edge),
        );
    }

    fn accept(ui: &mut Ui, item: &RoundItem, go: &mut Option<MessageGo>) {
        if controls::hand_button(ui, "Accept").clicked() {
            *go = Some(MessageGo::Round(json!([{"n": item.n, "accept": true}])));
        }
    }

    fn another(ui: &mut Ui, item: &RoundItem, state: RoundState, go: &mut Option<MessageGo>) {
        let id = Id::unique(("round", item.n, &item.text));
        let mut typed = ui
            .data_mut(|data| data.get_temp::<String>(id))
            .unwrap_or_default();
        ui.horizontal(|ui| {
            if !item.recommended.is_empty() {
                Self::accept(ui, item, go);
            }
            let room = (ui.available_width() - SEND_ROOM).max(0.0);
            ui.add(
                TextEdit::singleline(&mut typed)
                    .hint_text(ANOTHER)
                    .desired_width(room),
            )
            .accessible_name(ANOTHER);
            let ready = state == RoundState::Ready && !typed.trim().is_empty();
            let sent = ui
                .add_enabled_ui(ready, |ui| widgets::main_button(ui, "Send"))
                .inner;
            if sent.clicked() {
                *go = Some(MessageGo::Round(
                    json!([{"n": item.n, "text": typed.trim()}]),
                ));
                typed.clear();
            }
        });
        ui.data_mut(|data| data.insert_temp(id, typed));
    }

    fn answered(ui: &mut Ui, t: &Palette, item: &RoundItem, go: &mut Option<MessageGo>) {
        SplitRow::wrap(SplitRow::link_w(ui, "Undo", false), theme::KIT_INLINE_WIDTH).show(
            ui,
            |ui| {
                controls::dot(ui, t.green, true);
                ui.label(RichText::new(format!("{}. {}", item.n + 1, item.said)).color(t.green));
            },
            |ui| {
                if widgets::link(ui, "Undo", false).clicked() {
                    *go = Some(MessageGo::Round(json!([{"n": item.n, "clear": true}])));
                }
            },
        );
    }

    fn settled(&self, ui: &mut Ui, t: &Palette) {
        let accepted = self.0.items.iter().filter(|one| one.accepted).count();
        let time = clock::parse(&self.0.at).map_or_else(String::new, clock::local_time);
        let time_w = if time.is_empty() {
            0.0
        } else {
            SplitRow::small_w(ui, &time)
        };
        SplitRow::wrap(time_w, theme::KIT_INLINE_WIDTH).show(
            ui,
            |ui| {
                controls::dot(ui, t.green, true);
                ui.label(
                    RichText::new(format!(
                        "Answered \u{b7} {accepted} of {} accepted",
                        self.0.items.len()
                    ))
                    .font(theme::semibold(theme::BODY))
                    .color(t.text),
                );
            },
            |ui| {
                if !time.is_empty() {
                    ui.label(RichText::new(time).color(t.faint).small());
                }
            },
        );
        for item in &self.0.items {
            let said = item
                .said
                .split_once(": ")
                .map_or("Answered in chat", |(_, text)| text);
            ui.label(RichText::new(format!("{}. {said}", item.n + 1)).color(t.muted));
        }
    }
}
