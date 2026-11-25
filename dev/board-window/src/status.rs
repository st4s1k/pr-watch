// Status in the header bar, in the place "Nothing stuck" had, left of the load (the maintainer, 2026-10-30, on the
// Runners card's Watchdog row: "a very small line easy to miss, maybe it's place is in the header?", then "maybe a more
// general name like Status, that opens a (something) when you click it, instead of Nothing stuck"; and "I still to this
// day don't know what watchdog is"). One small flat button: a green check and "Status" when all is fine, an amber mark
// and "Status 2" when two things want a look, a red mark and "Status 1" when something is broken. A click opens a popup
// under it, one row per check with its state in words and colour: what is stuck, the watchdog, where the builds run,
// whether the read took every value. The number counts what wants a look; the colour is the worst of the checks. Before
// the first read it is a plain "Status": an empty read is not "the watchdog off".
// What is stuck is the reader's rows (reader/stuck.rs), the read's problems are the lines of `unread` (one line per value
// the reader could not take).
// Builds is the build lock the old board said in its top line, one of its losses back (the maintainer, 2026-10-31,
// "Build as drawn"): only one Mac's runners build at a time. Another Mac building is normal, so that row is plain and
// not counted. The lock is read in Rust (reader/originlock.rs).
use crate::clock::Clock;
use crate::icons::Icon;
use crate::read::{build_lock, holds, runner as runner_of, stuck, watchdog as watchdog_of};
use crate::reader::doctors::MOST;
use crate::reader::originlock::BuildLock;
use crate::reader::stuck::Tone as Weight;
use crate::reader::watchdog::Watchdog;
use crate::reader::when::When;
use crate::theme::{regular, semibold, Tone, BODY, LINE, RAISED, TEXT, TEXT2};
use crate::widths::Widths;
use crate::Board;
use crate::Error;
use eframe::egui::{
    accesskit::Role, text::LayoutJob, Atoms, Button, Frame, Id, Label, Popup, PopupCloseBehavior,
    RichText, Sense, Stroke, TextFormat, Ui, WidgetInfo,
};
use jiff::{Timestamp, Zoned};
use serde_json::Value;

const ICON: f32 = 16.0;

/// What the watchdog is, on hover of its row
const WATCHDOG: &str = "The watchdog starts a doctor, a Claude session that fixes things, when a lane stops on its own, a release fails or something is stuck: at most 3 per lane in 12 h.";

/// What the build lock is, on hover of its row
const BUILDS: &str = "One Mac builds at a time, the one that holds the build lock on origin. While another Mac holds it, no build starts here.";

