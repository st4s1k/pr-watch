use crate::cards::{part, Head};
use crate::controls::{Controls, Kind, QuietTip};
use crate::discuss::Discuss;
use crate::lanehead::LaneHead;
use crate::parts::{self, cut, quiet};
use crate::pausewhy;
use crate::queue::pictures;
use crate::reader::items::Priority;
use crate::reader::parked::ParkedRow;
use crate::reader::queue::QueueRow;
use crate::reader::testsjob::{JobState, Outcome};
use crate::run::{cmd, now_iso, Cmd};
use crate::snapshot::{Lane, Snapshot};
use crate::tables::{PauseMark, Row};
use crate::Board;
use eframe::egui::{RichText, Ui};
use prw_ui::icons::Icon;
use prw_ui::splitrow::SplitRow;
use prw_ui::theme::{self, regular, semibold, Tone, BODY, SMALL};
use std::path::Path;

const BY_YOU: &str = "parked by you";

pub struct LaneCmd;

impl LaneCmd {
    pub fn tests_job_w(ui: &Ui, b: &Board) -> f32 {
        let (off, failed) = match &*b.snap.tests_job {
            Ok(job) => (
                job.state == JobState::Off,
                job.result == Some(Outcome::Failed),
            ),
            Err(_) => (false, false),
        };
        let held = b.snap.holds.lanes.contains_key("tests");
        let label = match (off, held) {
            (true, _) => "Start job",
            (_, true) => "Resume job",
            _ => "Pause job",
        };
        let job_w = Controls::action_w(ui, label);
        let log_w = if failed {
            Controls::action_w(ui, "Log")
        } else {
            0.0
        };
        SplitRow::sum_w(ui, &[job_w, log_w])
    }

    pub fn tests_job(ui: &mut Ui, b: &mut Board) {
        let (off, failed, tag) = match &*b.snap.tests_job {
            Ok(job) => (
                job.state == JobState::Off,
                job.result == Some(Outcome::Failed),
                job.tag.clone(),
            ),
            Err(_) => (false, false, String::new()),
        };
        let held = b.snap.holds.lanes.contains_key("tests");
        match (off, held) {
            (true, _) => {
                Controls::action(
                    ui,
                    b,
                    Icon::Play,
                    "Start job",
                    "tests job",
                    Kind::Plain,
                    cmd(&["start-tests"]),
                );
            }
            (_, true) => {
                Controls::action(
                    ui,
                    b,
                    Icon::Play,
                    "Resume job",
                    "tests job",
                    Kind::Plain,
                    cmd(&["resume", "tests"]),
                );
            }
            _ => {
                if Controls::action(
                    ui,
                    b,
                    Icon::Pause,
                    "Pause job",
                    "tests job",
                    Kind::Plain,
                    vec![],
                ) {
                    pausewhy::ask(
                        ui.ctx(),
                        pausewhy::Ask::new(
                            "Why pause job?",
                            "Pause job tests job",
                            cmd(&["pause", "tests"]),
                        ),
                    );
                }
            }
        }
        if failed && Controls::log(ui, b, "tests job", false) {
            b.read_suite(&tag);
        }
    }

    pub fn suite_log(ui: &mut Ui, b: &mut Board) {
        let Some(log) = b.suite.as_ref().map(|log| match log {
            Ok(log) => Ok(log.clone()),
            Err(why) => Err(why.to_string()),
        }) else {
            return;
        };
        let live = b
            .snap
            .tests_job
            .as_ref()
            .as_ref()
            .is_ok_and(|j| j.state == JobState::Running);
        part(
            ui,
            b,
            false,
            &Head::new("TESTS SUITE LOG", "Suite log").actions_width(Controls::quiet_w()),
            |ui, b| {
                if Controls::quiet(ui, b, Icon::Cross, "Close log", "tests job", true, vec![]) {
                    b.suite = None;
                }
            },
            |ui, b| {
                let t = theme::tokens(ui.ctx());
                match &log {
                    Err(why) => quiet(ui, why.as_str(), t.red),
                    Ok(log) => {
                        for failure in &log.failed {
                            cut(ui, &failure.name, semibold(BODY), t.text);
                            failure
                                .lines
                                .iter()
                                .for_each(|line| drop(cut(ui, line, regular(SMALL), t.faint)));
                        }
                        if log.log.is_empty() && log.failed.is_empty() {
                            quiet(ui, "no lines yet", t.faint);
                        }
                        parts::log_box(ui, b, "Suite log", &log.log, live);
                    }
                }
            },
        );
    }

    pub fn queue_command(lane: &str, what: &str, row: &Row, drawn: bool) -> Cmd {
        let title = row.title.as_str();
        if let Some(level) = Priority::of_label(what) {
            return cmd(&["priority", lane, title, level.word()]);
        }
        if let Some((side, other)) = what
            .strip_prefix("Move ")
            .and_then(|rest| rest.split_once(' '))
        {
            return cmd(&["priority-move", lane, &row.name, side, other]);
        }
        match what {
            "Let groom decide" => cmd(&["priority", lane, title, "groom"]),
            "Yes" if drawn => cmd(&["queuedir", "picture-yes", Snapshot::folder(lane), &row.name]),
            "Park" if lane == "tools" => cmd(&["queuedir", "park", "tools", title, BY_YOU]),
            "Park" => cmd(&["park", "-", BY_YOU, title, Snapshot::folder(lane)]),
            "Pause here" if row.pause == PauseMark::Yours => cmd(&["pause-at", lane]),
            "Pause here" => cmd(&["pause-at", lane, &row.name]),
            _ => vec![],
        }
    }

