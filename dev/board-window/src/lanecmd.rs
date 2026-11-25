use crate::cards::{part, Head};
use crate::controls::{Controls, Kind};
use crate::icons::Icon;
use crate::parts::{cut, quiet};
use crate::read::{folder, holds, tests_job as job_of, Lane};
use crate::reader::queue::QueueRow;
use crate::reader::testsjob::{JobState, Outcome};
use crate::room::plain;
use crate::run::{cmd, now_iso, Cmd};
use crate::tables::{PauseMark, Row};
use crate::theme::{regular, semibold, BODY, RED, SMALL, TEXT, TEXT2, TEXT3};
use crate::Board;
use eframe::egui::{RichText, Ui};
use serde_json::Value;

const BY_YOU: &str = "parked by you";
const ONE_AT_A_TIME: &str = "The Tools lane builds one item at a time.";

pub struct LaneCmd;

impl LaneCmd {
    pub fn tests_job(ui: &mut Ui, b: &mut Board) {
        let (off, failed, tag) = match job_of(&b.read) {
            Ok(job) => (
                job.state == JobState::Off,
                job.result == Some(Outcome::Failed),
                job.tag,
            ),
            Err(_) => (false, false, String::new()),
        };
        let held = holds(&b.read).lanes.contains_key("tests");
        if failed && Controls::action(ui, b, Icon::Log, "Log", "tests job", Kind::Plain, vec![]) {
            b.read_suite(&tag);
        }
        match (off, held) {
            (true, _) => Controls::action(
                ui,
                b,
                Icon::Play,
                "Start job",
                "tests job",
                Kind::Plain,
                cmd(&["start-tests"]),
            ),
            (_, true) => Controls::action(
                ui,
                b,
                Icon::Play,
                "Resume job",
                "tests job",
                Kind::Plain,
                cmd(&["resume", "tests"]),
            ),
            _ => Controls::action(
                ui,
                b,
                Icon::Pause,
                "Pause job",
                "tests job",
                Kind::Plain,
                cmd(&["pause", "tests"]),
            ),
        };
    }

    pub fn suite_log(ui: &mut Ui, b: &mut Board) {
        let Some(log) = b.suite.as_ref().map(|log| match log {
            Ok(log) => Ok(log.clone()),
            Err(why) => Err(why.to_string()),
        }) else {
            return;
        };
        part(
            ui,
            b,
            false,
            Head::new("TESTS SUITE LOG", "Suite log"),
            |ui, b| {
                if Controls::quiet(ui, b, Icon::Close, "Close log", "tests job", true, vec![]) {
                    b.suite = None;
                }
            },
            |ui, _| match &log {
                Err(why) => quiet(ui, why.as_str(), RED),
                Ok(log) => {
                    for failure in &log.failed {
                        cut(ui, &failure.name, semibold(BODY), TEXT);
                        failure
                            .lines
                            .iter()
                            .for_each(|line| drop(cut(ui, line, regular(SMALL), TEXT3)));
                    }
                    if log.cut > 0 {
                        quiet(ui, format!("{} earlier lines not shown", log.cut), TEXT3);
                    }
                    log.log
                        .iter()
                        .for_each(|line| drop(cut(ui, line, regular(SMALL), TEXT3)));
                }
            },
        );
    }

    pub fn queue_command(lane: &str, what: &str, row: &Row, drawn: bool, marked: &[&str]) -> Cmd {
        let title = row.title.as_str();
        match what {
            "Move up" | "Move down" => {
                let up = what == "Move up";
                match marked.iter().position(|id| *id == row.name) {
                    Some(at) if (up && at > 0) || (!up && at + 1 < marked.len()) => {
                        cmd(&["vip-move", lane, title, if up { "up" } else { "down" }])
                    }
                    _ => vec![],
                }
            }
            "Yes" if drawn => cmd(&["queuedir", "picture-yes", folder(lane), &row.name]),
            "Park" if lane == "tools" => cmd(&["queuedir", "park", "tools", title, BY_YOU]),
            "Park" => cmd(&["park", "-", BY_YOU, title, folder(lane)]),
            "Pause here" if row.pause == PauseMark::Yours => cmd(&["pause-at", lane]),
            "Pause here" => cmd(&["pause-at", lane, title]),
            "VIP" => match &row.lifter {
                Some(by) if row.vip => cmd(&["unvip", &by.lane, &by.title]),
                _ => cmd(&[if row.vip { "unvip" } else { "vip" }, lane, title]),
            },
            _ => vec![],
        }
    }

    pub fn pause_at(l: &Lane, read: &Value, items: &[&QueueRow]) -> Option<usize> {
        let here = holds(read).here;
        let title = here.get(l.key).map_or("", String::as_str);
        items
            .iter()
            .position(|x| !title.is_empty() && plain(&x.title) == plain(title))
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
                cmd(&["unpark", folder(l.key), &row.title, file])
            }
            _ => vec![],
        }
    }

    pub fn mark_seen(l: &Lane) -> Cmd {
        cmd(&["lane-mark", l.key, "doneSeen", &now_iso()])
    }

    pub fn builder_buttons(ui: &mut Ui, b: &mut Board, l: &Lane) {
        let tools = l.key == "tools";
        let own = if l.key == "queue" { "" } else { l.key };
        let n = if tools {
            1
        } else {
            crate::read::settings(&b.read)
                .lanes
                .get(own)
                .map_or(1, |s| s.builders)
        };
        let runner = crate::settings::owner(own);
        let set = |count: u32| cmd(&["set-setting", runner, "builders", &count.to_string()]);
        let mut steps = set(n + 1);
        if l.runner.as_ref().is_ok_and(|r| r.running) {
            steps.extend(cmd(&[&format!("start-{}", l.key)]));
        }
        if tools {
            let add = ui.add_enabled(
                false,
                Controls::button_face(Icon::Plus, "Add builder", Kind::Plain),
            );
            add.on_disabled_hover_text(ONE_AT_A_TIME);
        } else {
            Controls::action(ui, b, Icon::Plus, "Add builder", l.name, Kind::Plain, steps);
        }
        ui.label(RichText::new(n.to_string()).color(TEXT2));
        let why = if tools {
            Some(ONE_AT_A_TIME)
        } else {
            (n < 2).then_some("One builder is the least.")
        };
        Controls::quiet_tip(
            ui,
            b,
            Icon::Minus,
            "Remove builder",
            l.name,
            "The last builder stops after its item.",
            why,
            set(n.saturating_sub(1).max(1)),
        );
    }
}
