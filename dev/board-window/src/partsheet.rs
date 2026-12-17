use crate::controls::{self, Barred, Controls, Kind, QuietTip};
use crate::parts::{self, fact};
use crate::tables::{col, nothing, table, Cell, Row, Table};
use crate::Board;
use eframe::egui::{RichText, TextWrapMode, Ui};
use egui_extras::Column;
use prw_ui::codespan;
use prw_ui::icons::Icon;
use prw_ui::theme::{self, regular, Tone, BODY, CONTROL_HIGH};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Look {
    Normal,
    Disabled,
    Busy,
    Error,
}

const LOOKS: [Look; 4] = [Look::Normal, Look::Disabled, Look::Busy, Look::Error];
const NORMAL: &[Look] = &[Look::Normal, Look::Disabled];
const TONED: &[Look] = &[Look::Normal, Look::Disabled, Look::Error];
const ALL: &[Look] = &LOOKS;

fn tone(look: Look) -> Tone {
    if look == Look::Error {
        Tone::Red
    } else {
        Tone::Green
    }
}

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
        let id = format!("{name} {look:?}");
        let at = ui
            .scope(|ui| {
                ui.set_min_width(ui.spacing().interact_size.x * 3.0);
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

pub fn sheet(ui: &mut Ui, b: &mut Board) {
    Board::set_up(ui.ctx());
    parts::start(ui.ctx());
    let t = theme::tokens(ui.ctx());
    parts::grid_least(ui, "parts sheet", 5, 60.0, |ui| {
        ui.label("");
        for l in LOOKS {
            ui.label(RichText::new(format!("{l:?}")).color(t.faint));
        }
        ui.end_row();
        part(ui, b, "pill", ALL, |ui, _, l, _| {
            parts::pill(ui, "Running", tone(l), l == Look::Busy);
        });
        part(ui, b, "pill_within", ALL, |ui, _, l, _| {
            parts::pill_within(
                ui,
                "A long mark",
                tone(l),
                l == Look::Busy,
                80.0,
                eframe::egui::Sense::hover(),
            );
        });
        part(ui, b, "facts", TONED, |ui, _, l, _| {
            ui.horizontal(|ui| parts::facts(ui, &[fact(3, "waiting", tone(l))]));
        });
        part(ui, b, "callout", TONED, |ui, _, l, _| {
            parts::callout(ui, tone(l), Icon::Warning, "Stopped", "");
        });
        part(ui, b, "quiet", TONED, |ui, _, l, _| {
            parts::quiet(
                ui,
                "Waits for room",
                if l == Look::Error { t.muted } else { t.faint },
            );
        });
        part(ui, b, "cut", NORMAL, |ui, _, _, _| {
            parts::cut(
                ui,
                "A long line cut where it does not fit 14:41",
                regular(BODY),
                t.muted,
            );
        });
        part(ui, b, "code_job", NORMAL, |ui, _, _, _| {
            let job = parts::code_job("the `prw` row", regular(BODY), t.muted, ui);
            codespan::label(ui, job, TextWrapMode::Wrap, false);
        });
        part(ui, b, "grid, row", NORMAL, |ui, _, _, id| {
            parts::grid(ui, id, 2, |ui| {
                parts::row(ui, "name", |ui| drop(ui.label("value")));
            });
        });
        part(ui, b, "grip", NORMAL, |ui, _, _, id| {
            let _ = parts::grip(ui, id);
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
                &[("Stop now", vec![])],
            );
        });
        part(ui, b, "pick_way", NORMAL, |ui, _, _, _| {
            Controls::pick_way(
                ui,
                Icon::Pause,
                "Pause",
                Kind::Plain,
                &[("Pause here", vec![])],
            );
        });
        part(ui, b, "row_action", NORMAL, |ui, b, _, id| {
            Controls::row_action(ui, b, Icon::Park, "Park", id, vec![]);
        });
        part(ui, b, "row_action_why", NORMAL, |ui, b, _, id| {
            Controls::row_action_why(
                ui,
                b,
                Icon::Refresh,
                "Let groom decide",
                id,
                Some("Groom already sets this"),
                vec![],
            );
        });
        part(ui, b, "walk", NORMAL, |ui, _, _, _| {
            Controls::walk(ui, Icon::Left, "Yesterday", true);
        });
        part(ui, b, "controls::quiet", NORMAL, |ui, b, l, id| {
            Controls::quiet(ui, b, Icon::Cross, "Close", id, l == Look::Normal, vec![]);
        });
        part(ui, b, "quiet_why", NORMAL, |ui, b, _, id| {
            Controls::session(ui, b, id, Some("No session runs"), false);
        });
        part(ui, b, "log", NORMAL, |ui, b, _, id| {
            Controls::log(ui, b, id, false);
        });
        part(ui, b, "quiet_tip", NORMAL, |ui, b, _, id| {
            Controls::quiet_tip(
                ui,
                b,
                &QuietTip {
                    icon: Icon::Refresh,
                    name: "Run now",
                    owner: id,
                    tip: "Starts it",
                },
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
            Controls::flip(ui, b, id, false, |_| vec![]);
        });
        part(ui, b, "dropdown", NORMAL, |ui, _, _, id| {
            Controls::dropdown(ui, id, "one", &["one", "two"], &[]);
        });
        part(ui, b, "dropdown_face", NORMAL, |ui, _, _, id| {
            let notes = ["first".to_string(), "second".to_string()];
            Controls::dropdown_face(ui, id, "one", "one \u{b7} first", &["one", "two"], &notes);
        });
        part(ui, b, "pick", NORMAL, |ui, b, _, id| {
            Controls::pick(ui, b, id, "one", &["one", "two"], None, |_| vec![]);
        });
        part(ui, b, "pick_noted", NORMAL, |ui, b, _, id| {
            let notes = ["first".to_string(), "second".to_string()];
            Controls::pick_noted(ui, b, id, "one", &["one", "two"], &notes, |_| vec![]);
        });
        part(ui, b, "pick_barred", NORMAL, |ui, b, _, id| {
            let barred = ["two".to_string()];
            Controls::pick_barred(
                ui,
                b,
                id,
                "one",
                &["one", "two"],
                &Barred {
                    options: &barred,
                    note: "never",
                },
                |_| vec![],
            );
        });
        part(ui, b, "web_link", NORMAL, |ui, _, _, _| {
            controls::web_link(ui, "A page", "https://example.invalid");
        });
        part(ui, b, "dot", NORMAL, |ui, _, l, _| {
            controls::dot(ui, tone(l).colour(t), true);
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
    ui.separator();
    let lines: Vec<String> = ["first line", "second line", "third line"]
        .into_iter()
        .map(String::from)
        .collect();
    let from = ui.cursor().min;
    parts::log_box(ui, b, "PARTS SHEET LOG", &lines, false);
    let at = eframe::egui::Rect::from_min_max(from, ui.min_rect().max);
    parts::record(ui, "PART log_box", at, at);
}
