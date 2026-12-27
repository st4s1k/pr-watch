use crate::chatmessage::{MessageGo, BUBBLE_SHARE};
use crate::chatstamp::Stamp;
use eframe::egui::{CornerRadius, Frame, Id, RichText, Stroke, Ui};
pub use prw_answers::chat::{RoundCard, RoundItem};
use prw_types::clock;
use prw_ui::controls;
use prw_ui::splitrow::SplitRow;
use prw_ui::theme::{self, Palette};
use prw_ui::widgets;
use serde_json::{json, Value};

const RULE: f32 = 3.0;
const SEND_ROOM: f32 = 64.0;
const REPLY: &str = "Reply in chat";
const ANOTHER: &str = "Or type another answer\u{2026}";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RoundState {
    #[default]
    Ready,
    Acting,
}

pub struct RoundView<'a> {
    pub card: &'a RoundCard,
    pub key: &'a str,
    pub time: &'a str,
    pub state: RoundState,
}

impl RoundView<'_> {
    pub fn show(&self, ui: &mut Ui) -> Option<MessageGo> {
        let t = theme::tokens(ui.ctx());
        let wide = (ui.available_width() - theme::SMALL_GAP * 2.0).max(0.0) * BUBBLE_SHARE;
        let (fill, edge) = if self.card.open {
            (t.raised, t.amber)
        } else {
            (t.bg, t.edge)
        };
        Frame::new()
            .fill(fill)
            .stroke(Stroke::new(theme::KIT_STROKE, edge))
            .corner_radius(CornerRadius::same(theme::CARD_CORNER))
            .inner_margin(theme::CARD_PAD)
            .show(ui, |ui| {
                ui.set_width(wide);
                if self.card.open {
                    self.asking(ui, t)
                } else {
                    self.settled(ui, t);
                    None
                }
            })
            .inner
    }

    fn head(&self, left: usize) -> String {
        let key = self.key;
        let all = self.card.items.len();
        if left < all {
            format!("{key} asks \u{b7} {left} of {all} left")
        } else if all == 1 {
            format!("{key} asks \u{b7} 1 question")
        } else {
            format!("{key} asks \u{b7} {all} questions")
        }
    }

    fn asking(&self, ui: &mut Ui, t: &Palette) -> Option<MessageGo> {
        let open: Vec<&RoundItem> = self
            .card
            .items
            .iter()
            .filter(|one| one.said.is_empty())
            .collect();
        let untouched = open.len() == self.card.items.len();
        let single = self.card.items.len() == 1;
        let mut go = None;
        ui.label(RichText::new(self.head(open.len())).color(t.amber));
        for (at, item) in self.card.items.iter().enumerate() {
            if at > 0 {
                ui.separator();
            }
            if !item.said.is_empty() {
                Self::answered(ui, t, item, self.state, &mut go);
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
                Self::another(ui, item, self.state, &mut go);
            } else if !single && !item.recommended.is_empty() {
                Self::accept(ui, item, self.state, &mut go);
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
        let accept = if single && untouched {
            Some("Accept recommended".to_string())
        } else if offered.len() > 1 {
            Some(format!("Accept all ({})", offered.len()))
        } else {
            None
        };
        self.presses(ui, accept.as_deref(), json!(offered)).or(go)
    }

    fn presses(&self, ui: &mut Ui, accept: Option<&str>, offered: Value) -> Option<MessageGo> {
        let stamp = Stamp {
            waits: true,
            time: self.time,
        };
        let accept_w = accept.map_or(0.0, |words| SplitRow::main_button_w(ui, words));
        let presses_w = SplitRow::sum_w(ui, &[accept_w, SplitRow::link_w(ui, REPLY, false)]);
        SplitRow::wrap(stamp.width(ui), presses_w)
            .show(
                ui,
                |ui| {
                    let enabled = self.state == RoundState::Ready;
                    let accepted = accept.is_some_and(|words| {
                        ui.add_enabled_ui(enabled, |ui| widgets::main_button(ui, words))
                            .inner
                            .clicked()
                    });
                    let reply = widgets::link(ui, REPLY, false).clicked();
                    if accepted {
                        Some(MessageGo::Round(offered))
                    } else {
                        reply.then_some(MessageGo::Reply)
                    }
                },
                |ui| stamp.show(ui),
            )
            .0
    }

    fn recommended(ui: &mut Ui, t: &Palette, item: &RoundItem) {
        let shown = Frame::new()
            .fill(t.well)
            .corner_radius(CornerRadius::same(theme::CARD_CORNER))
            .inner_margin(theme::CARD_PAD)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::ROW_GAP;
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

    fn accept(ui: &mut Ui, item: &RoundItem, state: RoundState, go: &mut Option<MessageGo>) {
        if ui
            .add_enabled_ui(state == RoundState::Ready, |ui| {
                controls::box_button(ui, "Accept")
            })
            .inner
            .clicked()
        {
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
                Self::accept(ui, item, state, go);
            }
            let room = (ui.available_width() - SEND_ROOM).max(0.0);
            let field = ui
                .add(
                    prw_ui::controls::field(&mut typed)
                        .hint_text(ANOTHER)
                        .desired_width(room),
                )
                .accessible_name(ANOTHER);
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(eframe::egui::Key::Enter));
            let ready = state == RoundState::Ready && !typed.trim().is_empty();
            let sent = ui
                .add_enabled_ui(ready, |ui| widgets::main_button(ui, "Send"))
                .inner;
            if (sent.clicked() || enter) && ready {
                *go = Some(MessageGo::Round(
                    json!([{"n": item.n, "text": typed.trim()}]),
                ));
                typed.clear();
            }
        });
        ui.data_mut(|data| data.insert_temp(id, typed));
    }

    fn answered(
        ui: &mut Ui,
        t: &Palette,
        item: &RoundItem,
        state: RoundState,
        go: &mut Option<MessageGo>,
    ) {
        SplitRow::wrap(SplitRow::link_w(ui, "Undo", false), theme::KIT_INLINE_WIDTH).show(
            ui,
            |ui| {
                controls::dot(ui, t.green, true);
                ui.label(RichText::new(format!("{}. {}", item.n + 1, item.said)).color(t.green));
            },
            |ui| {
                if ui
                    .add_enabled_ui(state == RoundState::Ready, |ui| {
                        widgets::link(ui, "Undo", false)
                    })
                    .inner
                    .clicked()
                {
                    *go = Some(MessageGo::Round(json!([{"n": item.n, "clear": true}])));
                }
            },
        );
    }

    fn settled(&self, ui: &mut Ui, t: &Palette) {
        let accepted = self.card.items.iter().filter(|one| one.accepted).count();
        let time = clock::parse(&self.card.at).map_or_else(String::new, clock::local_time);
        let stamp = Stamp {
            waits: false,
            time: &time,
        };
        SplitRow::wrap(stamp.width(ui), theme::KIT_INLINE_WIDTH).show(
            ui,
            |ui| {
                controls::dot(ui, t.green, true);
                ui.label(
                    RichText::new(format!(
                        "Answered \u{b7} {accepted} of {} accepted",
                        self.card.items.len()
                    ))
                    .font(theme::semibold(theme::BODY))
                    .color(t.text),
                );
            },
            |ui| stamp.show(ui),
        );
        for item in &self.card.items {
            let said = item
                .said
                .split_once(": ")
                .map_or("Answered in chat", |(_, text)| text);
            ui.label(RichText::new(format!("{}. {said}", item.n + 1)).color(t.muted));
        }
    }
}
