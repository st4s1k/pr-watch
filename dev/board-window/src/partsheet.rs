// The devboard's parts picture: every shared part (parts.rs, controls.rs, tables.rs) on one sheet, a row each, in its
// normal, disabled, busy and error looks (a part with no such look leaves its cell empty). Each normal cell is recorded as
// "PART <name>", so the picture test (tests/look.rs) can hover it. It adds no part of its own; the partsheet test
// (tests/partsheet.rs) fails when a shared part is missing here.
use crate::controls::{self, Barred, Controls, Kind};
use crate::icons::Icon;
use crate::parts::{self, fact};
use crate::tables::{col, nothing, table, Cell, Row, Table};
use crate::theme::{regular, Tone, BODY, CONTROL_HIGH, TEXT2, TEXT3};
use crate::Board;
use eframe::egui::{RichText, Ui};
use egui_extras::Column;

/// The four looks a cell of the sheet can show
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Look {
    Normal,
    Disabled,
    Busy,
    Error,
}

const LOOKS: [Look; 4] = [Look::Normal, Look::Disabled, Look::Busy, Look::Error];
const NORMAL: &[Look] = &[Look::Normal, Look::Disabled]; // a part with no tone or busy look of its own
const TONED: &[Look] = &[Look::Normal, Look::Disabled, Look::Error];
const ALL: &[Look] = &LOOKS;

/// The tone a look draws a pill, a fact or a callout in
fn tone(look: Look) -> Tone {
    if look == Look::Error {
        Tone::Bad
    } else {
        Tone::Good
    }
}

/// One row of the sheet: the part's name, then a cell for each look it has. A normal cell is recorded; a disabled one is
/// drawn greyed
fn part(
    ui: &mut Ui,
    b: &mut Board,
    name: &str,
    has: &[Look],
    mut draw: impl FnMut(&mut Ui, &mut Board, Look, &str),
) {
    ui.label(name);
    for look in LOOKS {
        if !has.contains(&look) {
            ui.label("");
            continue;
        }
        let id = format!("{name} {look:?}"); // one name for each cell, so no two controls share an id
        let at = ui
            .scope(|ui| {
                ui.set_min_width(ui.spacing().interact_size.x * 3.0); // the same room in each look
                if look == Look::Disabled {
                    ui.disable();
                }
                draw(ui, b, look, &id);
            })
            .response
            .rect;
        if look == Look::Normal {
            parts::record(ui, &format!("PART {name}"), at, at);
        }
    }
    ui.end_row();
}

