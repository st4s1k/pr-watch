use crate::parts::{self, cut, pill};
use crate::reader::releases::{Blocker, BlockerState, NextRelease};
use crate::status::plural;
use crate::Board;
use eframe::egui::{
    accesskit::Role, collapsing_header::CollapsingState, pos2, vec2, Align, Color32, CornerRadius,
    Frame, Id, Label, Layout, Margin, Rect, RichText, Sense, Stroke, Ui, UiBuilder, WidgetInfo,
};
use jiff::Zoned;
use prw_ui::density::Density;
use prw_ui::icons::Icon;
use prw_ui::parts::pill_width;
use prw_ui::splitrow::SplitRow;
use prw_ui::stepbar::{step_bar, Seg};
use prw_ui::theme::{
    self, regular, semibold, Palette, Tone, BODY, KIT_CARD_PAD, ROW, ROW_GAP, ROW_MARGIN,
    SMALL_GAP, SMALL_MARGIN, TIGHT_GAP,
};
use std::f32::consts::FRAC_PI_2;

pub const FOLD: &str = "NEXT RELEASE";

const COL_GAP: f32 = 16.0;
const CHEVRON_SIZE: f32 = 12.0;
const TAG_SIZE: f32 = 14.0;
const PIVOT: f32 = 0.5;
const TITLE_MIN: f32 = 140.0;

pub struct NextReleaseStrip;

