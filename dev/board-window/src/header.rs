use crate::controls::dot;
use crate::loadmeter;
use crate::read::text;
use crate::restart;
use crate::status;
use crate::widths::Widths;
use crate::Board;
use eframe::egui::{self, Align, Label, Layout, RichText, Ui};
use prw_ui::theme::{self, regular, semibold, BODY, SMALL};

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

    pub fn strip(ui: &mut Ui, b: &Board) {
        let colours = loadmeter::MeterColours::from_palette(prw_ui::theme::tokens(ui.ctx()));
        let source = loadmeter::MeterSource {
            show_builds: true,
            read_reading: crate::buildsdisk::BuildsDisk::reading,
            run_command: prw_types::computer::Computer::command_output,
        };
        let show_load = |ui: &mut Ui| {
            loadmeter::show_with(
                ui,
                loadmeter::MeterShow {
                    cores: true,
                    cells: true,
                },
                colours,
                source,
            );
        };
        if ui.layout().prefer_right_to_left() {
            show_load(ui);
            ui.add_space(BETWEEN);
            crate::donebutton::show(ui, b);
            ui.add_space(BETWEEN);
            status::show(ui, b);
        } else {
            status::show(ui, b);
            ui.add_space(BETWEEN);
            crate::donebutton::show(ui, b);
            ui.add_space(BETWEEN);
            show_load(ui);
        }
    }

    pub fn show(ui: &mut Ui, b: &mut Board) {
        let t = theme::tokens(ui.ctx());
        let ctx = ui.ctx().clone();
        let now = text(&b.read, "now").to_string();
        let fixed = Widths::text(&ctx, "pr-watch dev", semibold(BODY))
            + Widths::text(&ctx, "Read failed", regular(BODY))
            + 8.0
            + restart::width(&ctx, b)
            + loadmeter::width(&ctx)
            + Widths::text(&ctx, "Week 100.0 %", semibold(BODY))
            + 28.0
            + status::width(ui, b)
            + SIDES;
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
                if follows {
                    ui.label(RichText::new(FOLLOWS).font(regular(SMALL)).color(t.faint));
                }
                if time {
                    ui.label(RichText::new(&now).font(semibold(BODY)).color(t.muted));
                }
                let (words, colour) = if b.read_failed {
                    ("Read failed", t.red)
                } else if b.read.is_null() {
                    ("Reading", t.faint)
                } else {
                    ("Live", t.green)
                };
                ui.label(RichText::new(words).color(colour));
                dot(ui, colour, true);
                restart::button(ui, b);
                loadmeter::show_with(
                    ui,
                    loadmeter::MeterShow { cores, cells: true },
                    loadmeter::MeterColours::from_palette(prw_ui::theme::tokens(ui.ctx())),
                    loadmeter::MeterSource {
                        show_builds: true,
                        read_reading: crate::buildsdisk::BuildsDisk::reading,
                        run_command: prw_types::computer::Computer::command_output,
                    },
                );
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
                                .font(semibold(BODY))
                                .color(t.text),
                        )
                        .truncate(),
                    );
                    if subtitle {
                        ui.add(Label::new(RichText::new(SUBTITLE).color(t.faint)).truncate());
                    }
                });
            })
        });
    }

    fn week(ui: &mut Ui, b: &Board) {
        let tok = theme::tokens(ui.ctx());
        let set = crate::read::settings(&b.read);
        let step = crate::sources::Sources::in_use(&set);
        let claude = crate::read::usage(&b.read);
        let pace = crate::paceview::PaceView::of(&b.read);
        let (name, figure, colour) = if step == crate::reader::sources::Step::Api {
            let (fig, col) = match &claude.credit {
                Ok(Some(c)) => (crate::usage::money(c.week), tok.muted),
                Ok(None) => ("$0".into(), tok.faint),
                Err(_) => ("unknown".into(), tok.red),
            };
            (step.short_name().to_string(), fig, col)
        } else if step.is_api() {
            (step.short_name().to_string(), "API".into(), tok.muted)
        } else {
            let (figure, colour) = match pace.used() {
                Some(used) => (
                    format!("{used:.1} %"),
                    crate::usage::UsageCard::tone(&pace).colour(tok),
                ),
                None => ("-".into(), tok.faint),
            };
            let name = if pace.pool.is_some() {
                format!("{} · Week", step.short_name())
            } else {
                pace.line()
                    .filter(|l| !l.plan.is_empty())
                    .map_or("Week".to_string(), |l| format!("{} · Week", l.plan))
            };
            (name, figure, colour)
        };
        let mut atoms = egui::Atoms::new(RichText::new(name).font(regular(BODY)).color(tok.muted));
        atoms.push_right(RichText::new(figure).font(semibold(BODY)).color(colour));
        let res = ui.add(prw_ui::controls::button(atoms).frame_when_inactive(false));
        egui::Popup::from_toggle_button_response(&res)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .gap(3.0)
            .frame(egui::Frame::popup(&ui.ctx().global_style()).inner_margin(8))
            .show(|ui| {
                ui.set_max_width(420.0);
                if step.is_api() {
                    crate::usage::UsageCard::api_figures(ui, step, &claude);
                } else {
                    crate::usage::UsageCard::figures(ui, &pace);
                }
            });
    }
}
