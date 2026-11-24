// The Stages map's list, left of the picture: Done, Now and To go for a PR or a ticket, or a story's subtasks. A press on a
// Done or Now row shows its when, by whom and why under it, and a ticket's PR open row lists the ticket's PRs, each a map of
// its own. A press on a subtask opens that subtask's map. The rows are what `prw` words (`stages::StagesAnswer`); this
// only draws them and says which one was pressed.
use crate::stages::{GoRow, PrLink, StageRow, StagesAnswer, SubMark, SubRow, TICKET};
use eframe::egui::{
    self, text::LayoutJob, Color32, Pos2, Rect, Role, Sense, Stroke, TextFormat, Ui, Vec2,
    WidgetInfo,
};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Palette, Tone};
use prw_ui::widgets::{self, Mark};
use std::borrow::Cow;
use std::collections::HashSet;

/// What a press on the list asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ListGo {
    /// Show or hide the detail of the row of this key.
    Flip(String),
    /// Open this map (`ticket:KEY` or `repo#number`) from the one shown.
    Open(String),
}

/// The sign at the left of a row.
#[derive(Clone, Copy)]
enum Sign {
    Check,
    Dot(Tone),
    Ring,
}

/// A row as it is drawn: its sign, name, the time at its right, the words under the name and the detail a press shows.
struct Entry<'a> {
    sign: Sign,
    name: &'a str,
    time: &'a str,
    words: &'a str,
    detail: &'a str,
    /// A teammate's PR's Reviewing now: a line for each round, under its words.
    rounds: &'a [String],
    /// The name of the row for a screen reader and a test: the same as `name` unless a title follows it.
    label: &'a str,
    /// Dim the name: a step still to go.
    quiet: bool,
    /// The tone the row's name and tint take: the one it is in.
    tone: Option<Tone>,
}

/// The list over an answer and the rows that show their detail.
pub struct List<'a> {
    pub answer: &'a StagesAnswer,
    pub shown: &'a HashSet<String>,
}

