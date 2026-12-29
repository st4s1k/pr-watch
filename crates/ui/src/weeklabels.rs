use crate::theme::{self, semibold, SMALL};
use crate::weekchart::WeekPlot;
use egui::{pos2, Color32, Rect, Ui};
use egui_plot::{PlotPoint, PlotTransform};

pub(crate) const LABEL_INSET: f32 = 6.0;

struct VLineLabel<'a> {
    x: f64,
    y: f64,
    words: &'a str,
    colour: Color32,
    prefer_left: bool,
    align_bottom: bool,
}

pub(crate) struct WeekLabels;

impl WeekLabels {
    pub(crate) fn draw(
        ui: &Ui,
        shown: &PlotTransform,
        plot: &WeekPlot,
        t: &theme::Palette,
    ) -> Vec<Rect> {
        let mut rects = Vec::new();
        if let Some(ro) = &plot.run_out {
            let words = format!("Runs out {}", ro.label);
            if let Some(rect) = Self::vline_label(
                ui,
                shown,
                &VLineLabel {
                    x: ro.x,
                    y: 2.0,
                    words: &words,
                    colour: t.red,
                    prefer_left: true,
                    align_bottom: true,
                },
            ) {
                rects.push(rect);
            }
        }
        if let Some(end) = plot.spend.as_ref().and_then(|spend| spend.end.as_ref()) {
            if let Some(rect) = Self::vline_label(
                ui,
                shown,
                &VLineLabel {
                    x: end.x,
                    y: 34.0,
                    words: &end.label,
                    colour: t.amber,
                    prefer_left: end.x > 74.0,
                    align_bottom: false,
                },
            ) {
                rects.push(rect);
            }
        }
        rects
    }

    fn vline_label(ui: &Ui, shown: &PlotTransform, label: &VLineLabel<'_>) -> Option<Rect> {
        if label.words.is_empty() {
            return None;
        }
        let frame = *shown.frame();
        let galley =
            ui.painter()
                .layout_no_wrap(label.words.to_string(), semibold(SMALL), label.colour);
        let size = galley.size();
        let min_top = frame.top() + 2.0;
        let max_top = frame.bottom() - size.y - 2.0;
        if size.y + 4.0 > frame.height() || min_top > max_top {
            return None;
        }
        let anchor = shown.position_from_point(&PlotPoint::new(label.x, label.y));
        let left_of = anchor.x - LABEL_INSET - size.x;
        let right_of = anchor.x + LABEL_INSET;
        let fits_left = left_of >= frame.left();
        let fits_right = right_of + size.x <= frame.right();
        let most = (frame.right() - size.x).max(frame.left());
        let left = match (label.prefer_left, fits_left, fits_right) {
            (true, true, _) | (false, true, false) => left_of,
            (false, _, true) | (true, false, true) => right_of,
            (_, false, false) => {
                if anchor.x - frame.left() >= frame.right() - anchor.x {
                    left_of.clamp(frame.left(), most)
                } else {
                    right_of.clamp(frame.left(), most)
                }
            }
        };
        let raw_top = if label.align_bottom {
            anchor.y - size.y
        } else {
            anchor.y - size.y / 2.0
        };
        let top = raw_top.clamp(min_top, max_top);
        let rect = Rect::from_min_size(pos2(left, top), size);
        ui.painter()
            .with_clip_rect(frame)
            .galley(rect.min, galley, label.colour);
        Some(rect)
    }
}