impl NextReleaseStrip {
    pub fn show(ui: &mut Ui, b: &mut Board, nr: &NextRelease) -> bool {
        if !nr.has_content() {
            return false;
        }
        let t = theme::tokens(ui.ctx());
        let up_to_date = nr.is_up_to_date();
        let margin = if up_to_date {
            Margin::symmetric(KIT_CARD_PAD, ROW_MARGIN)
        } else {
            Margin::symmetric(KIT_CARD_PAD, SMALL_MARGIN)
        };
        let frame = Frame::new()
            .fill(t.panel)
            .stroke(Stroke::new(1.0, t.hair))
            .corner_radius(theme::corner())
            .inner_margin(margin);
        let drawn = frame.show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if up_to_date {
                Self::up_to_date_row(ui, nr, t);
            } else {
                Self::active_body(ui, b, nr, t);
            }
        });
        let rect = drawn.response.rect;
        parts::record(ui, FOLD, rect, rect);
        true
    }

    fn up_to_date_row(ui: &mut Ui, nr: &NextRelease, t: &Palette) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
        let mut inner = ui.new_child(
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        inner.spacing_mut().item_spacing.x = SMALL_GAP;
        let chevron_rect = Self::icon_rect(&mut inner, CHEVRON_SIZE);
        Icon::Right
            .image(CHEVRON_SIZE)
            .tint(t.faint)
            .paint_at(&inner, chevron_rect);
        inner.add(Icon::Release.image(TAG_SIZE).tint(t.faint));
        inner
            .add(Label::new(RichText::new("Release").font(semibold(BODY)).color(t.muted)).extend());
        inner.add(
            Label::new(
                RichText::new(&nr.latest_tag)
                    .font(regular(BODY))
                    .color(t.muted),
            )
            .extend(),
        );
        inner.add(Label::new(RichText::new("·").font(regular(BODY)).color(t.faint)).extend());
        let (res, elided) = cut(
            &mut inner,
            "Up to date · no unreleased changes",
            regular(BODY),
            t.faint,
        );
        if elided {
            res.on_hover_text("Up to date · no unreleased changes");
        }
    }

    fn active_body(ui: &mut Ui, b: &mut Board, nr: &NextRelease, t: &Palette) {
        let open = !b.folded.contains(FOLD);
        let state_id = Id::unique(("fold", FOLD));
        let mut state = CollapsingState::load_with_default_open(ui.ctx(), state_id, open);
        state.set_open(open);
        let openness = state.openness(ui.ctx());
        state.store(ui.ctx());
        let segs = nr.steps();
        if Self::header_row(ui, nr, segs, openness, t) {
            b.fold(FOLD);
        }
        ui.add_space(ROW_GAP);
        step_bar(ui, "Next release", &segs);
        if open {
            Self::drawer(ui, nr, t);
        }
    }

    fn header_row(
        ui: &mut Ui,
        nr: &NextRelease,
        segs: [Seg; 4],
        openness: f32,
        t: &Palette,
    ) -> bool {
        let markers = Self::markers(nr, segs, t);
        let dot_w = prw_ui::parts::text_width(ui.ctx(), "·", regular(BODY));
        let mut marker_parts = Vec::new();
        for (i, (label, _, bold)) in markers.iter().enumerate() {
            if i > 0 {
                marker_parts.push(dot_w);
            }
            let font = if *bold { semibold(BODY) } else { regular(BODY) };
            marker_parts.push(prw_ui::parts::text_width(ui.ctx(), label, font));
        }
        let right_w = ui
            .scope(|ui| {
                ui.spacing_mut().item_spacing.x = SMALL_GAP;
                SplitRow::sum_w(ui, &marker_parts)
            })
            .inner;
        let left_min = CHEVRON_SIZE
            + SMALL_GAP
            + TAG_SIZE
            + SMALL_GAP
            + prw_ui::parts::text_width(ui.ctx(), "Next release", semibold(BODY)).min(TITLE_MIN);
        let (status_text, status_colour) = Self::header_status(nr, t);
        let top_left = ui.cursor().min;
        let avail = ui.available_width();
        let (line1_rect, right_rect) = SplitRow::wrap(right_w, left_min)
            .min_height(ROW)
            .gap(SMALL_GAP)
            .show(
                ui,
                |ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
                    let mut inner = ui.new_child(
                        UiBuilder::new()
                            .max_rect(rect)
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    inner.spacing_mut().item_spacing.x = SMALL_GAP;
                    let chevron_rect = Self::icon_rect(&mut inner, CHEVRON_SIZE);
                    Icon::Right
                        .image(CHEVRON_SIZE)
                        .tint(t.faint)
                        .rotate(openness * FRAC_PI_2, vec2(PIVOT, PIVOT))
                        .paint_at(&inner, chevron_rect);
                    inner.add(Icon::Release.image(TAG_SIZE).tint(t.muted));
                    inner.add(
                        Label::new(
                            RichText::new("Next release")
                                .font(semibold(BODY))
                                .color(t.text),
                        )
                        .truncate(),
                    );
                    if !nr.next_tag.is_empty() {
                        inner.add(
                            Label::new(
                                RichText::new(&nr.next_tag)
                                    .font(semibold(BODY))
                                    .color(t.text),
                            )
                            .truncate(),
                        );
                    }
                    inner.add(
                        Label::new(RichText::new("·").font(regular(BODY)).color(t.faint)).extend(),
                    );
                    inner.add(
                        Label::new(
                            RichText::new(&status_text)
                                .font(regular(BODY))
                                .color(status_colour),
                        )
                        .truncate(),
                    );
                    rect
                },
                |ui| {
                    ui.spacing_mut().item_spacing.x = SMALL_GAP;
                    for (i, (label, colour, bold)) in markers.into_iter().enumerate() {
                        if i > 0 {
                            ui.add(
                                Label::new(RichText::new("·").font(regular(BODY)).color(t.faint))
                                    .extend(),
                            );
                        }
                        let font = if bold { semibold(BODY) } else { regular(BODY) };
                        ui.add(Label::new(RichText::new(label).font(font).color(colour)).extend());
                    }
                    ui.min_rect()
                },
            );
        let bottom = if right_rect.is_positive() {
            line1_rect.bottom().max(right_rect.bottom())
        } else {
            line1_rect.bottom()
        };
        let hit_rect = Rect::from_min_max(top_left, pos2(top_left.x + avail, bottom));
        let mut row = ui.interact(hit_rect, Id::unique(("header", FOLD)), Sense::click());
        row.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Next release"));
        if nr.cutting_minutes.is_none() {
            if let Some(said) = &nr.scan_stopped {
                row = row.on_hover_text(said);
            }
        }
        row.clicked()
    }

    fn drawer(ui: &mut Ui, nr: &NextRelease, t: &Palette) {
        ui.add_space(SMALL_GAP);
        let (sep, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
        ui.painter().rect_filled(sep, CornerRadius::ZERO, t.hair);
        ui.add_space(SMALL_GAP);
        let total = ui.available_width();
        if Density::of_ui(ui).is_wide() {
            let col_w = ((total - COL_GAP) / 2.0).max(80.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = COL_GAP;
                ui.allocate_ui_with_layout(vec2(col_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                    ui.set_width(col_w);
                    Self::changes_column(ui, nr, t);
                });
                ui.allocate_ui_with_layout(vec2(col_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                    ui.set_width(col_w);
                    Self::blockers_column(ui, nr, t);
                });
            });
        } else {
            Self::changes_column(ui, nr, t);
            ui.add_space(SMALL_GAP);
            Self::blockers_column(ui, nr, t);
        }
    }

    fn changes_column(ui: &mut Ui, nr: &NextRelease, t: &Palette) {
        ui.label(
            RichText::new(format!("Changes ({})", nr.changes.len()))
                .font(semibold(BODY))
                .color(t.text),
        );
        ui.add_space(TIGHT_GAP);
        if nr.changes.is_empty() {
            ui.label(
                RichText::new("No unreleased entries.")
                    .font(regular(BODY))
                    .color(t.faint),
            );
            return;
        }
        let green = Tone::Green.colour(t);
        for title in &nr.changes {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SMALL_GAP;
                ui.add(Label::new(RichText::new("✓").font(regular(BODY)).color(green)).extend());
                let (res, elided) = cut(ui, title, regular(BODY), t.text);
                if elided {
                    res.on_hover_text(title);
                }
            });
        }
    }

    fn blockers_column(ui: &mut Ui, nr: &NextRelease, t: &Palette) {
        let amber = Tone::Amber.colour(t);
        if !nr.bugs.is_empty() {
            let head = if nr.latest_tag.is_empty() {
                format!("Blocking bugs ({} frozen)", nr.bugs.len())
            } else {
                format!(
                    "Blocking bugs ({} frozen from {})",
                    nr.bugs.len(),
                    nr.latest_tag
                )
            };
            ui.label(RichText::new(head).font(semibold(BODY)).color(amber));
            ui.add_space(TIGHT_GAP);
            if let Some(line) = nr.wait_end_line(&Zoned::now()) {
                ui.label(RichText::new(line).font(regular(BODY)).color(t.muted));
                ui.add_space(TIGHT_GAP);
            }
            for bug in &nr.bugs {
                Self::blocker_row(ui, bug, t);
            }
            return;
        }
        if !nr.suite_blockers.is_empty() {
            let head = format!(
                "Blocking tests ({} frozen from red suite)",
                nr.suite_blockers.len()
            );
            ui.label(RichText::new(head).font(semibold(BODY)).color(amber));
            ui.add_space(TIGHT_GAP);
            for item in &nr.suite_blockers {
                Self::blocker_row(ui, item, t);
            }
            return;
        }
        if let Some(said) = &nr.scan_stopped {
            Self::scan_stopped_block(ui, said, nr.failed_log.as_deref(), amber, t);
            return;
        }
        if let Some(log) = &nr.failed_log {
            ui.label(
                RichText::new("Release cut failed")
                    .font(semibold(BODY))
                    .color(amber),
            );
            ui.add_space(TIGHT_GAP);
            let (res, elided) = cut(ui, log, regular(BODY), t.muted);
            if elided {
                res.on_hover_text(log);
            }
            return;
        }
        if let Some(mins) = nr.cutting_minutes {
            ui.label(
                RichText::new("Publishing")
                    .font(semibold(BODY))
                    .color(Tone::Blue.colour(t)),
            );
            ui.add_space(TIGHT_GAP);
            ui.label(
                RichText::new(format!("Cutting DMG · {mins} min"))
                    .font(regular(BODY))
                    .color(t.muted),
            );
            return;
        }
        if let Some(mins) = nr.suite_running {
            ui.label(
                RichText::new("Release suite")
                    .font(semibold(BODY))
                    .color(Tone::Blue.colour(t)),
            );
            ui.add_space(TIGHT_GAP);
            ui.label(
                RichText::new(format!("Running · {mins} min"))
                    .font(regular(BODY))
                    .color(t.muted),
            );
            return;
        }
        ui.label(
            RichText::new("Blockers")
                .font(semibold(BODY))
                .color(t.muted),
        );
        ui.add_space(TIGHT_GAP);
        ui.label(
            RichText::new("None · ready for release")
                .font(regular(BODY))
                .color(t.faint),
        );
    }

    fn scan_stopped_block(ui: &mut Ui, said: &str, log: Option<&str>, amber: Color32, t: &Palette) {
        ui.label(
            RichText::new("Stopped by the file scan")
                .font(semibold(BODY))
                .color(amber),
        );
        ui.add_space(TIGHT_GAP);
        let (res, elided) = cut(ui, said, regular(BODY), t.muted);
        if elided {
            res.on_hover_text(said);
        }
        if let Some(log) = log {
            let (res, elided) = cut(ui, log, regular(BODY), t.faint);
            if elided {
                res.on_hover_text(log);
            }
        }
    }

    fn blocker_row(ui: &mut Ui, blocker: &Blocker, t: &Palette) {
        let word = blocker.state.word();
        let pill_w = pill_width(ui.ctx(), word);
        SplitRow::single(pill_w)
            .min_height(ROW)
            .gap(SMALL_GAP)
            .show(
                ui,
                |ui| {
                    ui.spacing_mut().item_spacing.x = SMALL_GAP;
                    ui.add(
                        Label::new(
                            RichText::new("●")
                                .font(regular(BODY))
                                .color(Tone::Amber.colour(t)),
                        )
                        .extend(),
                    );
                    let (res, elided) = cut(ui, &blocker.title, regular(BODY), t.text);
                    if elided {
                        res.on_hover_text(&blocker.title);
                    }
                },
                |ui| {
                    pill(ui, word, Self::blocker_tone(blocker.state), false);
                },
            );
    }

    fn blocker_tone(state: BlockerState) -> Tone {
        match state {
            BlockerState::Building => Tone::Blue,
            BlockerState::Queued => Tone::Plain,
            BlockerState::Parked => Tone::Amber,
        }
    }

    fn icon_rect(ui: &mut Ui, size: f32) -> Rect {
        let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
        rect
    }

    fn header_status(nr: &NextRelease, t: &Palette) -> (String, Color32) {
        if let Some(mins) = nr.cutting_minutes {
            return (format!("Cutting DMG · {mins} min"), Tone::Blue.colour(t));
        }
        if nr.scan_stopped.is_some() {
            return ("Stopped by the file scan".into(), Tone::Amber.colour(t));
        }
        if nr.failed_log.is_some() {
            return ("Failed".into(), Tone::Amber.colour(t));
        }
        if let Some(mins) = nr.suite_running {
            return (format!("Suite · {mins} min"), Tone::Blue.colour(t));
        }
        (plural(nr.changes.len(), "change", "changes"), t.muted)
    }

    fn markers(nr: &NextRelease, segs: [Seg; 4], t: &Palette) -> [(String, Color32, bool); 4] {
        let green = Tone::Green.colour(t);
        let amber = Tone::Amber.colour(t);
        let blue = Tone::Blue.colour(t);
        let changes = ("✓ Changes".into(), green, false);
        let bugs = if segs[1] == Seg::Held {
            (
                format!("● {} left", plural(nr.bugs.len(), "bug", "bugs")),
                amber,
                true,
            )
        } else {
            ("✓ Bugs".into(), green, false)
        };
        let suite = match segs[2] {
            Seg::Done => ("✓ Suite".into(), green, false),
            Seg::Now => ("↻ Suite".into(), blue, true),
            Seg::Held => (
                format!(
                    "● {} left",
                    plural(nr.suite_blockers.len(), "test", "tests")
                ),
                amber,
                true,
            ),
            _ => ("○ Suite".into(), t.faint, false),
        };
        let publish = match segs[3] {
            Seg::Now => (
                format!("↻ Publish {} min", nr.cutting_minutes.unwrap_or(0)),
                blue,
                true,
            ),
            Seg::Held => ("● Publish".into(), amber, true),
            _ => ("○ Publish".into(), t.faint, false),
        };
        [changes, bugs, suite, publish]
    }
}
