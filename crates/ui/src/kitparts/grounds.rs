use crate::kit::{Fixture, Part, PartKind, PartState, PartStates, StateEntry};
use crate::theme::{self, Palette};
use egui::{Align2, Color32, Sense, Stroke, StrokeKind, Ui};

pub(crate) fn all() -> Vec<Box<dyn Part>> {
    vec![Box::new(SurfacesPart)]
}

type Ground = (&'static str, fn(&Palette) -> Color32);

const GROUNDS: [Ground; 17] = [
    ("chrome", |t| t.chrome),
    ("side", |t| t.side),
    ("bg", |t| t.bg),
    ("panel", |t| t.panel),
    ("head", |t| t.head),
    ("story_band", |t| t.story_band),
    ("band_hover", |t| t.band_hover),
    ("raised", |t| t.raised),
    ("picked", |t| t.picked),
    ("selected", |t| t.selected),
    ("hover", |t| t.hover),
    ("well", |t| t.well),
    ("code_bg", |t| t.code_bg),
    ("card", |t| t.card),
    ("pane_head", |t| t.pane_head),
    ("foot", |t| t.foot),
    ("face", |t| t.face),
];

pub struct SurfacesPart;

impl Part for SurfacesPart {
    fn id(&self) -> &'static str {
        "surfaces"
    }

    fn title(&self) -> &'static str {
        "Surfaces"
    }

    fn kind(&self) -> PartKind {
        PartKind::Card
    }

    fn note(&self) -> &'static str {
        "Every ground of the theme side by side, each with its name in text, muted and faint ink."
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks("None. A ground is not a control."),
            disabled: StateEntry::Lacks("None. A ground is not a control."),
            busy: StateEntry::Lacks("None. A ground is not a control."),
            error: StateEntry::Lacks("None. A ground is not a control."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, _fixture: &mut Fixture) {
        let t = theme::tokens(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            for (name, ground) in GROUNDS {
                let (rect, _) = ui.allocate_exact_size(theme::KIT_SURFACE, Sense::hover());
                let p = ui.painter();
                p.rect(
                    rect,
                    theme::corner(),
                    ground(t),
                    Stroke::new(theme::KIT_STROKE, t.hair),
                    StrokeKind::Inside,
                );
                let font = theme::regular(theme::BODY);
                let inner = rect.shrink2(theme::KIT_SURFACE_PAD);
                let row = inner.height() / 3.0;
                let mut y = inner.top() + row / 2.0;
                let (ink, muted, faint) = if name == "chrome" || name == "foot" {
                    (t.on_chrome, t.on_chrome_muted, t.on_chrome_muted)
                } else {
                    (t.text, t.muted, t.faint)
                };
                for (words, ink) in [(name, ink), ("muted", muted), ("faint", faint)] {
                    p.text(
                        egui::pos2(inner.left(), y),
                        Align2::LEFT_CENTER,
                        words,
                        font.clone(),
                        ink,
                    );
                    y += row;
                }
            }
        });
    }
}
