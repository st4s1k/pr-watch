// Antigravity's quota behind a Quota link in Settings' foot, after the Antigravity switch (the maintainer, 2026-10-30,
// quiz "A Quota link"; DECISIONS "Antigravity's quota shows behind a Quota link"). The link is amber when the Claude
// models have under 25 % left of the 5 hours or the week, red at 0 %, plain otherwise. A click opens a popup like the
// other popups: "Antigravity quota" and "read HH:MM", a table of families by 5 hours and week, each cell "49 % left ·
// 04:41" (the refill time in local time, a date with it for another day than today's, as sources.rs says a wait).
// A line agy gave that cannot be read, or an agy that failed, is a red row with its words; before the first run it says so.
use crate::reader::quota::{Limit, Quota, Span};
use crate::reader::when::When;
use crate::theme::{regular, semibold, Tone, BODY, RED, TEXT, TEXT2, TEXT3};
use crate::Error;
use eframe::egui::{self, Popup, RichText, Ui};
use jiff::tz::TimeZone;
use jiff::Timestamp;

/// Under this share left, the link is amber
const LOW: u8 = 25;
/// The family the runners' sessions use
const CLAUDE: &str = "Claude";

/// The link's tone: the lowest % left of the Claude models in either span: 0 is red, under 25 amber, else (or unknown) plain
pub fn tone(quota: &Option<Result<Quota, Error>>) -> Tone {
    let Some(Ok(q)) = quota else {
        return Tone::Plain;
    };
    tone_of(q.limits.iter().flatten())
}

/// The tone of some limits: the lowest % left among those of the Claude models
pub fn tone_of<'a>(limits: impl Iterator<Item = &'a Limit>) -> Tone {
    let lowest = limits
        .filter(|l| l.family.starts_with(CLAUDE))
        .filter_map(|l| l.left)
        .min();
    match lowest {
        Some(0) => Tone::Bad,
        Some(n) if n < LOW => Tone::Warn,
        _ => Tone::Plain,
    }
}

/// One line of the popup's table: a family and its two spans, or one red line of words
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub cells: [String; 3],
    pub red: bool,
}

fn red(words: String) -> Row {
    Row {
        cells: [words, String::new(), String::new()],
        red: true,
    }
}

/// A family as the popup names it
fn family(name: &str) -> String {
    match name {
        n if n.starts_with("Claude and GPT") => "Claude models".into(),
        n if n.eq_ignore_ascii_case("Gemini Models") => "Gemini".into(),
        n => n.into(),
    }
}

/// "49 % left · 04:41": the share left and when it refills, seen at `now` in `zone`
fn cell(limit: &Limit, now: i64, zone: &TimeZone) -> String {
    let Some(left) = limit.left else {
        return "off".into();
    };
    let left = format!("{left} % left");
    let (Some(refill), Ok(now)) = (limit.refill, Timestamp::from_second(now)) else {
        return left;
    };
    match When::back(refill, now, zone, "") {
        Some(at) => format!("{left} · {at}"),
        None => left,
    }
}

/// The popup's rows for what agy gave: a row per family (the Claude models first, then the others as they came), then a
/// red row for each line it could not read
pub fn rows_in(q: &Quota, now: i64, zone: &TimeZone) -> Vec<Row> {
    let mut names: Vec<String> = vec![];
    for l in q.limits.iter().flatten() {
        if !names.contains(&family(&l.family)) {
            names.push(family(&l.family));
        }
    }
    names.sort_by_key(|n| !n.starts_with(CLAUDE)); // stable: the rest keep their order
    let mut rows: Vec<Row> = names
        .iter()
        .map(|name| {
            let of = |span| {
                q.limits
                    .iter()
                    .flatten()
                    .find(|l| family(&l.family) == *name && l.span == span)
            };
            let say = |span| of(span).map_or(String::new(), |l| cell(l, now, zone));
            Row {
                cells: [name.clone(), say(Span::FiveHours), say(Span::Week)],
                red: false,
            }
        })
        .collect();
    rows.extend(
        q.limits
            .iter()
            .filter_map(|l| l.as_ref().err())
            .cloned()
            .map(red),
    );
    rows
}

/// The rows to draw for the last run: none read yet, agy failed, or its lines
pub fn popup_rows(quota: &Option<Result<Quota, Error>>, now: i64) -> Vec<Row> {
    match quota {
        None => vec![Row {
            cells: ["Not read yet".into(), String::new(), String::new()],
            red: false,
        }],
        Some(Err(why)) => vec![red(why.to_string())],
        Some(Ok(q)) => rows_in(q, now, &TimeZone::system()),
    }
}

/// "HH:MM" of `secs` since 1970 in `zone`
pub fn hm(secs: i64, zone: &TimeZone) -> String {
    let at = Timestamp::from_second(secs).unwrap_or_default();
    at.to_zoned(zone.clone()).strftime("%H:%M").to_string()
}

/// The Quota link, as the Billing link beside it looks, tinted by its tone; a click opens the popup. True on the click that
/// opens it: the caller reads the quota then (quota_read.rs)
pub fn link(ui: &mut Ui, quota: &Option<Result<Quota, Error>>) -> bool {
    let mut words = RichText::new("Quota").font(regular(BODY));
    if tone(quota) != Tone::Plain {
        words = words.color(tone(quota).colour());
    }
    let res = ui.link(words);
    let popup = Popup::from_toggle_button_response(&res);
    let opened = res.clicked() && popup.is_open();
    popup.show(|ui| {
        ui.set_max_width(430.0);
        ui.label(
            RichText::new("Antigravity quota")
                .font(semibold(BODY))
                .color(TEXT),
        );
        if let Some(Ok(q)) = quota {
            ui.label(RichText::new(format!("read {}", hm(q.at, &TimeZone::system()))).color(TEXT3));
        }
        let now = Timestamp::now().as_second();
        let mut reds: Vec<String> = vec![];
        egui::Grid::new("antigravity quota")
            .num_columns(3)
            .spacing(egui::vec2(16.0, 4.0))
            .show(ui, |ui| {
                for name in ["", "5 hours", "Week"] {
                    ui.label(RichText::new(name).color(TEXT3));
                }
                ui.end_row();
                let rows = popup_rows(quota, now);
                for row in rows.iter().filter(|r| !r.red) {
                    ui.label(RichText::new(&row.cells[0]).color(TEXT2));
                    for c in &row.cells[1..] {
                        ui.label(RichText::new(c).color(TEXT));
                    }
                    ui.end_row();
                }
                // a red line is drawn under the table across the popup's full width, not wrapped in its first column
                for row in rows.iter().filter(|r| r.red) {
                    reds.push(row.cells[0].clone());
                }
            });
        for words in reds {
            ui.add(egui::Label::new(RichText::new(words).color(RED)).wrap());
        }
    });
    opened
}