/// One row of the popup: a check, its state in words, and the lines under the state
pub struct Check {
    pub name: &'static str,
    pub tone: Tone,
    pub state: String,
    pub more: String, // after the state, in the dim colour
    pub lines: Vec<String>,
    pub things: usize, // how many things of this check want a look
    pub help: &'static str,
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The checks, in the popup's order: what is stuck, the watchdog, where the builds run, the read
pub fn checks(b: &Board) -> Vec<Check> {
    let r = &b.read;
    if r.is_null() {
        return reading();
    }
    vec![
        stuck_check(r),
        watchdog_check(r),
        builds(&build_lock(r), &Zoned::now()),
        read_check(b),
    ]
}

/// Before the first read: every row plain, nothing counted
fn reading() -> Vec<Check> {
    let plain = |name, help| Check {
        name,
        tone: Tone::Plain,
        state: "Reading".into(),
        more: String::new(),
        lines: vec![],
        things: 0,
        help,
    };
    vec![
        plain("Stuck", ""),
        plain("Watchdog", WATCHDOG),
        plain("Builds", BUILDS),
        plain("Read", ""),
    ]
}

fn stuck_check(r: &Value) -> Check {
    let mut check = Check {
        name: "Stuck",
        tone: Tone::Good,
        state: "Nothing stuck".into(),
        more: String::new(),
        lines: vec![],
        things: 0,
        help: "",
    };
    match stuck(r) {
        Err(why) => {
            (check.tone, check.state, check.lines, check.things) =
                (Tone::Bad, "Not read".into(), vec![why.to_string()], 1);
        }
        Ok(rows) if !rows.is_empty() => {
            check.tone = if rows.iter().any(|x| x.tone == Weight::Error) {
                Tone::Bad
            } else {
                Tone::Warn
            };
            check.state = format!("{} stuck", rows.len());
            check.things = rows.len();
            check.lines = rows.into_iter().map(|x| x.what).collect();
        }
        Ok(_) => {}
    }
    check
}

/// The watchdog row's mark, tone and words: On, Off, or the reason ps could not say (never "Off" for that)
pub fn watchdog_words(w: &Watchdog) -> (Icon, Tone, String) {
    match &w.running {
        Ok(true) => (Icon::Fine, Tone::Good, "On".into()),
        Ok(false) => (
            Icon::Alert,
            Tone::Bad,
            "Off: nothing finds stuck items".into(),
        ),
        Err(why) => (Icon::Alert, Tone::Bad, why.clone()),
    }
}

/// Off is an alarm while a runner runs: not under your Stop (it ends the watchdog first: the rule of runner::quiet), not when you
/// switched it off yourself (`unwatch`), and not when nothing runs for it to watch. The reason ps could not say is not counted
/// here: the Read row counts it
fn watchdog_check(r: &Value) -> Check {
    let w = watchdog_of(r);
    let (_, mut tone, state) = watchdog_words(&w);
    let held = holds(r);
    let runs = ["queue", "bugs", "testfix", "tools", "refactor"]
        .iter()
        .any(|lane| runner_of(r, lane).is_ok_and(|x| x.running));
    let alarm = w.running == Ok(false)
        && runs
        && held.stop.is_none()
        && !held.off.iter().any(|id| id == "watchdog");
    if w.running == Ok(false) && !alarm {
        tone = Tone::Plain;
    }
    let more = if w.running == Ok(true) {
        format!(" \u{b7} {} of {MOST} doctors in 12 h", w.doctors)
    } else {
        String::new()
    };
    Check {
        name: "Watchdog",
        tone,
        state,
        more,
        lines: vec![],
        things: usize::from(alarm),
        help: WATCHDOG,
    }
}

fn read_check(b: &Board) -> Check {
    let problems = b.unread();
    let (tone, state) = match problems.len() {
        0 => (Tone::Good, "Read whole".to_string()),
        n => (Tone::Warn, plural(n, "read problem", "read problems")),
    };
    Check {
        name: "Read",
        tone,
        state,
        more: String::new(),
        things: problems.len(),
        lines: problems,
        help: "",
    }
}

/// When a Mac took the lock, as pr-watch says a time (14:41, yesterday 14:41, Sat 14:41, 26 Sept 14:41); none when the file's
/// time is no time
fn since(iso: &str, now: &Zoned) -> Option<String> {
    let at = Timestamp::from_millisecond(Clock::iso(iso, now.time_zone())?).ok()?;
    Some(When::said(at, now))
}

/// Where the builds run, by what the lock says: this Mac ("Here"), another Mac and since when, no lock held (this Mac took none,
/// and no build waits for it), or no network. Another Mac building, and no lock held, are normal: plain and not counted. No
/// network is not: it keeps builds from starting here, amber and counted
fn builds(lock: &Result<BuildLock, Error>, now: &Zoned) -> Check {
    let mut check = Check {
        name: "Builds",
        tone: Tone::Plain,
        state: String::new(),
        more: String::new(),
        lines: vec![],
        things: 0,
        help: BUILDS,
    };
    match lock {
        Err(_) => (check.tone, check.state) = (Tone::Bad, "Not read".into()), // the Read row counts it and says why
        Ok(BuildLock::NoneHeld) => check.state = "No lock held".into(),
        Ok(BuildLock::Here { .. }) => (check.tone, check.state) = (Tone::Good, "Here".into()),
        Ok(BuildLock::Other { host, since: at }) => {
            let host = if host.is_empty() { "another Mac" } else { host };
            check.state = format!("On {host}");
            check.more = since(at, now)
                .map(|t| format!(" since {t}"))
                .unwrap_or_default();
        }
        Ok(BuildLock::NoNetwork { mine }) => {
            let line = if *mine {
                "The lock is not renewed, so no new build starts."
            } else {
                "The lock cannot be taken, so no build starts."
            };
            (check.tone, check.state, check.lines, check.things) =
                (Tone::Warn, "No network".into(), vec![line.into()], 1);
        }
    }
    check
}

/// How many things want a look, and the worst tone among the checks
pub fn summary(b: &Board) -> (usize, Tone) {
    let all = checks(b);
    let worst = if all.iter().any(|c| c.tone == Tone::Bad) {
        Tone::Bad
    } else if all.iter().any(|c| c.tone == Tone::Warn) {
        Tone::Warn
    } else {
        Tone::Good
    };
    (all.iter().map(|c| c.things).sum(), worst)
}

/// The mark of a tone: a check, a triangle, a circle with a stroke, a dashed circle for what is only so (the shape
/// differs as well as the colour)
fn mark(tone: Tone) -> Icon {
    match tone {
        Tone::Bad => Icon::Failed,
        Tone::Warn => Icon::Alert,
        Tone::Plain => Icon::Pending,
        _ => Icon::Fine,
    }
}

fn words(things: usize) -> String {
    if things == 0 {
        "Status".into()
    } else {
        format!("Status {things}")
    }
}

fn popup_id() -> Id {
    Id::unique("board-window-status")
}

/// How wide the button is drawn, from its words: the header's fit counts on it
pub fn width(ui: &Ui, b: &Board) -> f32 {
    let (things, _) = summary(b);
    let s = ui.spacing();
    let mut w = ICON
        + s.icon_spacing
        + Widths::text(ui.ctx(), "Status", regular(BODY))
        + 2.0 * s.button_padding.x;
    if things > 0 {
        w += s.icon_spacing + Widths::text(ui.ctx(), &things.to_string(), semibold(BODY));
    }
    w
}

/// The part, drawn inside the header's right-to-left layout
pub fn show(ui: &mut Ui, b: &Board) {
    let (things, tone) = summary(b);
    let open = Popup::is_id_open(ui.ctx(), popup_id());
    let colour = if things == 0 { TEXT } else { tone.colour() };
    let mut atoms = Atoms::new(mark(tone).image(ICON, tone.colour()));
    atoms.push_right(RichText::new("Status").color(colour));
    if things > 0 {
        atoms.push_right(
            RichText::new(things.to_string())
                .font(semibold(BODY))
                .color(colour),
        );
    }
    let r = ui
        .scope(|ui| {
            // open: the button keeps the frame it has under the pointer, as a pressed toggle of IntelliJ's
            if open {
                let w = &mut ui.visuals_mut().widgets.inactive;
                w.weak_bg_fill = RAISED;
                w.bg_stroke = Stroke::new(1.0, LINE);
            }
            ui.add(
                Button::new(atoms)
                    .frame_when_inactive(open)
                    .image_tint_follows_text_color(true),
            )
        })
        .inner;
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, words(things)));
    let ctx = ui.ctx().clone();
    Popup::from_toggle_button_response(&r)
        .id(popup_id())
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .gap(3.0)
        .frame(Frame::popup(&ctx.global_style()).inner_margin(8))
        .show(|ui| {
            ui.set_max_width(480.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            let name_w = NAMES
                .iter()
                .map(|n| Widths::text(&ctx, n, regular(BODY)))
                .fold(0.0, f32::max);
            for c in checks(b) {
                row(ui, &c, name_w);
            }
        });
}

