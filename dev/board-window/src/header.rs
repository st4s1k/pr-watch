// The header bar: the board's name and what it shows, and at the right, from the right: that it is live, Update, always,
// beside it (restart.rs), the Mac's load (loadmeter.rs) and Status (status.rs:
// what is stuck, the watchdog, where the builds run, the read). Words as the terminal board's (Header.tsx). A narrow
// window drops, by measured room, "follows changes", the subtitle, the load's cores and the time, in that order (the
// maintainer, 2026-10-30: "this could be in the top thingy where Live is").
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
const GAP: f32 = 8.0; // the room one part keeps beside the next
const SIDES: f32 = 40.0; // the bar's edges, the spacer between the load and Status, the fixed gaps
const BETWEEN: f32 = 12.0; // the room between the load, the week, Done and Status

/// The bar over the cards
pub struct Header;

impl Header {
    /// Which of the four droppable parts show, in the order they are kept (time, cores, subtitle, follows changes), from
    /// their widths: the last goes first, until the rest and the fixed parts fit in `room`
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

    /// The header bar: the board's name and what it shows, and at the right that it is live
    pub fn show(ui: &mut Ui, b: &mut Board) {
        let ctx = ui.ctx().clone();
        let now = text(&b.read, "now").to_string();
        let fixed = Widths::text(&ctx, "pr-watch dev", semibold(TITLE))
            + Widths::text(&ctx, "Read failed", regular(BODY)) // the widest of Live, Reading and Read failed
            + 8.0 // the dot
            + restart::width(&ctx, b)
            + loadmeter::width(&ctx)
            + Widths::text(&ctx, "Week 100.0 %", semibold(BODY)) + 28.0
            + status::width(ui, b)
            + SIDES;
        // Done N drops after the time (devboard.md: it goes last of all the droppable parts)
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
                    ui.label(RichText::new(FOLLOWS).font(regular(SMALL)).color(TEXT3));
                }
                if time {
                    ui.label(RichText::new(&now).font(semibold(BODY)).color(TEXT2));
                }
                // a failed read keeps the last board and says so, with the time of the read it shows (honest state)
                let (words, colour) = if b.read_failed {
                    ("Read failed", RED)
                } else if b.read.is_null() {
                    ("Reading", TEXT3)
                } else {
                    ("Live", GREEN)
                };
                ui.label(RichText::new(words).color(colour));
                dot(ui, colour, true);
                restart::button(ui, b); // left of Live
                loadmeter::show(ui, cores); // and left of that: the Mac's load
                ui.add_space(BETWEEN);
                Self::week(ui, b); // and left of that: the week's use (the maintainer, 2026-10-31: "weekly usage in the status bar")
                ui.add_space(BETWEEN);
                if show_done {
                    crate::donebutton::show(ui, b); // and Done: the lanes' done since Mark all seen
                    ui.add_space(BETWEEN);
                }
                status::show(ui, b); // and left of that: Status
                                     // the title takes what is left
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

    /// "Week 98.6 %" in the week's tone, as the Usage card colours it; "Week -" while it is not read. A click opens the
    /// Usage card's four rows (the maintainer, 2026-10-31: "you can add some extra info on click", "all this info can fit
    /// in a popup"): the same function draws both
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
                ui.set_max_width(420.0); // under 700: the card's figures in one column
                crate::usage::UsageCard::figures(ui, &u);
            });
    }
}
