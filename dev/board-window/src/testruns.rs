// The Tests lane's Test runs part, under its In flight: the tests job's last run and SonarQube note, and its Start, Pause,
// Resume and Log buttons in the part's title row (the item: the runner is In flight's, the job is this part's).
use crate::cards::{part, Head};
use crate::icons::Icon;
use crate::lanecmd::LaneCmd;
use crate::parts::{grid, row};
use crate::read::tests_job;
use crate::reader::testsjob::{JobState, Outcome, TestsJob};
use crate::theme::{semibold, Tone, BODY, RED, TEXT, TEXT3};
use crate::{Board, Error};
use eframe::egui::{RichText, Ui};

/// The Tests lane's Test runs part
pub struct TestRuns;

impl TestRuns {
    pub fn show(ui: &mut Ui, b: &mut Board) {
        part(
            ui,
            b,
            false,
            Head::new("TESTS TEST RUNS", "Test runs"),
            LaneCmd::tests_job,
            |ui, b| Self::tests_rows(ui, &tests_job(&b.read)),
        );
    }

    /// The Test runs part's rows: its last run and the SonarQube note; why it cannot be read, in red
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

    /// The last run: its release, then how it ended: the tests that failed and how many of them it queued as bug items, or none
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
        ui.add(icon.image(16.0, tone.colour()));
        ui.label(RichText::new(words).color(tone.colour()));
    }
}
