use crate::painted::{Draw, Painted};
use crate::picture::{Cell, Picture};
use eframe::egui::{self, RichText, Ui};
use image::RgbaImage;
use prw_ui::kit::{Catalog, Fixture, StateEntry};
use prw_ui::theme;
use prw_window::ticketrow;

const STATUSES: [(&str, &str); 5] = [
    ("new", "To Do"),
    ("prog", "In Progress"),
    ("rev", "In Review"),
    ("block", "Blocked"),
    ("done", "Done"),
];

pub enum Source {
    Kit,
    Drawn(fn(&mut Ui)),
}

pub struct Sheet {
    pub id: &'static str,
    pub source: Source,
}

impl Sheet {
    pub fn all() -> Vec<Sheet> {
        let mut all: Vec<Sheet> = Catalog::toolkit()
            .parts()
            .iter()
            .map(|part| Sheet {
                id: part.id(),
                source: Source::Kit,
            })
            .collect();
        all.push(Sheet {
            id: "status",
            source: Source::Drawn(Self::statuses),
        });
        all
    }

    fn statuses(ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        for (ground, name) in [
            (t.bg, "bg"),
            (t.panel, "panel"),
            (t.selected, "selected"),
            (t.hover, "hover"),
        ] {
            egui::Frame::NONE
                .fill(ground)
                .inner_margin(theme::SMALL_MARGIN)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(name).color(t.faint));
                        for (kind, words) in STATUSES {
                            ui.label(RichText::new(words).color(ticketrow::status_ink(kind, t)));
                        }
                    });
                });
        }
    }

    fn kit(id: &'static str, ui: &mut Ui, catalog: &Catalog, fixture: &mut Fixture) {
        let t = theme::tokens(ui.ctx());
        let Some(part) = catalog.by_id(id) else {
            return;
        };
        for (state, entry) in part.states().entries() {
            if entry == StateEntry::Shown {
                ui.label(RichText::new(state.title()).color(t.faint));
                Catalog::draw_state(part, ui, state, fixture);
                ui.add_space(theme::KIT_GROUP_GAP);
            }
        }
    }

    fn cell(&self, painted: &mut Painted, render: bool) -> Result<Option<RgbaImage>, String> {
        let draw = match self.source {
            Source::Kit => {
                let id = self.id;
                let catalog = Catalog::toolkit();
                let mut fixture = catalog
                    .by_id(id)
                    .map(|part| Fixture::from_settings(&part.settings()))
                    .unwrap_or_default();
                Draw(Box::new(move |ui| {
                    Self::kit(id, ui, &catalog, &mut fixture);
                }))
            }
            Source::Drawn(draw) => Draw(Box::new(draw)),
        };
        painted
            .cell(render, draw)
            .map_err(|err| format!("{} in {}: {err}", self.id, painted.scheme.name))
    }

    pub fn picture(
        &self,
        painters: &mut [Painted],
        render: bool,
    ) -> Result<Option<RgbaImage>, String> {
        let mut cells = Vec::new();
        for painted in painters {
            if let Some(picture) = self.cell(painted, render)? {
                cells.push(Cell {
                    dark: painted.scheme.dark,
                    picture,
                });
            }
        }
        Ok(render.then(|| Picture::of(&cells)))
    }
}