impl List<'_> {
    /// Draws the list. Gives what was pressed, the first press of the frame.
    pub fn ui(&self, ui: &mut Ui) -> Option<ListGo> {
        crate::profile_fn!();
        ui.spacing_mut().item_spacing.y = theme::NO_GAP;
        let answer = self.answer;
        let mut go = None;
        if !answer.subtasks.is_empty() {
            Self::heading(
                ui,
                &format!("Subtasks \u{b7} {}", answer.subtasks.len()),
                None,
            );
            for one in &answer.subtasks {
                if Self::subtask(ui, one) {
                    go = Some(ListGo::Open(format!("{TICKET}{}", one.key)));
                }
            }
        }
        if !answer.done.is_empty() {
            Self::heading(ui, &format!("Done \u{b7} {}", answer.done.len()), None);
            for row in &answer.done {
                go = go.or(self.stage(ui, row, Sign::Check, None));
            }
        }
        if let Some(now) = &answer.now {
            let tone = Self::tone(&answer.tone);
            Self::heading(ui, "Now", Some(tone));
            go = go.or(self.stage(ui, now, Sign::Dot(tone), Some(tone)));
        }
        if !answer.to_go.is_empty() {
            Self::heading(ui, &format!("To go \u{b7} {}", answer.to_go.len()), None);
            for one in &answer.to_go {
                Self::ahead(ui, one);
            }
        }
        go
    }

    /// The tone of the row it is in: amber while it waits, blue while it runs, green once it ended.
    fn tone(name: &str) -> Tone {
        match name {
            "run" => Tone::Blue,
            "merged" => Tone::Green,
            _ => Tone::Amber,
        }
    }

    /// A small heading over a part of the list, in the tone of the row it is in.
    fn heading(ui: &mut Ui, words: &str, tone: Option<Tone>) {
        let t = theme::tokens(ui.ctx());
        let ink = tone.map_or(t.muted, |tone| tone.colour(t));
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), theme::HEAD_ROW + theme::ROW_GAP),
            Sense::hover(),
        );
        response.widget_info(|| WidgetInfo::labeled(Role::Heading, true, words));
        let galley =
            ui.painter()
                .layout_no_wrap(words.to_string(), theme::semibold(theme::SMALL), ink);
        let at = Pos2::new(
            rect.left() + theme::DETAIL_PAD_X as f32,
            rect.bottom() - galley.size().y - theme::TIGHT_GAP,
        );
        ui.painter().galley(at, galley, ink);
    }

    /// A Done or Now row: a press flips its detail; shown, a ticket's PR open row lists its PRs under it.
    fn stage(&self, ui: &mut Ui, row: &StageRow, sign: Sign, tone: Option<Tone>) -> Option<ListGo> {
        let open = self.shown.contains(&row.key);
        let since = if row.time.is_empty() && !row.since.is_empty() {
            Cow::Owned(format!("since {}", row.since))
        } else {
            Cow::Borrowed(row.time.as_str())
        };
        let entry = Entry {
            sign,
            name: &row.label,
            time: &since,
            words: &row.words,
            detail: if open { &row.detail } else { "" },
            rounds: &row.rounds,
            label: &row.label,
            quiet: false,
            tone,
        };
        let mut go = Self::entry(ui, &entry, Some(open)).then(|| ListGo::Flip(row.key.clone()));
        if open {
            for link in &row.links {
                go = go.or(Self::link(ui, link));
            }
        }
        go
    }

    /// A step still to go: a ring, its name quiet, whose move it is under it. It does nothing when pressed.
    fn ahead(ui: &mut Ui, one: &GoRow) {
        let entry = Entry {
            sign: Sign::Ring,
            name: &one.label,
            time: "",
            words: &one.who,
            detail: "",
            rounds: &[],
            label: &one.label,
            quiet: true,
            tone: None,
        };
        Self::entry(ui, &entry, None);
    }

    /// A subtask: its mark, its key and title, and where it is under them. A press opens its map.
    fn subtask(ui: &mut Ui, one: &SubRow) -> bool {
        let name = format!("{} \u{b7} {}", one.key, one.title);
        let sign = match one.mark {
            SubMark::Done => Sign::Check,
            SubMark::Run => Sign::Dot(Tone::Blue),
            SubMark::Waits => Sign::Dot(Tone::Amber),
            SubMark::Ring => Sign::Ring,
        };
        let entry = Entry {
            sign,
            name: &name,
            time: "",
            words: &one.words,
            detail: "",
            rounds: &[],
            label: &one.key,
            quiet: false,
            tone: None,
        };
        Self::entry(ui, &entry, None)
    }

    /// A PR of the ticket: its words as a link that opens that PR's map, and where it stands after it.
    fn link(ui: &mut Ui, link: &PrLink) -> Option<ListGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        ui.horizontal(|ui| {
            ui.add_space(theme::DETAIL_PAD_X as f32 + theme::MARK_BOX + theme::WIDE_GAP);
            if widgets::link(ui, &link.pr.replace('#', " #"), false).clicked() {
                go = Some(ListGo::Open(link.pr.clone()));
            }
            ui.label(egui::RichText::new(format!("\u{b7} {}", link.label)).color(t.muted));
        });
        go
    }

    /// One row painted by hand: its tint and edge while it is the one it is in, the sign, the name, the time, the words and
    /// the detail. `press` is `Some(open)` for a row that flips (it reports its fold), `None` for one that is a plain press or none.
    /// True when pressed.
    fn entry(ui: &mut Ui, entry: &Entry, press: Option<bool>) -> bool {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let pad = theme::DETAIL_PAD_X as f32;
        let width = ui.available_width();
        let text_x = pad + theme::MARK_BOX + theme::SMALL_GAP;
        let room = (width - text_x - pad).max(0.0);
        let name_ink = if entry.quiet {
            t.muted
        } else {
            entry.tone.map_or(t.text, |tone| tone.colour(t))
        };
        let time = (!entry.time.is_empty()).then(|| {
            ui.painter().layout_no_wrap(
                entry.time.to_string(),
                theme::regular(theme::SMALL),
                t.muted,
            )
        });
        let time_width = time.as_ref().map_or(0.0, |galley| galley.size().x);
        let name = widgets::truncated(
            ui,
            entry.name,
            if entry.quiet {
                theme::regular(theme::BODY)
            } else {
                theme::semibold(theme::BODY)
            },
            name_ink,
            (room - time_width - theme::WIDE_GAP).max(0.0),
        );
        let words =
            (!entry.words.is_empty()).then(|| Self::wrapped(ui, entry.words, t.muted, room));
        let rounds: Vec<_> = entry
            .rounds
            .iter()
            .map(|round| Self::wrapped(ui, round, t.muted, room))
            .collect();
        let detail =
            (!entry.detail.is_empty()).then(|| Self::wrapped(ui, entry.detail, t.muted, room));
        let high = theme::ROW
            + words.as_ref().map_or(0.0, |galley| galley.size().y)
            + rounds
                .iter()
                .map(|galley| galley.size().y + theme::TIGHT_GAP)
                .sum::<f32>()
            + detail
                .as_ref()
                .map_or(0.0, |galley| galley.size().y + theme::TIGHT_GAP)
            + theme::ROW_GAP;
        let sense = if press.is_some() || entry.tone.is_none() && !entry.quiet {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(egui::vec2(width, high), sense);
        response.widget_info(|| {
            WidgetInfo::selected(Role::Button, true, press.unwrap_or(false), entry.label)
        });
        Self::ground(
            ui,
            t,
            entry,
            rect,
            response.hovered() && sense == Sense::click(),
        );
        let first = rect.top() + theme::ROW / 2.0;
        Self::sign(
            ui,
            t,
            entry.sign,
            Pos2::new(rect.left() + pad + theme::MARK_BOX / 2.0, first),
        );
        let left = rect.left() + text_x;
        let mut top = rect.top() + (theme::ROW - name.size().y) / 2.0;
        ui.painter().galley(Pos2::new(left, top), name, name_ink);
        if let Some(time) = time {
            ui.painter().galley(
                Pos2::new(rect.right() - pad - time_width, top),
                time,
                t.muted,
            );
        }
        top = rect.top() + theme::ROW;
        let lines = words.into_iter().chain(rounds).chain(detail);
        for galley in lines {
            let next = top + galley.size().y + theme::TIGHT_GAP;
            ui.painter().galley(Pos2::new(left, top), galley, t.muted);
            top = next;
        }
        response.clicked() && sense == Sense::click()
    }

    /// Words wrapped to `room`.
    fn wrapped(ui: &Ui, words: &str, ink: Color32, room: f32) -> std::sync::Arc<egui::Galley> {
        let mut job = LayoutJob::single_section(
            words.to_string(),
            TextFormat::simple(theme::regular(theme::SMALL), ink),
        );
        job.wrap.max_width = room;
        ui.painter().layout_job(job)
    }

    /// The tint under a row: the one it is in is washed in its tone with an edge at its left; a pressed-on row lights under the pointer.
    fn ground(ui: &Ui, t: &Palette, entry: &Entry, rect: Rect, hovered: bool) {
        if let Some(tone) = entry.tone {
            let ink = tone.colour(t);
            ui.painter()
                .rect_filled(rect, 0.0, ink.gamma_multiply(theme::MAP_DONE_WASH));
            let edge = Rect::from_min_size(rect.min, Vec2::new(theme::TIGHT_GAP, rect.height()));
            ui.painter().rect_filled(edge, 0.0, ink);
        } else if hovered {
            ui.painter().rect_filled(rect, 0.0, t.hover);
        }
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
    }

    fn sign(ui: &Ui, t: &Palette, sign: Sign, at: Pos2) {
        match sign {
            Sign::Check => {
                let size = Vec2::splat(theme::ICON);
                Icon::Check.paint(ui, Rect::from_center_size(at, size), t.green);
            }
            Sign::Dot(tone) => widgets::mark(ui, at, Mark::Ring(tone)),
            Sign::Ring => widgets::mark(ui, at, Mark::Hollow),
        }
    }
}