/// The names of the checks, so the column of names is as wide as the widest
const NAMES: [&str; 4] = ["Stuck", "Watchdog", "Builds", "Read"];

/// A row: its mark, its name in the dim colour, its state in the tone's colour and the lines under it. The mark, the name
/// and the state's first line are each a control high, so they share a middle; the lines go under the state. A check
/// with a help says it when the pointer is anywhere on its row
fn row(ui: &mut Ui, c: &Check, name_w: f32) {
    let row = ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.horizontal(|ui| {
            ui.set_width(ICON);
            ui.add(mark(c.tone).image(ICON, c.tone.colour()));
        });
        ui.horizontal(|ui| {
            ui.set_width(name_w);
            ui.label(RichText::new(c.name).color(TEXT2));
        });
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut job = LayoutJob::default();
            let part = |font, colour| TextFormat {
                font_id: font,
                color: colour,
                ..Default::default()
            };
            job.append(&c.state, 0.0, part(semibold(BODY), c.tone.colour()));
            if !c.more.is_empty() {
                job.append(&c.more, 0.0, part(regular(BODY), TEXT2));
            }
            ui.horizontal(|ui| ui.add(Label::new(job).wrap()));
            for line in &c.lines {
                ui.add(Label::new(RichText::new(line).color(TEXT)).wrap());
            }
        });
    });
    if !c.help.is_empty() {
        ui.interact(
            row.response.rect,
            row.response.id.with("help"),
            Sense::hover(),
        )
        .on_hover_text(c.help);
    }
}
