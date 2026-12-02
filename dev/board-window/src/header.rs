use crate::controls::dot;
use crate::loadmeter;
use crate::read::text;
use crate::restart;
use crate::status;
use crate::theme::{regular, semibold, BODY, GREEN, RED, SMALL, TEXT, TEXT2, TEXT3, TITLE};
use crate::widths::Widths;
use crate::Board;
use eframe::egui::{self, Align, Label, Layout, RichText, Ui};

const FOLLOWS: &str = "follows changes";
const SUBTITLE: &str = "What the development flow runs";
const GAP: f32 = 8.0;
const SIDES: f32 = 40.0;
const BETWEEN: f32 = 12.0;

pub struct Header;

impl Header {
    pub fn fit(room: f32, fixed: f32, parts: [f32; 4]) -> [bool; 4] {
        let mut kept = [false; 4];
        let mut used = fixed;
        for (i, w) in parts.iter().enumerate() {
            used += w + GAP;
            if used > room {
                break;
            }
            kept[i] = true;
        }
        kept
    }

    pub fn show(ui: &mut Ui, b: &mut Board) {
        let ctx = ui.ctx().clone();
        let now = text(&b.read, "now").to_string();
        let fixed = Widths::text(&ctx, "pr-watch dev", semibold(TITLE))
            + Widths::text(&ctx, "Read failed", regular(BODY))
            + 8.0
            + restart::width(&ctx, b)
            + loadmeter::width(&ctx)
            + Widths::text(&ctx, "Week 100.0 %", semibold(BODY))
            + 28.0
            + status::width(ui, b)
            + SIDES;
        let fixed = if b.tools.is_some() {
            fixed
                + Widths::text(&ctx, "Chat", regular(BODY))
                + 2.0 * ui.spacing().button_padding.x
                + BETWEEN
        } else {
            fixed
        };
        let done = crate::donebutton::width(ui, b) + BETWEEN;
        let show_done = fixed + done <= ui.available_width();
        let fixed = if show_done { fixed + done } else { fixed };
        let parts = [
            Widths::text(&ctx, &now, semibold(BODY)),
            loadmeter::cores_width(&ctx),
            Widths::text(&ctx, SUBTITLE, regular(BODY)),
            Widths::text(&ctx, FOLLOWS, regular(SMALL)),
        ];
        let [time, cores, subtitle, follows] = Self::fit(ui.available_width(), fixed, parts);
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(4.0);
                if b.tools.is_some() {
                    let text = RichText::new("Chat").font(regular(BODY)).color(TEXT2);
                    let chat = ui.add(
                        egui::Button::new(text)
                            .frame_when_inactive(false)
                            .selected(b.dock.open),
                    );
                    if chat.clicked() {
                        b.dock.open = !b.dock.open;
                    }
                    ui.add_space(BETWEEN);
                }
                if follows {
                    ui.label(RichText::new(FOLLOWS).font(regular(SMALL)).color(TEXT3));
                }
                if time {
                    ui.label(RichText::new(&now).font(semibold(BODY)).color(TEXT2));
                }
                let (words, colour) = if b.read_failed {
                    ("Read failed", RED)
                } else if b.read.is_null() {
                    ("Reading", TEXT3)
                } else {
                    ("Live", GREEN)
                };
                ui.label(RichText::new(words).color(colour));
                dot(ui, colour, true);
                restart::button(ui, b);
                loadmeter::show(ui, cores);
                ui.add_space(BETWEEN);
                Self::week(ui, b);
                ui.add_space(BETWEEN);
                if show_done {
                    crate::donebutton::show(ui, b);
                    ui.add_space(BETWEEN);
                }
                status::show(ui, b);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add_space(4.0);
                    ui.add(
                        Label::new(
                            RichText::new("pr-watch dev")
                                .font(semibold(TITLE))
                                .color(TEXT),
                        )
                        .truncate(),
                    );
                    if subtitle {
                        ui.add(Label::new(RichText::new(SUBTITLE).color(TEXT3)).truncate());
                    }
                });
            })
        });
    }

    fn week(ui: &mut Ui, b: &Board) {
        let u = crate::read::usage(&b.read);
        let (figure, colour) = match u.used() {
            Some(used) => (
                format!("{used:.1} %"),
                crate::usage::UsageCard::tone(&u).colour(),
            ),
            None => ("-".into(), TEXT3),
        };
        let name = u
            .line()
            .filter(|l| !l.plan.is_empty())
            .map_or("Week".to_string(), |l| format!("{} · Week", l.plan));
        let mut atoms = egui::Atoms::new(RichText::new(name).font(regular(BODY)).color(TEXT2));
        atoms.push_right(RichText::new(figure).font(semibold(BODY)).color(colour));
        let r = ui.add(egui::Button::new(atoms).frame_when_inactive(false));
        egui::Popup::from_toggle_button_response(&r)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .gap(3.0)
            .frame(egui::Frame::popup(&ui.ctx().global_style()).inner_margin(8))
            .show(|ui| {
                ui.set_max_width(420.0);
                crate::usage::UsageCard::figures(ui, &u);
            });
    }
}
