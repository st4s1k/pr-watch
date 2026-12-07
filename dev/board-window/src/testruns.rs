use crate::cards::{part, Head};
use crate::lanecmd::LaneCmd;
use crate::parts::{grid, row};
use crate::read::tests_job;
use crate::reader::testsjob::{JobState, Outcome, TestsJob};
use crate::theme::{semibold, Tone, BODY, RED, TEXT, TEXT3};
use crate::{Board, Error};
use eframe::egui::{RichText, Ui};
use prw_ui::icons::Icon;

pub struct TestRuns;

impl TestRuns {
    pub fn show(ui: &mut Ui, b: &mut Board) {
        part(
            ui,
            b,
            false,
            &Head::new("TESTS TEST RUNS", "Test runs"),
            LaneCmd::tests_job,
            |ui, b| Self::tests_rows(ui, &tests_job(&b.read)),
        );
    }

    fn tests_rows(ui: &mut Ui, job: &Result<TestsJob, Error>) {
        grid(ui, "testfix tests job", 2, |ui| match job {
            Err(why) => row(ui, "Last run", |ui| {
                ui.label(RichText::new(why.to_string()).color(RED));
            }),
            Ok(job) => {
                row(ui, "Last run", |ui| Self::last_run(ui, job));
                if !job.sonar.is_empty() {
                    row(ui, "SonarQube", |ui| {
                        ui.label(RichText::new(&job.sonar).color(TEXT3));
                    });
                }
            }
        });
    }

    fn last_run(ui: &mut Ui, job: &TestsJob) {
        let (icon, tone, words) = match job.result {
            Some(Outcome::Failed) => (
                Icon::Failed,
                Tone::Warn,
                format!("{} failing, {} queued", job.failed.len(), job.queued()),
            ),
            Some(Outcome::Passed) => (Icon::Check, Tone::Good, "0 failing".to_string()),
            None => (
                Icon::Pending,
                Tone::Plain,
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
            ui.label(RichText::new(&job.tag).font(semibold(BODY)).color(TEXT));
        }
        ui.add(icon.image(16.0).tint(tone.colour()));
        ui.label(RichText::new(words).color(tone.colour()));
    }
}
