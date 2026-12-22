use eframe::egui::{Pos2, Rect, Shape, Stroke, Ui};
use num_traits::ToPrimitive;
use prw_ui::theme;
use std::f32::consts::FRAC_PI_2;

const ARC_STEPS: u8 = 6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kid {
    pub cy: f32,
    pub end: f32,
}

impl Kid {
    fn at(rect: Rect, level: u8) -> f32 {
        rect.left() + theme::PAD + f32::from(level) * theme::TREE_STEP
    }

    pub fn ticket(rect: Rect, level: u8, opens: bool) -> Kid {
        let at = Self::at(rect, level);
        Kid {
            cy: rect.top() + theme::TICKET_ROW / 2.0,
            end: if opens {
                at
            } else {
                at + theme::CARET - 2.0 * theme::TIGHT_GAP
            },
        }
    }

    pub fn words(cy: f32, left: f32) -> Kid {
        Kid {
            cy,
            end: left - theme::ROW_GAP,
        }
    }

    pub fn sub_line(rect: Rect, level: u8, cy: f32) -> Kid {
        Self::words(cy, Self::at(rect, level))
    }

    pub fn pr(rect: Rect, level: u8) -> Kid {
        Kid {
            cy: rect.center().y,
            end: Self::at(rect, level) + theme::KIT_STROKE,
        }
    }

    pub fn sub(rect: Rect, level: u8, caret: bool) -> Kid {
        let at = Self::at(rect, level);
        Kid {
            cy: rect.center().y,
            end: if caret {
                at
            } else {
                at + theme::CARET - 2.0 * theme::TIGHT_GAP
            },
        }
    }
}

pub struct Branch<'a> {
    pub left: f32,
    pub top: f32,
    pub level: u8,
    pub kids: &'a [Kid],
}

impl<'a> Branch<'a> {
    pub fn from_head(left: f32, head_cy: f32, level: u8, kids: &'a [Kid]) -> Self {
        Branch {
            left,
            top: head_cy + theme::CARET / 2.0,
            level,
            kids,
        }
    }

    pub fn paint(&self, ui: &Ui) {
        let Some((last, earlier)) = self.kids.split_last() else {
            return;
        };
        let t = theme::tokens(ui.ctx());
        let stroke = Stroke::new(theme::KIT_STROKE, t.guide);
        let x =
            self.left + theme::PAD + f32::from(self.level) * theme::TREE_STEP + theme::CARET / 2.0;
        for kid in earlier {
            ui.painter().hline(x..=kid.end, kid.cy, stroke);
        }
        let radius = theme::TREE_CORNER;
        let arc = (0..=ARC_STEPS).map(|step| {
            let angle = FRAC_PI_2 * step.to_f32().unwrap_or_default()
                / ARC_STEPS.to_f32().unwrap_or_default();
            Pos2::new(
                x + radius - radius * angle.cos(),
                last.cy - radius + radius * angle.sin(),
            )
        });
        let path: Vec<Pos2> = std::iter::once(Pos2::new(x, self.top))
            .chain(arc)
            .chain(std::iter::once(Pos2::new(last.end, last.cy)))
            .collect();
        ui.painter().add(Shape::line(path, stroke));
    }
}
