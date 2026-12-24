use crate::theme::{self, semibold, SMALL};
use egui::{pos2, Rect, RichText, Stroke, Ui};
use egui_plot::{PlotPoint, PlotTransform};

#[derive(Clone, Debug, PartialEq)]
pub struct WindowLimit {
    pub x0: f64,
    pub x1: f64,
    pub y: f64,
    pub label: String,
}

struct LimitBox {
    x0: f32,
    x1: f32,
    y: f32,
    size: egui::Vec2,
}

impl WindowLimit {
    pub(crate) fn draw(
        &self,
        ui: &mut Ui,
        shown: &PlotTransform,
        avoid: [&[[f64; 2]]; 3],
        t: &theme::Palette,
        blocked: &[Rect],
    ) {
        let frame = *shown.frame();
        let p0 = shown.position_from_point(&PlotPoint::new(self.x0, self.y));
        let p1 = shown.position_from_point(&PlotPoint::new(self.x1, self.y));
        let x0_px = p0.x.clamp(frame.left(), frame.right());
        let x1_px = p1.x.clamp(frame.left(), frame.right());
        let y_px = p0.y;
        if x1_px <= x0_px || !(frame.top()..=frame.bottom()).contains(&y_px) {
            return;
        }
        let painter = ui.painter().with_clip_rect(frame);
        painter.line_segment(
            [pos2(x0_px, y_px), pos2(x1_px, y_px)],
            Stroke::new(2.0, t.violet_mark),
        );
        let tick_bottom = (y_px + 5.0).min(frame.bottom());
        let tick_stroke = Stroke::new(1.25, t.violet_mark);
        painter.line_segment([pos2(x0_px, y_px), pos2(x0_px, tick_bottom)], tick_stroke);
        painter.line_segment([pos2(x1_px, y_px), pos2(x1_px, tick_bottom)], tick_stroke);

        if self.label.is_empty() {
            return;
        }
        let size = ui
            .fonts_mut(|f| f.layout_no_wrap(self.label.clone(), semibold(SMALL), t.violet))
            .size();
        if size.x + 8.0 > frame.width() || size.y + 4.0 > frame.height() {
            return;
        }
        let box_spec = LimitBox {
            x0: x0_px,
            x1: x1_px,
            y: y_px,
            size,
        };
        let Some(rect) = Self::pick_rect(&box_spec, shown, avoid, blocked) else {
            return;
        };
        ui.new_child(egui::UiBuilder::new().max_rect(rect)).add(
            egui::Label::new(
                RichText::new(&self.label)
                    .font(semibold(SMALL))
                    .color(t.violet),
            )
            .selectable(false),
        );
    }

    fn pick_rect(
        box_spec: &LimitBox,
        shown: &PlotTransform,
        avoid: [&[[f64; 2]]; 3],
        blocked: &[Rect],
    ) -> Option<Rect> {
        let frame = *shown.frame();
        let (x0_px, x1_px, y_px, size) = (box_spec.x0, box_spec.x1, box_spec.y, box_spec.size);
        let min_x = frame.left() + 4.0;
        let max_x = (frame.right() - size.x - 4.0).max(min_x);
        let above_y = y_px - size.y - 4.0;
        let below_y = y_px + 7.0;
        let y_primary = if above_y >= frame.top() + 2.0 {
            above_y
        } else {
            below_y.min(frame.bottom() - size.y - 2.0)
        };
        let y_alt = if above_y >= frame.top() + 2.0 {
            below_y
        } else {
            above_y
        }
        .clamp(frame.top() + 2.0, frame.bottom() - size.y - 2.0);
        let xs = [
            (x1_px - size.x).clamp(min_x, max_x),
            (x0_px.midpoint(x1_px) - size.x / 2.0).clamp(min_x, max_x),
            x0_px.clamp(min_x, max_x),
        ];
        let mut best: Option<(usize, Rect)> = None;
        for y in [y_primary, y_alt] {
            for x in xs {
                let cand = Rect::from_min_size(pos2(x, y), size);
                let hits = Self::label_hits(cand, shown, avoid, blocked);
                if hits == 0 {
                    return Some(cand);
                }
                if best.is_none_or(|(b, _)| hits < b) {
                    best = Some((hits, cand));
                }
            }
        }
        best.map(|(_, rect)| rect)
    }

    fn label_hits(
        cand: Rect,
        shown: &PlotTransform,
        avoid: [&[[f64; 2]]; 3],
        blocked: &[Rect],
    ) -> usize {
        let mut hits = blocked.iter().filter(|r| r.intersects(cand)).count();
        for series in avoid {
            for w in series.windows(2) {
                let pa = shown.position_from_point(&PlotPoint::new(w[0][0], w[0][1]));
                let pb = shown.position_from_point(&PlotPoint::new(w[1][0], w[1][1]));
                for k in 0..=4u8 {
                    let frac = f32::from(k) / 4.0;
                    let pt = pos2(pa.x + (pb.x - pa.x) * frac, pa.y + (pb.y - pa.y) * frac);
                    if cand.contains(pt) {
                        hits += 1;
                    }
                }
            }
        }
        hits
    }
}
