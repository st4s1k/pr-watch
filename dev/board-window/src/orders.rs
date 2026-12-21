use crate::controls::{sized, Controls};
use crate::reader::settings::Settings;
use crate::reader::sources::Step;
use crate::run::cmd;
use crate::settings::head_name;
use crate::sources::Sources;
use crate::tables::{head_cell, inset, Table, HEAD_HIGH};
use crate::Board;
use eframe::egui::accesskit::Role;
use eframe::egui::{self, vec2, Align2, Label, RichText, Sense, Ui, WidgetInfo};
use egui_extras::Column;
use prw_ui::icons::Icon;
use prw_ui::theme::{self, semibold, BODY, CONTROL_HIGH};

pub(crate) const STEP_WIDE: f32 = 34.0;
const ICON_GAP: f32 = 4.0;
const ACTIONS_WIDE: f32 = CONTROL_HIGH * 3.0 + ICON_GAP * 2.0;
pub(crate) const TABLE_GAP: f32 = 10.0;
const FOOT_GAP: f32 = 4.0;
const INFO_ICON: f32 = 14.0;

pub(crate) struct Cols {
    pub(crate) source: f32,
}

pub struct OrdersTable;

impl OrdersTable {
    fn not_in(steps: &[Step]) -> Vec<&'static str> {
        Step::ALL
            .iter()
            .filter(|step| !steps.contains(step))
            .map(Step::label)
            .collect()
    }

    fn word_of(name: &str) -> &'static str {
        Step::ALL
            .iter()
            .find(|step| step.label() == name)
            .map_or(Step::Subscription.word(), Step::word)
    }

    pub fn draw(ui: &mut Ui, b: &mut Board, s: &Settings) {
        let t = theme::tokens(ui.ctx());
        if let Some(why) = &s.orders_unread {
            Sources::red_note(ui, why);
        }
        let pinned = Sources::effective_pinned(b, s);
        if let Some(pin) = pinned {
            inset(ui, |ui| {
                ui.label(
                    RichText::new(format!("Paused while pinned to {}.", pin.label()))
                        .color(t.muted),
                );
            });
            ui.add_space(FOOT_GAP);
        }
        let cols = Self::widths(ui);
        inset(ui, |ui| {
            ui.add_enabled_ui(pinned.is_none(), |ui| {
                ui.spacing_mut().item_spacing = theme::GAP;
                Self::table(ui, b, "plan", &cols, s);
                ui.add_space(TABLE_GAP);
                Self::build_line(ui, b, s);
                Self::gate_fallback_line(ui, b, s);
                if !s.orders.mirror {
                    Self::table(ui, b, "build", &cols, s);
                }
            });
        });
        if pinned.is_none() {
            ui.add_space(FOOT_GAP);
            inset(ui, |ui| {
                ui.add(
                    Label::new(
                        RichText::new(
                            "Plan and Build rows follow this. A source that is used up or off is skipped.",
                        )
                        .color(t.faint),
                    )
                    .wrap(),
                );
            });
        }
    }

    fn build_line(ui: &mut Ui, b: &mut Board, s: &Settings) {
        let t = theme::tokens(ui.ctx());
        let mirror = s.orders.mirror;
        ui.horizontal_wrapped(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(STEP_WIDE, CONTROL_HIGH), Sense::hover());
            if mirror {
                ui.painter().text(
                    rect.left_center(),
                    Align2::LEFT_CENTER,
                    "Build",
                    semibold(BODY),
                    t.muted,
                );
            }
            Controls::flip(ui, b, "Mirror Plan", mirror, |on| {
                cmd(&[
                    "set-order",
                    "build",
                    "mirror",
                    if on { "on" } else { "off" },
                ])
            });
            ui.add(Label::new("Mirror Plan").wrap());
        });
        if mirror {
            ui.horizontal_wrapped(|ui| {
                ui.add_space(STEP_WIDE);
                ui.add(
                    Label::new(RichText::new("Builds follow the Plan order.").color(t.faint))
                        .wrap(),
                );
            });
        }
    }

    fn gate_fallback_line(ui: &mut Ui, b: &mut Board, s: &Settings) {
        let t = theme::tokens(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            ui.add_space(STEP_WIDE);
            Controls::flip(
                ui,
                b,
                "Fall back on usage gate",
                s.orders.gate_fallback,
                |on| {
                    cmd(&[
                        "set-order",
                        "gate-fallback",
                        if on { "on" } else { "off" },
                    ])
                },
            );
            ui.add(Label::new("Fall back on usage gate").wrap());
            let info = ui
                .add(
                    Icon::Info
                        .image(INFO_ICON)
                        .tint(t.muted)
                        .sense(Sense::hover()),
                )
                .on_hover_text("Off: a source paused by the usage gate waits for room; only unavailable, off, or exhausted sources fall back. On: a gate-paused source moves to the next subscription in order (never to a paid API).");
            info.widget_info(|| {
                WidgetInfo::labeled(Role::Image, true, "About Fall back on usage gate")
            });
        });
    }

    pub(crate) fn widths(ui: &Ui) -> Cols {
        Cols {
            source: Sources::source_label_width(ui),
        }
    }

    fn table(ui: &mut Ui, b: &mut Board, stage: &str, cols: &Cols, s: &Settings) {
        let tok = theme::tokens(ui.ctx());
        let title = if stage == "plan" { "Plan" } else { "Build" };
        let steps = s.orders.of(stage);
        let id = |what: &str, i: usize| format!("{title} step {} {what}", i + 1);
        let left = Self::not_in(steps);
        let room = ui.available_width();
        let max_source = (room - STEP_WIDE - ACTIONS_WIDE - 3.0 * theme::GAP.x).max(120.0);
        let source_w = cols.source.min(max_source);
        ui.scope(|ui| {
            egui::ScrollArea::horizontal()
                .id_salt(("order scroll", stage))
                .max_width(room)
                .show(ui, |ui| {
                    ui.set_max_width(room);
                    Table::striped(ui, ("order", stage))
                        .column(Column::exact(STEP_WIDE))
                        .column(Column::exact(source_w).clip(true))
                        .column(Column::exact(ACTIONS_WIDE))
                        .column(Column::remainder().clip(true))
                        .header(HEAD_HIGH, |mut h| {
                            h.col(|ui| {
                                head_cell(ui);
                                ui.label(
                                    RichText::new(title).font(semibold(BODY)).color(tok.muted),
                                );
                            });
                            for (i, n) in ["Source", "", ""].into_iter().enumerate() {
                                h.col(|ui| head_name(ui, n, i < 1));
                            }
                        })
                        .body(|mut body| {
                            for (i, step) in steps.iter().enumerate() {
                                let n = (i + 1).to_string();
                                let on = s.on.is_on(*step);
                                let ink = if on { tok.text } else { theme::off_ink(tok) };
                                body.row(CONTROL_HIGH, |mut row| {
                                    row.col(|ui| {
                                        let number = if on { tok.faint } else { ink };
                                        ui.label(RichText::new(&n).color(number));
                                    });
                                    row.col(|ui| {
                                        ui.add_space(ui.spacing().button_padding.x);
                                        let said = ui.add(
                                            Label::new(RichText::new(step.label()).color(ink))
                                                .truncate(),
                                        );
                                        ui.ctx().accesskit_node_builder(said.id, |node| {
                                            node.set_role(Role::Cell);
                                            node.set_label(id("source", i));
                                            node.set_value(step.label());
                                            if !on {
                                                node.set_description("off");
                                            }
                                        });
                                    });
                                    row.col(|ui| {
                                        Self::step_actions(ui, b, stage, title, i, steps.len());
                                    });
                                    row.col(|_| {});
                                });
                            }
                            if !left.is_empty() {
                                body.row(CONTROL_HIGH, |mut row| {
                                    Self::add_step_row(&mut row, b, stage, title, source_w, &left);
                                });
                            }
                        });
                });
        });
    }

    fn step_actions(ui: &mut Ui, b: &mut Board, stage: &str, title: &str, i: usize, len: usize) {
        ui.spacing_mut().item_spacing.x = ICON_GAP;
        let n = (i + 1).to_string();
        let o = format!("{title} {n}");
        let first = (i == 0).then_some("It is the first step.");
        let last = (i + 1 == len).then_some("It is the last step.");
        Controls::quiet_why(
            ui,
            b,
            Icon::Up,
            "Move up",
            &o,
            first,
            cmd(&["set-order", stage, "up", &n]),
        );
        Controls::quiet_why(
            ui,
            b,
            Icon::Down,
            "Move down",
            &o,
            last,
            cmd(&["set-order", stage, "down", &n]),
        );
        Controls::quiet(
            ui,
            b,
            Icon::Cross,
            "Remove step",
            &o,
            true,
            cmd(&["set-order", stage, "remove", &n]),
        );
    }

    fn add_step_row(
        row: &mut egui_extras::TableRow<'_, '_>,
        b: &mut Board,
        stage: &str,
        title: &str,
        source_w: f32,
        left: &[&str],
    ) {
        row.col(|_| {});
        row.col(|ui| {
            let name = format!("{title} add step");
            if let Some(o) = sized(ui, source_w, |ui| {
                Controls::dropdown(ui, &name, "Add step", left, &[])
            }) {
                b.press(
                    format!("{name}: {o}"),
                    cmd(&["set-order", stage, "add", Self::word_of(&o)]),
                );
            }
        });
        row.col(|_| {});
        row.col(|_| {});
    }
}
