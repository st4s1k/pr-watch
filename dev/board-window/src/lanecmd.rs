// What the lanes' buttons run (the maintainer, 2026-10-29: every button runs a `prw-dev run` command): a queue row's
// Park, VIP and Pause here (its right-click menu), a parked row's Unpark, a Done card's Mark all seen, and the tests
// job's Start job, Pause job, Resume job and Log (in the Test runs part, testruns.rs), with the suite log opened under
// it (read by the window itself, no command).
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

/// What the lanes' buttons run
pub struct LaneCmd;

impl LaneCmd {
    /// The tests job's buttons, in the Test runs part's title row: Start job while the job is off, else Pause job (Resume job once you paused it);
    /// Log on a last run that failed, its suite log opened under the card
    pub fn tests_job(ui: &mut Ui, b: &mut Board) {
        let (off, failed, tag) = match job_of(&b.read) {
            Ok(job) => (job.state == JobState::Off, job.result == Some(Outcome::Failed), job.tag),
            Err(_) => (false, false, String::new()), // not known: the card says why, and Pause job stays
        };
        let held = holds(&b.read).lanes.contains_key("tests");
        if failed && Controls::action(ui, b, Icon::Log, "Log", "tests job", Kind::Plain, vec![]) {
            b.read_suite(&tag);
        }
        match (off, held) {
            (true, _) => Controls::action(ui, b, Icon::Play, "Start job", "tests job", Kind::Plain, cmd(&["start-tests"])),
            (_, true) => Controls::action(ui, b, Icon::Play, "Resume job", "tests job", Kind::Plain, cmd(&["resume", "tests"])),
            _ => Controls::action(ui, b, Icon::Pause, "Pause job", "tests job", Kind::Plain, cmd(&["pause", "tests"])),
        };
    }

    /// The suite log opened by Log, in place under the card until Close: what failed first (each failed test or check and the lines
    /// that say why), then the log's last lines and how many earlier ones are not shown; the reason in red when it cannot be read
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
                        failure.lines.iter().for_each(|line| drop(cut(ui, line, regular(SMALL), TEXT3)));
                    }
                    if log.cut > 0 {
                        quiet(ui, format!("{} earlier lines not shown", log.cut), TEXT3);
                    }
                    log.log.iter().for_each(|line| drop(cut(ui, line, regular(SMALL), TEXT3)));
                }
            },
        );
    }

    /// What a queue row's Yes, Park, VIP and Pause here run (Pause here marks the item the runner stops before; on the paused row it takes the mark away): Park puts the item in parked/ (the tools lane's by queuedir, the others by
    /// `park`, parkio.ts); VIP marks it, un-VIP takes the mark off; Yes confirms a redrawn picture
    pub fn queue_command(lane: &str, what: &str, row: &Row, drawn: bool) -> Cmd {
        let title = row.title.as_str();
        match what {
            "Yes" if drawn => cmd(&["queuedir", "picture-yes", folder(lane), &row.name]),
            "Park" if lane == "tools" => cmd(&["queuedir", "park", "tools", title, BY_YOU]),
            // `park` takes the row from the queue (parkio.ts)
            "Park" => cmd(&["park", "-", BY_YOU, title, folder(lane)]),
            "Pause here" if row.pause == PauseMark::Yours => cmd(&["pause-at", lane]), // Unpause
            "Pause here" => cmd(&["pause-at", lane, title]),
            // a lifted row has no mark of its own: un-VIP takes off the marked item's, in that item's lane
            "VIP" => match &row.lifter {
                Some(by) if row.vip => cmd(&["unvip", &by.lane, &by.title]),
                _ => cmd(&[if row.vip { "unvip" } else { "vip" }, lane, title]),
            },
            _ => vec![],
        }
    }

    /// Where the pause you placed in the lane stands: the index of the queue item it names (the terminal board's "Paused
    /// here by you", the maintainer, 2026-10-13); `items` is the queue as shown; none when the lane has no mark or its
    /// item is gone
    pub fn pause_at(l: &Lane, read: &Value, items: &[&QueueRow]) -> Option<usize> {
        let here = holds(read).here;
        let title = here.get(l.key).map_or("", String::as_str);
        items.iter().position(|x| !title.is_empty() && plain(&x.title) == plain(title))
    }

    /// Unpark: the item back in its queue; an app item by its file, the tools lane's by its title alone (parkio.ts)
    pub fn unpark_command(l: &Lane, row: &Row) -> Cmd {
        let file = l.parked.rows.iter().find(|x| x.title == row.title).map(|x| x.file.as_str());
        match (l.key, file) {
            ("tools", _) => cmd(&["unpark", "tools", &row.title]),
            (_, Some(file)) if !file.is_empty() => cmd(&["unpark", folder(l.key), &row.title, file]),
            _ => vec![], // no file to put back: the terminal board did nothing either
        }
    }

    /// Mark all seen: the lane keeps the time now, `lane-mark` (presses.ts doneSeen); only this empties its Done
    pub fn mark_seen(l: &Lane) -> Cmd {
        cmd(&["lane-mark", l.key, "doneSeen", &now_iso()])
    }

    /// The lane's title buttons "+ Add builder" and "−" (the maintainer, 2026-11-08: "any lane, any count"): they write the lane's
    /// count (set-setting <runner> builders <n>); + also starts the new builder when the lane runs, − lets the last one end after its item.
    /// The Tools lane has one builder: its pair is greyed and says so. Drawn right to left, so the row reads "−  1  ＋ Add builder"
    pub fn builder_buttons(ui: &mut Ui, b: &mut Board, l: &Lane) {
        let tools = l.key == "tools";
        let own = if l.key == "queue" { "" } else { l.key };
        let n = if tools { 1 } else { crate::read::settings(&b.read).lanes.get(own).map_or(1, |s| s.builders) };
        let runner = crate::settings::owner(own);
        let set = |count: u32| cmd(&["set-setting", runner, "builders", &count.to_string()]);
        let mut steps = set(n + 1);
        if l.runner.as_ref().is_ok_and(|r| r.running) {
            steps.extend(cmd(&[&format!("start-{}", l.key)]));
        }
        if tools {
            let add = ui.add_enabled(false, Controls::button_face(Icon::Plus, "Add builder", Kind::Plain));
            add.on_disabled_hover_text(ONE_AT_A_TIME);
        } else {
            Controls::action(ui, b, Icon::Plus, "Add builder", l.name, Kind::Plain, steps);
        }
        ui.label(RichText::new(n.to_string()).color(TEXT2));
        let why = if tools { Some(ONE_AT_A_TIME) } else { (n < 2).then_some("One builder is the least.") };
        Controls::quiet_tip(ui, b, Icon::Minus, "Remove builder", l.name, "The last builder stops after its item.", why, set(n.saturating_sub(1).max(1)));
    }
}