    pub fn pause_at(l: &Lane, snap: &Snapshot, items: &[&QueueRow]) -> Option<usize> {
        let id = snap.holds.here.get(l.key).map_or("", String::as_str);
        items.iter().position(|x| !id.is_empty() && x.id == id)
    }

    pub fn unpark_command(l: &Lane, row: &Row) -> Cmd {
        let file = l
            .parked
            .rows
            .iter()
            .find(|x| x.title == row.title)
            .map(|x| x.file.as_str());
        match (l.key, file) {
            ("tools", _) => cmd(&["unpark", "tools", &row.title]),
            (_, Some(file)) if !file.is_empty() => {
                cmd(&["unpark", Snapshot::folder(l.key), &row.title, file])
            }
            _ => vec![],
        }
    }

    pub fn mark_seen(l: &Lane) -> Cmd {
        cmd(&["lane-mark", l.key, "doneSeen", &now_iso()])
    }

    pub fn queue_discuss(x: &QueueRow, home: &Path) -> (Option<Discuss>, Option<String>) {
        if !x.drawn || x.picture.is_empty() {
            return (None, None);
        }
        let pic = x.picture.first().cloned();
        let url = pic.as_deref().and_then(|p| Discuss::picture_url(p, home));
        (Some(Discuss::new(&x.id, &x.title, pic)), url)
    }

    pub fn parked_discuss(
        x: &ParkedRow,
        id: &str,
        home: &Path,
    ) -> (Option<Discuss>, Option<String>) {
        let pic = pictures::first_written(&x.md);
        let url = pic.as_deref().and_then(|p| Discuss::picture_url(p, home));
        (Some(Discuss::new(id, &x.title, pic)), url)
    }

    pub fn worker_buttons_w(ui: &Ui, b: &Board, l: &Lane) -> f32 {
        let own = if l.key == "queue" { "" } else { l.key };
        let settings = &b.snap.settings;
        let count = settings.lanes.get(own).map_or(1, |s| s.workers);
        let auto_scale = b
            .switches
            .get(crate::runners::AUTO_SCALE)
            .copied()
            .unwrap_or(settings.auto_scale_workers);
        let mut widths = Vec::new();
        if auto_scale {
            widths.push(SplitRow::label_w(ui, &format!("Workers Auto · {count}")));
            let running = LaneHead::running_workers(&b.snap, l);
            if running > count {
                widths.push(SplitRow::label_w(ui, &format!("· {running} running")));
            }
        } else {
            if let Some(words) = LaneHead::short_workers(&b.snap, l) {
                widths.push(SplitRow::label_w(ui, &words));
            }
            widths.push(SplitRow::label_w(ui, "Workers"));
        }
        widths.push(Controls::quiet_w());
        if !auto_scale {
            widths.push(SplitRow::label_w(ui, &count.to_string()));
        }
        widths.push(Controls::quiet_w());
        SplitRow::sum_w(ui, &widths)
    }

    pub fn worker_buttons(ui: &mut Ui, b: &mut Board, l: &Lane) {
        let tokens = theme::tokens(ui.ctx());
        let own = if l.key == "queue" { "" } else { l.key };
        let settings = &b.snap.settings;
        let count = settings.lanes.get(own).map_or(1, |s| s.workers);
        let auto_scale = b
            .switches
            .get(crate::runners::AUTO_SCALE)
            .copied()
            .unwrap_or(settings.auto_scale_workers);
        let runner = crate::settings::owner(own);
        let set = |workers: u32| cmd(&["set-setting", runner, "workers", &workers.to_string()]);
        let mut steps = set(count + 1);
        if l.runner.as_ref().is_ok_and(|r| r.running) {
            steps.extend(cmd(&[&format!("start-{}", l.key)]));
        }
        if auto_scale {
            ui.label(RichText::new(format!("Workers Auto · {count}")).color(tokens.muted));
            let running = LaneHead::running_workers(&b.snap, l);
            if running > count {
                ui.label(
                    RichText::new(format!("· {running} running")).color(Tone::Amber.colour(tokens)),
                );
            }
        } else {
            if let Some(words) = LaneHead::short_workers(&b.snap, l) {
                ui.label(RichText::new(words).color(Tone::Amber.colour(tokens)));
            }
            ui.label(RichText::new("Workers").color(tokens.muted));
        }
        let removed = Controls::quiet_tip(
            ui,
            b,
            &QuietTip {
                icon: Icon::Minus,
                name: "Remove a worker",
                owner: l.name,
                tip: "Writes one worker less. The last worker ends after its item.",
            },
            (count < 2).then_some("One worker is the least."),
            set(count.saturating_sub(1).max(1)),
        );
        if !auto_scale {
            ui.label(RichText::new(count.to_string()).color(tokens.muted));
        }
        let added = Controls::quiet_tip(
            ui,
            b,
            &QuietTip {
                icon: Icon::Plus,
                name: "Add a worker",
                owner: l.name,
                tip: crate::tips::Tips::tip("Add a worker", l.name),
            },
            None,
            steps,
        );
        if auto_scale && (added || removed) {
            b.switches.insert(crate::runners::AUTO_SCALE.into(), false);
        }
    }
}
