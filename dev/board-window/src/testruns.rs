use crate::cards::{part, Head};
use crate::lanecmd::LaneCmd;
use crate::parts::{grid, row};
use crate::reader::testsjob::{JobState, Outcome, TestsJob};
use crate::{Board, Error};
use eframe::egui::{RichText, Ui};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, semibold, Tone, BODY};

pub struct TestRuns;

impl TestRuns {
    pub fn show(ui: &mut Ui, b: &mut Board) {
        part(
            ui,
            b,
            false,
            &Head::new("TESTS TEST RUNS", "Test runs").actions_width(LaneCmd::tests_job_w(ui, b)),
            LaneCmd::tests_job,
            |ui, b| Self::tests_rows(ui, &b.snap.tests_job),
        );
    }

    fn tests_rows(ui: &mut Ui, job: &Result<TestsJob, Error>) {
        let t = theme::tokens(ui.ctx());
        grid(ui, "testfix tests job", 2, |ui| match job {
            Err(why) => row(ui, "Last run", |ui| {
                ui.label(RichText::new(why.to_string()).color(t.red));
            }),
            Ok(job) => {
                row(ui, "Last run", |ui| Self::last_run(ui, job));
                if !job.sonar.is_empty() {
                    row(ui, "SonarQube", |ui| {
                        ui.label(RichText::new(&job.sonar).color(t.faint));
                    });
                }
            }
        });
    }

    fn last_run(ui: &mut Ui, job: &TestsJob) {
        let t = theme::tokens(ui.ctx());
        let (icon, tone, words) = match job.result {
            Some(Outcome::Failed) => (
                Icon::Failed,
                Tone::Amber,
                format!("{} failing, {} queued", job.failed.len(), job.queued()),
            ),
            Some(Outcome::Passed) => (Icon::Check, Tone::Green, "0 failing".to_string()),
            None => (
                Icon::Pending,
                Tone::Muted,
                match job.state {
                    JobState::Running => "running",
                    JobState::Off => "not running",
                    JobState::Paused => "paused",
                    _ => "no run yet",
                }
                .to_string(),
            ),
        };
        if !job.tag.is_empty() {
            ui.label(RichText::new(&job.tag).font(semibold(BODY)).color(t.text));
        }
        ui.add(icon.image(theme::ICON_BOX).tint(tone.colour(t)));
        ui.label(RichText::new(words).color(tone.colour(t)));
    }
}
