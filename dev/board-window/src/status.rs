use crate::clock::Clock;
use crate::read::{
    build_lock, health, holds, runner as runner_of, settings as settings_of, stuck,
    watchdog as watchdog_of,
};
use crate::reader::doctors::MOST;
use crate::reader::originlock::BuildLock;
use crate::reader::settings::Settings;
use crate::reader::sources::Step;
use crate::reader::stuck::Tone as Weight;
use crate::reader::watchdog::Watchdog;
use crate::reader::when::When;
use crate::sources::Sources;
use crate::watchdog::healthlook::Found;
use crate::widths::Widths;
use crate::Board;
use crate::Error;
use eframe::egui::{
    accesskit::Role, text::LayoutJob, Atoms, Frame, Id, Label, Popup, PopupCloseBehavior, RichText,
    ScrollArea, Sense, Stroke, TextFormat, Ui, WidgetInfo,
};
use jiff::{Timestamp, Zoned};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, regular, semibold, Tone, BODY};
use serde_json::Value;
use std::fmt::Write as _;

const ICON: f32 = 16.0;
const HEALTH_LINE_CAP: usize = 5;

const WATCHDOG: &str = "The watchdog starts a doctor, a session that fixes things, when a lane stops on its own, a release fails or something is stuck: at most 3 per lane in 12 h.";

const BUILDS: &str = "One Mac builds at a time, the one that holds the build lock on origin. While another Mac holds it, no build starts here.";

const HEALTH: &str = "Problems the watchdog's health look found in the dev tools and in PR Watch. A row goes when its problem clears.";

const SOURCE: &str = "The source a session runs on now, and why the sources before it are skipped.";

pub struct Check {
    pub name: &'static str,
    pub tone: Tone,
    pub state: String,
    pub more: String,
    pub lines: Vec<String>,
    pub extra_lines: usize,
    pub things: usize,
    pub note: String,
    pub help: &'static str,
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub fn checks(b: &Board) -> Vec<Check> {
    let r = &b.read;
    if r.is_null() {
        return reading();
    }
    vec![
        stuck_check(r),
        watchdog_check(r),
        builds(&build_lock(r), &Zoned::now()),
        health_check(r, &Zoned::now()),
        read_check(b),
        source_check(&settings_of(r)),
    ]
}

fn reading() -> Vec<Check> {
    let plain = |name, help| Check {
        name,
        tone: Tone::Plain,
        state: "Reading".into(),
        more: String::new(),
        lines: vec![],
        extra_lines: 0,
        things: 0,
        note: String::new(),
        help,
    };
    vec![
        plain("Stuck", ""),
        plain("Watchdog", WATCHDOG),
        plain("Builds", BUILDS),
        plain("Health", HEALTH),
        plain("Read", ""),
        plain("Source", SOURCE),
    ]
}

fn stuck_check(r: &Value) -> Check {
    let mut check = Check {
        name: "Stuck",
        tone: Tone::Green,
        state: "None".into(),
        more: String::new(),
        lines: vec![],
        extra_lines: 0,
        things: 0,
        note: String::new(),
        help: "",
    };
    match stuck(r) {
        Err(why) => {
            (check.tone, check.state, check.lines, check.things) =
                (Tone::Red, "Not read".into(), vec![why.to_string()], 1);
        }
        Ok(rows) if !rows.is_empty() => {
            check.tone = if rows.iter().any(|x| x.tone == Weight::Error) {
                Tone::Red
            } else {
                Tone::Amber
            };
            check.state = format!("{} stuck", rows.len());
            check.things = rows.len();
            check.lines = rows.into_iter().map(|x| x.what).collect();
        }
        Ok(_) => {}
    }
    check.note = holds(r).paused_line().unwrap_or_default();
    check
}

pub fn watchdog_words(w: &Watchdog) -> (Icon, Tone, String) {
    match &w.running {
        Ok(true) => (Icon::Fine, Tone::Green, "On".into()),
        Ok(false) => (
            Icon::Warning,
            Tone::Red,
            "Off: nothing finds stuck items".into(),
        ),
        Err(why) => (Icon::Warning, Tone::Red, why.clone()),
    }
}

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
        extra_lines: 0,
        things: usize::from(alarm),
        note: String::new(),
        help: WATCHDOG,
    }
}

