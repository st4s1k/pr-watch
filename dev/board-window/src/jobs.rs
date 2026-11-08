// The Jobs table under Runners (DECISIONS "Background Claude jobs are jobs, not runners. One Jobs table shows them, and
// each has its own model, effort and source", 2026-11-07): one row each for Groom, Docs sweep, Doctors and Errors
// triage, in the Runners table's look. Each row has Session, its state, last run, next run ("on trouble" for the doctors
// and the triage), its share of the week, and Run now on Groom and Docs sweep; an unreadable clock is a reason in red in
// place of Last and Next.
use crate::cards::split;
use crate::controls::{action, button_face, dot, quiet_why, Kind};
use crate::icons::Icon;
use crate::read::{job_session, jobs as jobs_of, sessions as sessions_of, shares as shares_of, usage as usage_of};
use crate::run::cmd;
use crate::runners::{most_share, share, share_bar, Share};
use crate::sessionview::{self, Target};
use crate::tables::{head_cell, inset, HEAD_HIGH};
use crate::theme::{regular, Tone, BODY, CONTROL_HIGH, TEXT, TEXT2, TEXT3};
use crate::tips::tip;
use crate::widths::width;
use crate::Board;
use eframe::egui::{self, Align, Layout, RichText, Ui};
use egui_extras::{Column, TableBuilder};

/// The Share column's bar is fixed, so Run now and the share always show
const SHARE_BAR: f32 = 80.0;

fn col_width(ctx: &egui::Context, head: &str, cells: impl Iterator<Item = String>, extra: f32) -> f32 {
    let h = width(ctx, head, regular(BODY));
    cells.map(|c| width(ctx, &c, regular(BODY)) + extra).fold(h, f32::max) + 2.0
}

pub fn jobs(ui: &mut Ui, b: &mut Board) {
    split(ui);
    let (shares, unit) = (shares_of(&b.read), usage_of(&b.read).week_unit);
    let most = most_share(&shares, unit);
    let rows: Vec<(crate::reader::jobrows::Job, Share)> = jobs_of(&b.read)
        .into_iter()
        .map(|j| {
            let s = share(&shares, unit, &j.key);
            (j, s)
        })
        .collect();
    let ctx = ui.ctx();
    let label_w = rows
        .iter()
        .map(|(_, s)| width(ctx, &s.words, regular(BODY)))
        .fold(0.0, f32::max);
    let job_w = col_width(ctx, "Job", rows.iter().map(|(j, _)| j.name.clone()), 12.0);
    let state_w = col_width(ctx, "State", rows.iter().map(|(j, _)| j.state.clone()), 0.0);
    let last_min = width(ctx, "Last run", regular(BODY)) + 2.0;
    let next_w = col_width(
        ctx,
        "Next run",
        rows.iter().filter(|(j, _)| j.why.is_none()).map(|(j, _)| j.next.clone()),
        0.0,
    );
    let run_w = width(ctx, "Run now", regular(BODY)) + 26.0;
    let share_w = label_w + 4.0 + SHARE_BAR + 2.0 * 3.0; // the words' slot, the bar and the gaps around them
    let room = ui.available_width();
    egui::ScrollArea::horizontal()
        .id_salt("jobs scroll")
        .show(ui, |ui| {
            ui.set_max_width(room);
            inset(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                TableBuilder::new(ui)
                    .id_salt("jobs")
                    .vscroll(false)
                    .striped(true)
                    .cell_layout(Layout::left_to_right(Align::Center))
                    .column(Column::exact(CONTROL_HIGH))
                    .column(Column::exact(job_w))
                    .column(Column::exact(state_w))
                    .column(Column::remainder().at_least(last_min).clip(true)) // takes the leftover room, its words cut
                    .column(Column::exact(next_w))
                    .column(Column::exact(run_w))
                    .column(Column::exact(share_w))
                    .header(HEAD_HIGH, |mut h| {
                        for name in ["", "Job", "State", "Last run", "Next run", "", "Share of the week"] {
                            h.col(|ui| {
                                head_cell(ui);
                                ui.add(egui::Label::new(RichText::new(name).color(TEXT3)).truncate());
                            });
                        }
                    })
                    .body(|mut body| {
                        for (j, s) in rows {
                            let tone = if j.running { Tone::Good } else { Tone::Plain };
                            body.row(CONTROL_HIGH, |mut row| {
                                row.col(|ui| {
                                    let session = job_session(&b.read, &j.key);
                                    let why = if let Some(s) = &session {
                                        crate::sessionview::no_steps(s)
                                    } else {
                                        sessions_of(&b.read).ps.or_else(|| Some("No session runs now.".into()))
                                    };
                                    if quiet_why(ui, b, Icon::Session, "Session", &j.key, why.as_deref(), vec![]) {
                                        if let Some(live) = session {
                                            b.open_session("jobs", Target::of_runner(&live));
                                        }
                                    }
                                });
                                row.col(|ui| {
                                    dot(ui, tone.colour(), true);
                                    ui.label(RichText::new(&j.name).color(TEXT));
                                });
                                row.col(|ui| {
                                    let res = ui.label(RichText::new(&j.state).color(tone.colour()));
                                    if !j.tip.is_empty() {
                                        res.on_hover_text(&j.tip);
                                    }
                                });
                                row.col(|ui| match &j.why {
                                    Some(why) => {
                                        ui.add(egui::Label::new(RichText::new(why).color(Tone::Bad.colour())).truncate().show_tooltip_when_elided(false))
                                            .on_hover_text(why);
                                    }
                                    None => {
                                        let res = ui.add(egui::Label::new(RichText::new(&j.last).color(TEXT2)).truncate().show_tooltip_when_elided(false));
                                        if j.tip.is_empty() {
                                            res.on_hover_text(&j.last);
                                        } else {
                                            res.on_hover_text(format!("{}\n{}", j.last, j.tip));
                                        }
                                    }
                                });
                                row.col(|ui| {
                                    if j.why.is_none() {
                                        let res = ui.label(RichText::new(&j.next).color(TEXT2));
                                        if !j.tip.is_empty() {
                                            res.on_hover_text(&j.tip);
                                        }
                                    }
                                });
                                row.col(|ui| {
                                    ui.push_id(&j.key, |ui| {
                                        ui.spacing_mut().button_padding = egui::vec2(3.0, 2.0);
                                        ui.spacing_mut().icon_spacing = 2.0;
                                        let tool = match j.key.as_str() {
                                            "groom" => Some("groom-check"),
                                            "docsweep" => Some("docsweep"),
                                            _ => None,
                                        };
                                        if let Some(tool) = tool {
                                            if j.running {
                                                ui.add_enabled(false, button_face(Icon::Play, "Running", Kind::Plain))
                                                    .on_disabled_hover_text(tip("Running", &j.key));
                                            } else {
                                                action(ui, b, Icon::Play, "Run now", &j.key, Kind::Plain, cmd(&[tool, "start"]));
                                            }
                                        }
                                    });
                                });
                                row.col(|ui| share_bar(ui, s.bar / most, &s, label_w));
                            });
                        }
                    })
            });
        });
    sessionview::under(ui, b, "jobs");
}
