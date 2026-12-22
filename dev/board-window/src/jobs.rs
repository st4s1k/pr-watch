use crate::cards::{part, section, Head};
use crate::controls::{dot, Controls, QuietTip};
use crate::parts::Fact;
use crate::pausewhy;
use crate::reader::holds::pause_id;
use crate::reader::jobclock::LastTone;
use crate::reader::jobrows::Job;
use crate::rowstate::RowState;
use crate::run::{cmd, Cmd};
use crate::runners::{after_dot, share, share_words, Share};
use crate::sessionview::{Target, View};
use crate::tables::{head_cell, inset, HEAD_HIGH};
use crate::tips::Tips;
use crate::widths::Widths;
use crate::Board;
use eframe::egui::{self, Align, Color32, Layout, RichText, Ui};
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
            &Head::new("JOBS", "Jobs").facts(Self::counts(&b.snap.jobs)),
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
    }

    pub fn counts(rows: &[Job]) -> Vec<Fact> {
        let running = rows.iter().filter(|j| j.running).count();
        RowState::tally(
            (running, "running"),
            rows.iter().filter(|j| j.paused).count(),
            0,
        )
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
            _ => Err("The errors triage starts on new errors, never by hand."),
        }
    }

    fn session_cell(ui: &mut Ui, b: &mut Board, key: &str) {
        let tag = b
            .snap
            .tests_job
            .as_ref()
            .as_ref()
            .map(|t| t.tag.clone())
            .unwrap_or_default();
        let live = b.snap.job_session(key).cloned();
        let why = match key {
            "tests" => tag.is_empty().then(|| "No run yet.".to_string()),
            "release" => Some("This job runs no session of its own.".to_string()),
            _ => match &live {
                Some(_) => None,
                None => b
                    .snap
                    .sessions
                    .ps
                    .clone()
                    .or_else(|| Some("No session runs now.".into())),
            },
        };
        if Controls::session(ui, b, key, why.as_deref(), false) {
            match (key, live) {
                ("tests", _) => b.read_suite(&tag),
                (_, Some(live)) => b.open_session("jobs", Target::of_runner(&live)),
                _ => {}
            }
        }
    }

    fn table(ui: &mut Ui, b: &mut Board) {
        let has_shares = crate::runners::show_shares(&b.snap);
        let rows: Vec<JobRow> = b
            .snap
            .jobs
            .iter()
            .map(|job| JobRow {
                job: job.clone(),
                share: share(&b.snap.shares, &job.key),
            })
            .collect();
        inset(ui, |ui| {
            ui.spacing_mut().item_spacing.x = COL_GAP;
            let cols = JobCols::of(ui, &rows, has_shares);
            let mut table = TableParts::striped(ui, ("jobs", cols.shown.len()));
            for (_, width) in &cols.shown {
                table = table.column(Column::exact(*width).clip(true));
            }
            table
                .header(HEAD_HIGH, |mut h| {
                    for (col, _) in &cols.shown {
                        h.col(|ui| col.head(ui));
                    }
                })
                .body(|mut body| {
                    for row in &rows {
                        body.row(CONTROL_HIGH, |mut line| {
                            for (col, _) in &cols.shown {
                                line.col(|ui| row.cell(ui, b, *col, &cols));
                            }
                        });
                    }
                });
        });
        View::under(ui, b, "jobs");
    }
}

const COL_GAP: f32 = 3.0;
const STATE_LEAST: f32 = 70.0;
const NEXT_LEAST: f32 = 90.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum JobCol {
    Pause,
    Session,
    Name,
    State,
    Last,
    Next,
    Run,
    Share,
}

impl JobCol {
    const ALL: [JobCol; 8] = [
        JobCol::Pause,
        JobCol::Session,
        JobCol::Name,
        JobCol::State,
        JobCol::Last,
        JobCol::Next,
        JobCol::Run,
        JobCol::Share,
    ];
    const FIRST_TO_GO: [JobCol; 3] = [JobCol::Share, JobCol::Next, JobCol::Last];

