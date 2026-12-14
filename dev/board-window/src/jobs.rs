use crate::cards::{part, section, Head};
use crate::controls::{dot, Controls, QuietTip};
use crate::parts::Fact;
use crate::pausewhy;
use crate::read::{
    job_session, jobs as jobs_of, sessions as sessions_of, shares as shares_of, tests_job,
};
use crate::reader::holds::pause_id;
use crate::reader::jobclock::LastTone;
use crate::reader::jobrows::Job;
use crate::rowstate::RowState;
use crate::run::{cmd, Cmd};
use crate::runners::{share, share_words, Share};
use crate::sessionview::{Target, View};
use crate::tables::{head_cell, inset, HEAD_HIGH};
use crate::tips::Tips;
use crate::widths::Widths;
use crate::Board;
use eframe::egui::{self, Align, Layout, RichText, Ui};
use egui_extras::Column;
use prw_ui::icons::Icon;
use prw_ui::tables::TableParts;
use prw_ui::theme::{self, regular, Tone, BODY, CONTROL_HIGH};

pub struct Jobs;

impl Jobs {
    pub fn card(ui: &mut Ui, b: &mut Board) {
        section(
            ui,
            b,
            false,
            &Head::new("JOBS", "Jobs").facts(Self::counts(&jobs_of(&b.read))),
            |_, _| {},
            |ui, b| {
                Self::table(ui, b);
                part(
                    ui,
                    b,
                    false,
                    &Head::new("JOBSET", "Settings").named("Jobs settings"),
                    |_, _| {},
                    crate::jobset::settings,
                );
            },
        );
    }

    pub fn body(ui: &mut Ui, b: &mut Board) {
        Self::table(ui, b);
        part(
            ui,
            b,
            false,
            &Head::new("JOBSET", "Jobs settings").named("Jobs settings"),
            |_, _| {},
            crate::jobset::settings,
        );
    }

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

    fn run_now(key: &str, running: bool) -> Result<Cmd, &'static str> {
        match key {
            "groom" | "docsweep" | "docsfull" | "dig" | "optimizer" if running => {
                Err(Tips::tip("Running", key))
            }
            "groom" => Ok(cmd(&["groom-check", "start"])),
            "docsweep" => Ok(cmd(&["docsweep", "start"])),
            "docsfull" => Ok(cmd(&["docsweep", "start", "--full"])),
            "dig" => Ok(cmd(&["dig", "start"])),
            "optimizer" => Ok(cmd(&["optimizer", "start"])),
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
        if Controls::quiet_why(
            ui,
            b,
            Icon::Sessions,
            "Session",
            key,
            why.as_deref(),
            vec![],
        ) {
            match (key, live) {
                ("tests", _) => b.read_suite(&tag),
                (_, Some(live)) => b.open_session("jobs", Target::of_runner(&live)),
                _ => {}
            }
        }
    }

    fn next_room(room: f32, others: [f32; 4]) -> f32 {
        let taken = others.iter().sum::<f32>() + 3.0 * CONTROL_HIGH + 40.0;
        (room - taken).clamp(90.0, room * 0.4)
    }

