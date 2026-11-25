// The Jobs card under Runners (DECISIONS "Background Claude jobs are jobs, not runners. One Jobs table shows them, and
// each has its own model, effort and source", 2026-11-07): one row each for Groom, Docs sweep, Doctors, Errors
// triage, the release cut, the tests job and the Windows and Linux check, in the Runners table's look. Each row starts with its Pause (Resume while paused: "I want to be able to pause
// any job I want", "put the pause before the session button", the maintainer, 2026-11-07), then has Session, its state,
// last run, next run (its time and rule: jobclock.rs; "on Resume" while paused), Run now and its share of
// the week as a percent; an unreadable clock is a reason in red in place of
// Last and Next. Run now is the flat Restart icon on every row, greyed with its reason where it cannot act: no bordered
// button with words sits inside a table (the maintainer, 2026-11-07: "this button style has no place inside a table").
// Under the table, the card's own Settings part (jobset.rs).
use crate::cards::{part, section, Head};
use crate::controls::{dot, Controls};
use crate::icons::Icon;
use crate::parts::Fact;
use crate::read::{
    job_session, jobs as jobs_of, sessions as sessions_of, shares as shares_of, tests_job,
};
use crate::reader::holds::pause_id;
use crate::reader::jobrows::Job;
use crate::rowstate::RowState;
use crate::run::{cmd, Cmd};
use crate::runners::{share, share_words, Share};
use crate::sessionview::{Target, View};
use crate::tables::{head_cell, inset, HEAD_HIGH};
use crate::theme::{regular, Tone, BODY, CONTROL_HIGH, TEXT, TEXT2, TEXT3};
use crate::tips::Tips;
use crate::widths::Widths;
use crate::Board;
use eframe::egui::{self, Align, Layout, RichText, Ui};
use egui_extras::{Column, TableBuilder};

/// The Jobs card (its rows, run buttons and sessions), as one type
pub struct Jobs;

impl Jobs {
    /// The Jobs card: its title row, its table, then its own Settings part
    pub fn card(ui: &mut Ui, b: &mut Board) {
        section(
            ui,
            b,
            false,
            Head::new("JOBS", "Jobs").facts(Self::counts(&jobs_of(&b.read))),
            |_, _| {},
            |ui, b| {
                Self::table(ui, b);
                // named apart: the runners' Settings part has the same title, and a fold's name must tell them
                part(
                    ui,
                    b,
                    false,
                    Head::new("JOBSET", "Settings").named("Jobs settings"),
                    |_, _| {},
                    crate::jobset::settings,
                );
            },
        );
    }

    /// The Jobs title's counts: "N running" always, then "N paused" in amber above 0 (the maintainer, 2026-11-14)
    pub fn counts(rows: &[Job]) -> Vec<Fact> {
        let running = rows.iter().filter(|j| j.running).count();
        RowState::tally(
            (running, "running"),
            rows.iter().filter(|j| j.paused).count(),
            0,
        )
    }

    fn col_width(
        ctx: &egui::Context,
        head: &str,
        cells: impl Iterator<Item = String>,
        extra: f32,
    ) -> f32 {
        let h = Widths::text(ctx, head, regular(BODY));
        cells
            .map(|c| Widths::text(ctx, &c, regular(BODY)) + extra)
            .fold(h, f32::max)
            + 2.0
    }