fn read_check(b: &Board) -> Check {
    let problems = b.unread();
    let (tone, state) = match problems.len() {
        0 => (Tone::Green, "Read whole".to_string()),
        n => (Tone::Amber, plural(n, "read problem", "read problems")),
    };
    Check {
        name: "Read",
        tone,
        state,
        more: b
            .read_ms
            .map(|ms| format!(" \u{b7} read {ms} ms"))
            .unwrap_or_default(),
        things: problems.len(),
        lines: problems,
        extra_lines: 0,
        note: String::new(),
        help: "",
    }
}

pub fn source_check(s: &Settings) -> Check {
    let active = Sources::in_use(s);
    let off = s.on.none();
    let tone = if s.on.is_on(active) && s.orders.of("build").first().copied() == Some(active) {
        Tone::Plain
    } else {
        Tone::Amber
    };
    let lines = Step::ALL
        .iter()
        .map(|step| match Sources::note_of(s, *step) {
            Some(note) => format!("{} \u{b7} {note}", step.label()),
            None => step.label().to_string(),
        })
        .collect();
    Check {
        name: "Source",
        tone,
        state: if off {
            "no source on".to_string()
        } else {
            active.label().to_string()
        },
        more: String::new(),
        lines,
        extra_lines: 0,
        things: 0,
        note: String::new(),
        help: SOURCE,
    }
}

fn since(iso: &str, now: &Zoned) -> Option<String> {
    let at = Timestamp::from_millisecond(Clock::iso(iso, now.time_zone())?).ok()?;
    Some(When::said(at, now))
}

fn health_more(red: &[&Found], all: usize) -> String {
    if red.is_empty() {
        let words = if all == 1 {
            "clears by itself"
        } else {
            "clear by themselves"
        };
        return format!(" \u{b7} {words}");
    }
    let mut who: Vec<&str> = vec![];
    for f in red.iter().filter(|f| !f.who.is_empty()) {
        if !who.contains(&f.who.as_str()) {
            who.push(&f.who);
        }
    }
    let verb = if red.len() == 1 { "needs" } else { "need" };
    format!(" \u{b7} {} {verb} {}", red.len(), who.join(" or "))
}

fn health_line(f: &Found, now: &Zoned) -> String {
    let lead = if f.source == "App" { "App " } else { "" };
    let mut line = match since(&f.since, now) {
        Some(t) => format!("{lead}{} \u{b7} since {t}", f.what),
        None => format!("{lead}{}", f.what),
    };
    if !f.clears && !f.who.is_empty() {
        let _ = write!(line, " \u{b7} {}", f.who);
    }
    line
}

pub fn health_check(r: &Value, now: &Zoned) -> Check {
    let mut check = Check {
        name: "Health",
        tone: Tone::Plain,
        state: String::new(),
        more: String::new(),
        lines: vec![],
        extra_lines: 0,
        things: 0,
        note: String::new(),
        help: HEALTH,
    };
    match health(r) {
        Err(_) => (check.tone, check.state) = (Tone::Red, "Not read".into()),
        Ok(None) => check.state = "Not looked yet".into(),
        Ok(Some(found)) if found.is_empty() => {
            (check.tone, check.state) = (Tone::Green, "No problems".into());
        }
        Ok(Some(found)) => {
            let red: Vec<&Found> = found.iter().filter(|f| !f.clears).collect();
            check.tone = if red.is_empty() {
                Tone::Amber
            } else {
                Tone::Red
            };
            check.state = plural(found.len(), "problem", "problems");
            check.more = health_more(&red, found.len());
            check.things = found.len();
            check.lines = found
                .iter()
                .take(HEALTH_LINE_CAP)
                .map(|f| health_line(f, now))
                .collect();
            check.extra_lines = found.len().saturating_sub(HEALTH_LINE_CAP);
        }
    }
    check
}