    fn words(self) -> &'static str {
        match self {
            JobCol::Pause | JobCol::Session | JobCol::Run => "",
            JobCol::Name => "Job",
            JobCol::State => "State",
            JobCol::Last => "Last run",
            JobCol::Next => "Next run",
            JobCol::Share => "Share of use",
        }
    }

    fn head(self, ui: &mut Ui) {
        head_cell(ui);
        if self == JobCol::Name {
            after_dot(ui);
        }
        let faint = theme::tokens(ui.ctx()).faint;
        ui.add(egui::Label::new(RichText::new(self.words()).color(faint)).truncate());
    }
}

struct JobCols {
    shown: Vec<(JobCol, f32)>,
}

impl JobCols {
    fn of(ui: &Ui, rows: &[JobRow], has_shares: bool) -> Self {
        let room = ui.available_width();
        let natural = |col| Self::natural(ui, col, rows);
        let least = |col| {
            let most = match col {
                JobCol::State => STATE_LEAST,
                JobCol::Next => NEXT_LEAST,
                JobCol::Last => Self::text(ui, col.words()),
                _ => f32::INFINITY,
            };
            natural(col).min(most)
        };
        let mut kept: Vec<JobCol> = JobCol::ALL.into();
        kept.retain(|col| has_shares || *col != JobCol::Share);
        let taken = |kept: &[JobCol]| {
            let gaps = u16::try_from(kept.len().saturating_sub(1)).map_or(0.0, f32::from);
            kept.iter().map(|c| least(*c)).sum::<f32>() + gaps * COL_GAP
        };
        for gone in JobCol::FIRST_TO_GO {
            if taken(&kept) > room {
                kept.retain(|col| *col != gone);
            }
        }
        let mut left = room - taken(&kept);
        let mut shown: Vec<(JobCol, f32)> = kept.iter().map(|c| (*c, least(*c))).collect();
        for (col, width) in &mut shown {
            if matches!(col, JobCol::State | JobCol::Next) {
                let more = (natural(*col) - *width).min(left).max(0.0);
                *width += more;
                left -= more;
            }
        }
        let rest = if kept.contains(&JobCol::Last) {
            JobCol::Last
        } else {
            JobCol::Name
        };
        for (_, width) in shown.iter_mut().filter(|(col, _)| *col == rest) {
            *width = (*width + left).max(CONTROL_HIGH);
        }
        Self { shown }
    }

    fn text(ui: &Ui, words: &str) -> f32 {
        Widths::text(ui.ctx(), words, regular(BODY)) + 2.0
    }

    fn natural(ui: &Ui, col: JobCol, rows: &[JobRow]) -> f32 {
        let dot = match col {
            JobCol::Pause | JobCol::Session | JobCol::Run => return CONTROL_HIGH,
            JobCol::Name => theme::DOT_BOX.x + ui.spacing().item_spacing.x,
            JobCol::Share => theme::SMALL_GAP,
            JobCol::State | JobCol::Last | JobCol::Next => 0.0,
        };
        rows.iter()
            .map(|row| Self::text(ui, row.words(col)))
            .fold(Self::text(ui, col.words()), f32::max)
            + dot
    }

    fn has(&self, col: JobCol) -> bool {
        self.shown.iter().any(|(own, _)| *own == col)
    }
}

struct JobRow {
    job: Job,
    share: Share,
}

impl JobRow {
    fn words(&self, col: JobCol) -> &str {
        let j = &self.job;
        match col {
            JobCol::Pause | JobCol::Session | JobCol::Run => "",
            JobCol::Name => &j.name,
            JobCol::State => &j.state,
            JobCol::Last => j.why.as_deref().unwrap_or(&j.last),
            JobCol::Next if j.why.is_some() => "",
            JobCol::Next => &j.next,
            JobCol::Share => &self.share.words,
        }
    }