    /// What Run now does on a job's row: its command, or why it cannot act. Groom and the docs sweep start by hand (not while
    /// one runs); the others start on their own cause or at their time
    fn run_now(key: &str, running: bool) -> Result<Cmd, &'static str> {
        match key {
            "groom" | "docsweep" if running => Err(Tips::tip("Running", key)),
            "groom" => Ok(cmd(&["groom-check", "start"])),
            "docsweep" => Ok(cmd(&["docsweep", "start"])),
            "finder" => {
                Err("The finder starts once a day when the Refactor lane holds under 3 items.")
            }
            "doctor" => Err("Doctors start on trouble, never by hand."),
            "release" => Err("The cut starts by itself on a feature, or a fix 24 h old."),
            "tests" => Err("The full suite runs in each release cut, before the tag."),
            "systems" => Err("The check starts after each release that changed crates/."),
            _ => Err("The errors triage starts on new errors, never by hand."),
        }
    }

    /// What a job's Session does: its tmux session's steps opened, the tests job's suite log read (it has no session to show), or why
    /// it cannot act. The release cut and the systems check run no session of their own
    fn session_cell(ui: &mut Ui, b: &mut Board, key: &str) {
        let tag = tests_job(&b.read).map(|t| t.tag).unwrap_or_default();
        let live = job_session(&b.read, key);
        let why = match key {
            "tests" => tag.is_empty().then(|| "No run yet.".to_string()),
            "release" | "systems" => Some("This job runs no session of its own.".to_string()),
            _ => match &live {
                Some(_) => None,
                None => sessions_of(&b.read)
                    .ps
                    .or_else(|| Some("No session runs now.".into())),
            },
        };
        if Controls::quiet_why(ui, b, Icon::Session, "Session", key, why.as_deref(), vec![]) {
            match (key, live) {
                ("tests", _) => b.read_suite(&tag),
                (_, Some(live)) => b.open_session("jobs", Target::of_runner(&live)),
                _ => {}
            }
        }
    }

    /// The most the Next run column takes: what the card has left after the other columns, never over 40% of it nor under 90 points
    fn next_room(room: f32, others: [f32; 4]) -> f32 {
        let taken = others.iter().sum::<f32>() + 3.0 * CONTROL_HIGH + 40.0; // Pause, Session and Run now; the gaps and the inset
        (room - taken).clamp(90.0, room * 0.4)
    }

    fn table(ui: &mut Ui, b: &mut Board) {
        let shares = shares_of(&b.read);
        let rows: Vec<(Job, Share)> = jobs_of(&b.read)
            .into_iter()
            .map(|j| {
                let s = share(&shares, &j.key);
                (j, s)
            })
            .collect();
        let ctx = ui.ctx();
        let job_w = Self::col_width(ctx, "Job", rows.iter().map(|(j, _)| j.name.clone()), 12.0);
        let state_w = Self::col_width(ctx, "State", rows.iter().map(|(j, _)| j.state.clone()), 0.0);
        let last_min = Widths::text(ctx, "Last run", regular(BODY)) + 2.0;
        let share_w = Self::col_width(
            ctx,
            "Share of use",
            rows.iter().map(|(_, s)| s.words.clone()),
            4.0,
        );
        let room = ui.available_width();
        let next_w = Self::col_width(
            ctx,
            "Next run",
            rows.iter()
                .filter(|(j, _)| j.why.is_none())
                .map(|(j, _)| j.next.clone()),
            0.0,
        )
        .min(Self::next_room(room, [job_w, state_w, last_min, share_w])); // a time, its line in words and its rule are long: cut, the whole on hover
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
                        .column(Column::exact(CONTROL_HIGH)) // Pause or Resume
                        .column(Column::exact(CONTROL_HIGH)) // Session
                        .column(Column::exact(job_w))
                        .column(Column::exact(state_w))
                        .column(Column::remainder().at_least(last_min).clip(true)) // takes the leftover room, its words cut
                        .column(Column::exact(next_w))
                        .column(Column::exact(CONTROL_HIGH)) // Run now
                        .column(Column::exact(share_w))
                        .header(HEAD_HIGH, |mut h| {
                            for name in [
                                "",
                                "",
                                "Job",
                                "State",
                                "Last run",
                                "Next run",
                                "",
                                "Share of use",
                            ] {
                                h.col(|ui| {
                                    head_cell(ui);
                                    if name == "Job" {
                                        ui.add_space(8.0 + ui.spacing().item_spacing.x);
                                        // the name starts after its dot
                                    }
                                    ui.add(
                                        egui::Label::new(RichText::new(name).color(TEXT3))
                                            .truncate(),
                                    );
                                });
                            }
                        })
                        .body(|mut body| {
                            for (j, s) in rows {
                                let tone = match (j.paused, j.running) {
                                    (true, _) => Tone::Warn,
                                    (false, true) => Tone::Good,
                                    (false, false) => Tone::Plain,
                                };
                                body.row(CONTROL_HIGH, |mut row| {
                                    row.col(|ui| {
                                        let (icon, name, verb) = if j.paused {
                                            (Icon::Play, "Resume job", "resume")
                                        } else {
                                            (Icon::Pause, "Pause job", "pause")
                                        };
                                        let lane = if j.key == "tests" {
                                            "tests"
                                        } else {
                                            pause_id(&j.key)
                                        }; // the tests job's Pause is its lane's
                                        Controls::quiet(
                                            ui,
                                            b,
                                            icon,
                                            name,
                                            &j.key,
                                            true,
                                            cmd(&[verb, lane]),
                                        );
                                    });
                                    row.col(|ui| Self::session_cell(ui, b, &j.key));
                                    row.col(|ui| {
                                        dot(ui, tone.colour(), true);
                                        ui.label(RichText::new(&j.name).color(TEXT));
                                    });
                                    row.col(|ui| {
                                        let res =
                                            ui.label(RichText::new(&j.state).color(tone.colour()));
                                        if !j.tip.is_empty() {
                                            res.on_hover_text(&j.tip);
                                        }
                                    });
                                    row.col(|ui| match &j.why {
                                        Some(why) => {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(why).color(Tone::Bad.colour()),
                                                )
                                                .truncate()
                                                .show_tooltip_when_elided(false),
                                            )
                                            .on_hover_text(why);
                                        }
                                        None => {
                                            let res = ui.add(
                                                egui::Label::new(
                                                    RichText::new(&j.last).color(TEXT2),
                                                )
                                                .truncate()
                                                .show_tooltip_when_elided(false),
                                            );
                                            if j.tip.is_empty() {
                                                res.on_hover_text(&j.last);
                                            } else {
                                                res.on_hover_text(format!("{}\n{}", j.last, j.tip));
                                            }
                                        }
                                    });
                                    row.col(|ui| {
                                        if j.why.is_none() {
                                            let res = ui.add(
                                                egui::Label::new(
                                                    RichText::new(&j.next).color(TEXT2),
                                                )
                                                .truncate()
                                                .show_tooltip_when_elided(false),
                                            );
                                            res.on_hover_text(if j.tip.is_empty() {
                                                j.next.clone()
                                            } else {
                                                format!("{}\n{}", j.next, j.tip)
                                            });
                                        }
                                    });
                                    row.col(|ui| {
                                        let (hover, why, calls) =
                                            match Self::run_now(&j.key, j.running) {
                                                Ok(calls) => {
                                                    (Tips::tip("Run now", &j.key), None, calls)
                                                }
                                                Err(why) => ("Run now", Some(why), vec![]),
                                            };
                                        Controls::quiet_tip(
                                            ui,
                                            b,
                                            Icon::Restart,
                                            "Run now",
                                            &j.key,
                                            hover,
                                            why,
                                            calls,
                                        );
                                    });
                                    row.col(|ui| {
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            share_words(ui, &s)
                                        })
                                        .inner
                                    });
                                });
                            }
                        })
                });
            });
        View::under(ui, b, "jobs");
    }
}