/// The sheet: a grid of the parts, and the table under it
pub fn sheet(ui: &mut Ui, b: &mut Board) {
    Board::set_up(ui.ctx()); // the window's style and fonts, once
    parts::start(ui.ctx()); // the cells recorded are this frame's
    parts::grid_least(ui, "parts sheet", 5, 60.0, |ui| {
        ui.label("");
        for l in LOOKS {
            ui.label(RichText::new(format!("{l:?}")).color(TEXT3));
        }
        ui.end_row();
        part(ui, b, "pill", ALL, |ui, _, l, _| {
            parts::pill(ui, "Running", tone(l), l == Look::Busy);
        });
        part(ui, b, "pill_within", ALL, |ui, _, l, _| {
            parts::pill_within(ui, "A long mark", tone(l), l == Look::Busy, 80.0);
        });
        part(ui, b, "facts", TONED, |ui, _, l, _| {
            ui.horizontal(|ui| parts::facts(ui, &[fact(3, "waiting", tone(l))]));
        });
        part(ui, b, "callout", TONED, |ui, _, l, _| {
            parts::callout(ui, tone(l), Icon::Alert, "Stopped", "");
        });
        part(ui, b, "quiet", TONED, |ui, _, l, _| {
            parts::quiet(
                ui,
                "Waits for room",
                if l == Look::Error { TEXT2 } else { TEXT3 },
            );
        });
        part(ui, b, "cut", NORMAL, |ui, _, _, _| {
            parts::cut(
                ui,
                "A long line cut where it does not fit 14:41",
                regular(BODY),
                TEXT2,
            );
        });
        part(ui, b, "code_job", NORMAL, |ui, _, _, _| {
            let job = parts::code_job("the `prw` row", regular(BODY), TEXT2, ui);
            ui.label(job);
        });
        part(ui, b, "grid, row", NORMAL, |ui, _, _, id| {
            parts::grid(ui, id, 2, |ui| {
                parts::row(ui, "name", |ui| drop(ui.label("value")))
            });
        });
        part(ui, b, "action", TONED, |ui, b, l, id| {
            Controls::action(
                ui,
                b,
                Icon::Play,
                "Start",
                id,
                if l == Look::Error {
                    Kind::Danger
                } else {
                    Kind::Plain
                },
                vec![],
            );
        });
        part(ui, b, "menu_action", NORMAL, |ui, b, _, _| {
            Controls::menu_action(
                ui,
                b,
                Icon::Stop,
                "Stop all",
                Kind::Danger,
                vec![("Stop now", vec![])],
            );
        });
        part(ui, b, "pick_way", NORMAL, |ui, _, _, _| {
            Controls::pick_way(
                ui,
                Icon::Pause,
                "Pause",
                Kind::Plain,
                vec![("Pause here", vec![])],
            );
        });
        part(ui, b, "row_action", NORMAL, |ui, b, _, id| {
            Controls::row_action(ui, b, Icon::Park, "Park", id, vec![]);
        });
        part(ui, b, "walk", NORMAL, |ui, _, _, _| {
            Controls::walk(ui, Icon::Left, "Yesterday", true);
        });
        part(ui, b, "controls::quiet", NORMAL, |ui, b, l, id| {
            Controls::quiet(ui, b, Icon::Close, "Close", id, l == Look::Normal, vec![]);
        });
        part(ui, b, "quiet_why", NORMAL, |ui, b, _, id| {
            Controls::quiet_why(
                ui,
                b,
                Icon::Session,
                "Session",
                id,
                Some("No session runs"),
                vec![],
            );
        });
        part(ui, b, "quiet_tip", NORMAL, |ui, b, _, id| {
            Controls::quiet_tip(
                ui,
                b,
                Icon::Restart,
                "Run now",
                id,
                "Starts it",
                None,
                vec![],
            );
        });
        part(ui, b, "switch", NORMAL, |ui, _, _, id| {
            controls::switch(ui, &mut true, id, "A switch");
        });
        part(ui, b, "checkbox", NORMAL, |ui, _, _, _| {
            controls::checkbox(ui, &mut true, "A checkbox");
        });
        part(ui, b, "flip", NORMAL, |ui, b, _, id| {
            Controls::flip(ui, b, id, false, |_| vec![])
        });
        part(ui, b, "dropdown", NORMAL, |ui, _, _, id| {
            Controls::dropdown(ui, id, "one", &["one", "two"], &[]);
        });
        part(ui, b, "pick", NORMAL, |ui, b, _, id| {
            Controls::pick(ui, b, id, "one", &["one", "two"], &[], None, |_| vec![]);
        });
        part(ui, b, "pick_barred", NORMAL, |ui, b, _, id| {
            let barred = ["two".to_string()];
            Controls::pick_barred(
                ui,
                b,
                id,
                "one",
                &["one", "two"],
                &[],
                None,
                &Barred {
                    options: &barred,
                    note: "never",
                },
                |_| vec![],
            );
        });
        part(ui, b, "web_link", NORMAL, |ui, _, _, _| {
            controls::web_link(ui, "A page", "https://example.invalid")
        });
        part(ui, b, "dot", NORMAL, |ui, _, l, _| {
            controls::dot(ui, tone(l).colour(), true);
        });
        part(ui, b, "striped", NORMAL, |ui, _, _, id| {
            Table::striped(ui, id)
                .column(Column::remainder())
                .body(|mut body| {
                    for n in ["first", "second"] {
                        body.row(CONTROL_HIGH, |mut row| {
                            row.col(|ui| drop(ui.label(n)));
                        });
                    }
                });
        });
    });
    ui.separator();
    let rows = ["first", "second", "third"].map(|n| Row {
        name: n.into(),
        title: n.into(),
        cells: vec!["14:41".into(), n.into(), "M".into()],
        ..Row::default()
    });
    let columns = [
        col("When", Cell::Time),
        col("Title", Cell::Title),
        col("Size", Cell::Size),
    ];
    let from = ui.cursor().min;
    table(
        ui,
        b,
        Table {
            key: "PARTS SHEET",
            columns: &columns,
            actions: &[],
            menu: &[],
            act: &nothing,
            first: 3,
        },
        rows.into(),
    );
    let at = eframe::egui::Rect::from_min_max(from, ui.min_rect().max);
    parts::record(ui, "PART table", at, at);
}
