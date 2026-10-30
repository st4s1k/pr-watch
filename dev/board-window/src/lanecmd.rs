// What the lanes' buttons run (the maintainer, 2026-10-29: every button runs a run-queue.sh command): a queue row's
// Park and VIP, a parked row's Unpark, a Done card's Mark all seen, and the tests job's Start, Pause, Resume and Log
// with the suite log opened under its card.
use crate::cards::{part, Head};
use crate::controls::{action, Kind};
use crate::icons::Icon;
use crate::read::{count, folder, text, Lane};
use crate::room::plain;
use crate::run::{cmd, now_iso, or_else, Cmd, Then};
use crate::tables::{Row, Rule};
use crate::theme::{regular, SMALL, TEXT3};
use crate::Board;
use eframe::egui::{Label, RichText, Ui};
use serde_json::Value;

/// The tests job's buttons (LaneGroup.tsx testsButtons): Start while the job is off, else Pause (Resume once you paused it);
/// Log on a last run that failed, its suite log opened under the card
pub fn tests_job(ui: &mut Ui, b: &mut Board) {
    let job = &b.read["tests_job"];
    let (off, failed, tag) = (
        text(job, "state") == "off",
        text(job, "result") == "failed",
        text(job, "tag").to_string(),
    );
    let held = !text(&b.read["lane_pauses"], "tests").is_empty();
    if failed && action(ui, b, Icon::Log, "Log", "tests job", Kind::Plain, vec![]) {
        b.run("Log tests job", cmd(&["progress", "--suite", &tag]), Then::Suite);
    }
    match (off, held) {
        (true, _) => action(ui, b, Icon::Play, "Start", "tests job", Kind::Plain, cmd(&["start-tests"])),
        (_, true) => action(ui, b, Icon::Play, "Resume", "tests job", Kind::Plain, cmd(&["resume", "tests"])),
        _ => action(ui, b, Icon::Pause, "Pause", "tests job", Kind::Plain, cmd(&["pause", "tests"])),
    };
}

/// The suite log opened by Log, its lines in place under the card until Close
pub fn suite_log(ui: &mut Ui, b: &mut Board) {
    let Some(lines) = b.suite.clone() else {
        return;
    };
    part(
        ui,
        b,
        false,
        Head::new("TESTS SUITE LOG", "Suite log"),
        |ui, b| {
            if action(ui, b, Icon::Close, "Close log", "tests job", Kind::Plain, vec![]) {
                b.suite = None;
            }
        },
        |ui, _| {
            for line in lines {
                ui.add(Label::new(RichText::new(line).font(regular(SMALL)).color(TEXT3)).truncate());
            }
        },
    );
}

const BY_YOU: &str = "parked by you";

/// What a queue row's Park, VIP and Pause here run (Pause here marks the item the runner stops before): Park puts the item in parked/ (the tools lane's by queuedir, the others by the
/// inbox and `park`, parkio.ts); VIP marks it, un-VIP takes the mark off
pub fn queue_command(lane: &str, what: &str, row: &Row) -> Cmd {
    let title = row.title.as_str();
    match what {
        "Park" if lane == "tools" => cmd(&["queuedir", "park", "tools", title, BY_YOU]),
        // an inbox item is parked in the inbox; a queue row is not one, and `park` takes it from the queue (parkio.ts)
        "Park" => or_else(
            cmd(&["queuedir", "parkinbox", title, BY_YOU]),
            &["park", "-", BY_YOU, title, folder(lane)],
        ),
        "Pause here" => cmd(&["pause-at", lane, title]),
        "VIP" => cmd(&[if row.vip { "unvip" } else { "vip" }, lane, title]),
        _ => vec![],
    }
}

/// The line for the pause you placed in the lane: right before the queue item it names, with its Remove pause (the
/// terminal board's "Paused here by you", the maintainer, 2026-10-13); `items` is the queue as shown; none when the lane
/// has no mark or its item is gone
pub fn pause_rule(l: &Lane, read: &Value, items: &[&Value]) -> Option<Rule> {
    let title = text(&read["pause_at"], l.key);
    let at = items.iter().position(|x| !title.is_empty() && plain(text(x, "title")) == plain(title))?;
    Some(Rule {
        at,
        words: format!("Paused here by you: the runner stops before {}", count(items[at], "n")),
        remove: cmd(&["pause-at", l.key]),
    })
}

/// Unpark: the item back in its queue; an app item by its file, the tools lane's by its title alone (parkio.ts)
pub fn unpark_command(l: &Lane, row: &Row) -> Cmd {
    let file = l.parked.iter().find(|x| text(x, "title") == row.title).map(|x| text(x, "file"));
    match (l.key, file) {
        ("tools", _) => cmd(&["unpark", "tools", &row.title]),
        (_, Some(file)) if !file.is_empty() => cmd(&["unpark", folder(l.key), &row.title, file]),
        _ => vec![], // no file to put back: the terminal board did nothing either
    }
}

/// Mark all seen: the lane keeps the time now (and the release the board shows, but the tools lane's), `lane-mark`
/// (presses.ts doneSeen)
pub fn mark_seen(l: &Lane, read: &Value) -> Cmd {
    let kept = match l.key {
        "tools" => now_iso(),
        _ => format!("{} {}", now_iso(), text(read, "done_release")),
    };
    cmd(&["lane-mark", l.key, "doneSeen", kept.trim()])
}