fn builds(lock: &Result<BuildLock, Error>, now: &Zoned) -> Check {
    let mut check = Check {
        name: "Builds",
        tone: Tone::Plain,
        state: String::new(),
        more: String::new(),
        lines: vec![],
        extra_lines: 0,
        things: 0,
        note: String::new(),
        help: BUILDS,
    };
    match lock {
        Err(_) => (check.tone, check.state) = (Tone::Red, "Not read".into()),
        Ok(BuildLock::NoneHeld) => check.state = "No lock held".into(),
        Ok(BuildLock::Here { .. }) => (check.tone, check.state) = (Tone::Green, "Here".into()),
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
                (Tone::Amber, "No network".into(), vec![line.into()], 1);
        }
    }
    check
}

pub fn summary(b: &Board) -> (usize, Tone) {
    let all = checks(b);
    let worst = if all.iter().any(|c| c.tone == Tone::Red) {
        Tone::Red
    } else if all.iter().any(|c| c.tone == Tone::Amber && c.things > 0) {
        Tone::Amber
    } else {
        Tone::Green
    };
    (all.iter().map(|c| c.things).sum(), worst)
}

fn mark(tone: Tone) -> Icon {
    match tone {
        Tone::Red => Icon::Failed,
        Tone::Amber => Icon::Warning,
        Tone::Plain | Tone::Muted => Icon::Pending,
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

pub fn show(ui: &mut Ui, b: &Board) {
    let t = theme::tokens(ui.ctx());
    let (things, tone) = summary(b);
    let open = Popup::is_id_open(ui.ctx(), popup_id());
    let tone_colour = t.on_chrome_tone(tone);
    let colour = if things == 0 {
        t.on_chrome
    } else {
        tone_colour
    };
    let mut atoms = Atoms::new(mark(tone).image(ICON).tint(tone_colour));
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
            if open {
                let w = &mut ui.visuals_mut().widgets.inactive;
                w.weak_bg_fill = t.chrome_active;
                w.bg_stroke = Stroke::new(theme::KIT_STROKE, t.edge);
            }
            ui.add(
                prw_ui::controls::button(atoms)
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
            let max_height = (ctx.content_rect().height() - 80.0).clamp(160.0, 520.0);
            ScrollArea::vertical()
                .max_height(max_height)
                .auto_shrink([true, true])
                .show(ui, |ui| {
                    draw_rows(ui, b);
                });
        });
}

pub fn draw_rows(ui: &mut Ui, b: &Board) {
    let ctx = ui.ctx();
    let name_w = NAMES
        .iter()
        .map(|n| Widths::text(ctx, n, regular(BODY)))
        .fold(0.0, f32::max);
    for c in checks(b) {
        row(ui, &c, name_w);
    }
}

const NAMES: [&str; 6] = ["Stuck", "Watchdog", "Builds", "Health", "Read", "Source"];

fn row(ui: &mut Ui, c: &Check, name_w: f32) {
    let t = theme::tokens(ui.ctx());
    let row = ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.horizontal(|ui| {
            ui.set_width(ICON);
            ui.add(mark(c.tone).image(ICON).tint(c.tone.colour(t)));
        });
        ui.horizontal(|ui| {
            ui.set_width(name_w);
            ui.label(RichText::new(c.name).color(t.muted));
        });
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut job = LayoutJob::default();
            let part = |font, colour| TextFormat {
                font_id: font,
                color: colour,
                ..Default::default()
            };
            let state_colour = if c.tone == Tone::Plain {
                t.muted
            } else {
                c.tone.colour(t)
            };
            job.append(&c.state, 0.0, part(semibold(BODY), state_colour));
            if !c.more.is_empty() {
                job.append(&c.more, 0.0, part(regular(BODY), t.muted));
            }
            ui.horizontal(|ui| ui.add(Label::new(job).wrap()));
            if !c.note.is_empty() {
                ui.add(Label::new(RichText::new(&c.note).color(t.muted)).wrap());
            }
            for line in &c.lines {
                ui.add(Label::new(RichText::new(line).color(t.text)).wrap());
            }
            if c.extra_lines > 0 {
                ui.add(
                    Label::new(RichText::new(format!("+ {} more", c.extra_lines)).color(t.muted))
                        .wrap(),
                );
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
