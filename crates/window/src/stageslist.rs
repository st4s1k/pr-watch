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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ListGo {
    Flip(String),
    Open(String),
}

#[derive(Clone, Copy)]
enum Sign {
    Check,
    Dot(Tone),
    Ring,
}

struct Entry<'a> {
    sign: Sign,
    name: &'a str,
    time: &'a str,
    words: &'a str,
    detail: &'a str,
    rounds: &'a [String],
    label: &'a str,
    quiet: bool,
    tone: Option<Tone>,
}

pub struct List<'a> {
    pub answer: &'a StagesAnswer,
    pub shown: &'a HashSet<String>,
}

impl List<'_> {
    pub fn ui(&self, ui: &mut Ui) -> Option<ListGo> {
        ui.spacing_mut().item_spacing.y = theme::NO_GAP;
        let answer = self.answer;
        let mut go = None;
        if !answer.subtasks.is_empty() {
            Self::heading(ui, "Subtasks", None);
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

    pub(crate) fn tone(name: &str) -> Tone {
        match name {
            "run" => Tone::Blue,
            "merged" => Tone::Green,
            _ => Tone::Amber,
        }
    }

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
            rect.left() + f32::from(theme::PANE_PAD),
            rect.bottom() - galley.size().y - theme::TIGHT_GAP,
        );
        ui.painter().galley(at, galley, ink);
    }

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

    fn link(ui: &mut Ui, link: &PrLink) -> Option<ListGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        ui.horizontal(|ui| {
            ui.add_space(f32::from(theme::PANE_PAD) + theme::MARK_BOX + theme::WIDE_GAP);
            if widgets::link(ui, &link.pr.replace('#', " #"), false).clicked() {
                go = Some(ListGo::Open(link.pr.clone()));
            }
            ui.label(egui::RichText::new(format!("\u{b7} {}", link.label)).color(t.muted));
        });
        go
    }

    fn entry(ui: &mut Ui, entry: &Entry, press: Option<bool>) -> bool {
        let t = theme::tokens(ui.ctx());
        let pad = f32::from(theme::PANE_PAD);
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
        let clickable = press.is_some() || (entry.tone.is_none() && !entry.quiet);
        let sense = if clickable {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(egui::vec2(width, high), sense);
        let response = if clickable {
            response.widget_info(|| {
                WidgetInfo::selected(Role::Button, true, press.unwrap_or(false), entry.label)
            });
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response.widget_info(|| WidgetInfo::labeled(Role::Label, true, entry.label));
            response
        };
        Self::ground(ui, t, entry, rect, response.hovered() && clickable);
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
            let time_top = rect.top() + (theme::ROW - time.size().y) / 2.0;
            ui.painter().galley(
                Pos2::new(rect.right() - pad - time_width, time_top),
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
        response.clicked() && clickable
    }

    fn wrapped(ui: &Ui, words: &str, ink: Color32, room: f32) -> std::sync::Arc<egui::Galley> {
        let mut job = LayoutJob::single_section(
            words.to_string(),
            TextFormat::simple(theme::regular(theme::SMALL), ink),
        );
        job.wrap.max_width = room;
        ui.painter().layout_job(job)
    }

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