    fn table(ui: &mut Ui, b: &mut Board) {
        let t = theme::tokens(ui.ctx());
        let has_shares = crate::runners::show_shares(&b.read);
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
        let share_w = if has_shares {
            Self::col_width(
                ctx,
                "Share of use",
                rows.iter().map(|(_, s)| s.words.clone()),
                4.0,
            )
        } else {
            0.0
        };
        let room = ui.available_width();
        let next_w = Self::col_width(
            ctx,
            "Next run",
            rows.iter()
                .filter(|(j, _)| j.why.is_none())
                .map(|(j, _)| j.next.clone()),
            0.0,
        )
        .min(Self::next_room(room, [job_w, state_w, last_min, share_w]));
        egui::ScrollArea::horizontal()
            .id_salt("jobs scroll")
            .show(ui, |ui| {
                ui.set_max_width(room);
                inset(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    let mut table = TableParts::striped(ui, ("jobs", has_shares))
                        .column(Column::exact(CONTROL_HIGH))
                        .column(Column::exact(CONTROL_HIGH))
                        .column(Column::exact(job_w))
                        .column(Column::exact(state_w))
                        .column(Column::remainder().at_least(last_min).clip(true))
                        .column(Column::exact(next_w))
                        .column(Column::exact(CONTROL_HIGH));
                    if has_shares {
                        table = table.column(Column::exact(share_w));
                    }
                    let heads: &[&str] = if has_shares {
                        &[
                            "",
                            "",
                            "Job",
                            "State",
                            "Last run",
                            "Next run",
                            "",
                            "Share of use",
                        ]
                    } else {
                        &["", "", "Job", "State", "Last run", "Next run", ""]
                    };
                    table
                        .header(HEAD_HIGH, |mut h| {
                            for name in heads {
                                h.col(|ui| {
                                    head_cell(ui);
                                    if *name == "Job" {
                                        ui.add_space(8.0 + ui.spacing().item_spacing.x);
                                    }
                                    ui.add(
                                        egui::Label::new(RichText::new(*name).color(t.faint))
                                            .truncate(),
                                    );
                                });
                            }
                        })
                        .body(|mut body| {
                            for (j, s) in rows {
                                let tone = match (j.paused, j.running) {
                                    (true, _) => Tone::Amber,
                                    (false, true) => Tone::Green,
                                    (false, false) => Tone::Muted,
                                };
                                body.row(CONTROL_HIGH, |mut row| {
                                    row.col(|ui| {
                                        let lane = if j.key == "tests" {
                                            "tests"
                                        } else {
                                            pause_id(&j.key)
                                        };
                                        if j.paused {
                                            Controls::quiet(
                                                ui,
                                                b,
                                                Icon::Play,
                                                "Resume job",
                                                &j.key,
                                                true,
                                                cmd(&["resume", lane]),
                                            );
                                        } else if Controls::quiet(
                                            ui,
                                            b,
                                            Icon::Pause,
                                            "Pause job",
                                            &j.key,
                                            true,
                                            vec![],
                                        ) {
                                            pausewhy::ask(
                                                ui.ctx(),
                                                pausewhy::Ask::new(
                                                    "Why pause job?",
                                                    format!("Pause job {}", j.key).trim(),
                                                    cmd(&["pause", lane]),
                                                ),
                                            );
                                        }
                                    });
                                    row.col(|ui| Self::session_cell(ui, b, &j.key));
                                    row.col(|ui| {
                                        dot(ui, tone.colour(t), true);
                                        ui.label(RichText::new(&j.name).color(t.text));
                                    });
                                    row.col(|ui| {
                                        let res =
                                            ui.label(RichText::new(&j.state).color(tone.colour(t)));
                                        if !j.tip.is_empty() {
                                            res.on_hover_text(&j.tip);
                                        }
                                    });
                                    row.col(|ui| {
                                        if let Some(why) = &j.why {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(why).color(Tone::Red.colour(t)),
                                                )
                                                .truncate()
                                                .show_tooltip_when_elided(false),
                                            )
                                            .on_hover_text(why);
                                        } else {
                                            let res = ui.add(
                                                egui::Label::new(RichText::new(&j.last).color(
                                                    match j.last_tone {
                                                        LastTone::Plain => t.muted,
                                                        LastTone::Good => Tone::Green.colour(t),
                                                        LastTone::Bad => Tone::Red.colour(t),
                                                    },
                                                ))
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
                                                    RichText::new(&j.next).color(t.muted),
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
                                            &QuietTip {
                                                icon: Icon::Refresh,
                                                name: "Run now",
                                                owner: &j.key,
                                                tip: hover,
                                            },
                                            why,
                                            calls,
                                        );
                                    });
                                    if has_shares {
                                        row.col(|ui| {
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    share_words(ui, &s);
                                                },
                                            );
                                        });
                                    }
                                });
                            }
                        })
                });
            });
        View::under(ui, b, "jobs");
    }
}