    fn tone(&self) -> Tone {
        match (self.job.paused, self.job.running) {
            (true, _) => Tone::Amber,
            (false, true) => Tone::Green,
            (false, false) => Tone::Muted,
        }
    }

    fn left_out(&self, cols: &JobCols) -> Vec<String> {
        [JobCol::Last, JobCol::Next, JobCol::Share]
            .into_iter()
            .filter(|col| !cols.has(*col) && !self.words(*col).is_empty())
            .flat_map(|col| {
                let why = self.share.why.clone().filter(|_| col == JobCol::Share);
                [Some(format!("{}: {}", col.words(), self.words(col))), why]
            })
            .flatten()
            .collect()
    }

    fn cell(&self, ui: &mut Ui, b: &mut Board, col: JobCol, cols: &JobCols) {
        let t = theme::tokens(ui.ctx());
        let j = &self.job;
        match col {
            JobCol::Pause => self.pause(ui, b),
            JobCol::Session => Jobs::session_cell(ui, b, &j.key),
            JobCol::Name => {
                dot(ui, self.tone().colour(t), true);
                ui.add(egui::Label::new(RichText::new(&j.name).color(t.text)).truncate());
            }
            JobCol::State => {
                let hover = [vec![j.state.clone(), j.tip.clone()], self.left_out(cols)].concat();
                Self::said(ui, &j.state, self.tone().colour(t), hover);
            }
            JobCol::Last => {
                let (colour, hover) = match (&j.why, j.last_tone) {
                    (Some(_), _) => (Tone::Red.colour(t), String::new()),
                    (None, LastTone::Plain) => (t.muted, j.tip.clone()),
                    (None, LastTone::Good) => (Tone::Green.colour(t), j.tip.clone()),
                    (None, LastTone::Bad) => (Tone::Red.colour(t), j.tip.clone()),
                };
                let words = self.words(col);
                Self::said(ui, words, colour, vec![words.to_string(), hover]);
            }
            JobCol::Next => {
                let words = self.words(col);
                if !words.is_empty() {
                    Self::said(ui, words, t.muted, vec![words.to_string(), j.tip.clone()]);
                }
            }
            JobCol::Run => self.run(ui, b),
            JobCol::Share => {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    share_words(ui, &self.share);
                });
            }
        }
    }

    fn said(ui: &mut Ui, words: &str, colour: Color32, mut hover: Vec<String>) {
        hover.retain(|line| !line.is_empty());
        let label = egui::Label::new(RichText::new(words).color(colour))
            .truncate()
            .show_tooltip_when_elided(false);
        ui.add(label).on_hover_text(hover.join("\n"));
    }

    fn pause(&self, ui: &mut Ui, b: &mut Board) {
        let key = &self.job.key;
        let lane = if key == "tests" {
            "tests"
        } else {
            pause_id(key)
        };
        if self.job.paused {
            let calls = cmd(&["resume", lane]);
            Controls::quiet(ui, b, Icon::Play, "Resume job", key, true, calls);
        } else if Controls::quiet(ui, b, Icon::Pause, "Pause job", key, true, vec![]) {
            pausewhy::ask(
                ui.ctx(),
                pausewhy::Ask::new(
                    "Why pause job?",
                    format!("Pause job {key}").trim(),
                    cmd(&["pause", lane]),
                ),
            );
        }
    }

    fn run(&self, ui: &mut Ui, b: &mut Board) {
        let j = &self.job;
        let (tip, why, calls) = match Jobs::run_now(&j.key, j.running) {
            Ok(calls) => (Tips::tip("Run now", &j.key), None, calls),
            Err(why) => ("Run now", Some(why), vec![]),
        };
        let face = QuietTip {
            icon: Icon::Refresh,
            name: "Run now",
            owner: &j.key,
            tip,
        };
        Controls::quiet_tip(ui, b, &face, why, calls);
    }
}
