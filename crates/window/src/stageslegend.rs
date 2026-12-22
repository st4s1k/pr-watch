use crate::stages::{LegendItem, LegendMark};
use eframe::egui::{Galley, Pos2, Rect, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo};
use num_traits::ToPrimitive;
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Palette, Tone};
use prw_ui::widgets::{self, Mark};
use std::sync::Arc;

struct Entry {
    at: Vec2,
    mark: LegendMark,
    words: Arc<Galley>,
}

pub struct Legend {
    entries: Vec<Entry>,
    lines: usize,
}

impl Legend {
    pub fn of(ui: &Ui, items: &[LegendItem]) -> Legend {
        let ink = theme::tokens(ui.ctx()).muted;
        let room = ui.available_width();
        let (mut at, mut lines) = (Vec2::ZERO, 1);
        let mut entries = Vec::new();
        for item in items {
            let words =
                ui.painter()
                    .layout_no_wrap(item.text.clone(), theme::regular(theme::BODY), ink);
            let width = Self::mark_room(item.mark) + words.size().x;
            if at.x > 0.0 && at.x + width > room {
                at = Vec2::new(0.0, at.y + theme::ROW);
                lines += 1;
            }
            entries.push(Entry {
                at,
                mark: item.mark,
                words,
            });
            at.x += width + theme::WIDE_GAP;
        }
        Legend { entries, lines }
    }

    pub fn high(&self) -> f32 {
        theme::ROW * self.lines.to_f32().unwrap_or(1.0) + theme::SMALL_GAP
    }

    pub fn ui(self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let size = Vec2::new(ui.available_width(), self.high());
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let start = rect.min + Vec2::new(0.0, theme::SMALL_GAP / 2.0);
        for Entry { at, mark, words } in self.entries {
            let lead = Self::mark_room(mark);
            let item = Vec2::new(lead + words.size().x, theme::ROW);
            let place = Rect::from_min_size(start + at, item);
            let id = ui.make_persistent_id(("legend", words.text()));
            ui.interact(place, id, Sense::hover())
                .widget_info(|| WidgetInfo::labeled(Role::Label, true, words.text()));
            let middle = place.center().y;
            Self::mark(
                ui,
                t,
                Pos2::new(place.left() + theme::MARK_BOX / 2.0, middle),
                mark,
            );
            let top = middle - words.size().y / 2.0;
            ui.painter()
                .galley(Pos2::new(place.left() + lead, top), words, t.muted);
        }
    }

    fn mark_room(mark: LegendMark) -> f32 {
        if mark == LegendMark::Off {
            theme::NO_GAP
        } else {
            theme::MARK_BOX + theme::ROW_GAP
        }
    }

    fn mark(ui: &Ui, t: &Palette, at: Pos2, mark: LegendMark) {
        match mark {
            LegendMark::Done => {
                let size = Vec2::splat(theme::ICON);
                Icon::Check.paint(ui, Rect::from_center_size(at, size), t.green);
            }
            LegendMark::Waits => widgets::mark(ui, at, Mark::Ring(Tone::Amber)),
            LegendMark::Run => widgets::mark(ui, at, Mark::Ring(Tone::Blue)),
            LegendMark::Go => widgets::mark(ui, at, Mark::Hollow),
            LegendMark::Holds => {
                let swatch = Rect::from_center_size(at, Vec2::splat(theme::SMALL_GAP * 2.0));
                ui.painter().rect(
                    swatch,
                    theme::corner(),
                    t.blue.gamma_multiply(theme::MAP_WASH),
                    Stroke::new(theme::KIT_STROKE, t.blue),
                    StrokeKind::Inside,
                );
            }
            LegendMark::Off => {}
        }
    }
}
