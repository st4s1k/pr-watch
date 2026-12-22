use super::fault::{Fault, Found, Known};
use super::view::{Face, Fill, View, WIDTHS};
use crate::common::windowed::{dress, save_window};
use prw_ui::themes::{Mode, Scheme};
use std::path::Path;

const THEME_WIDTH: u16 = 1100;
const THEMES: [&str; 2] = ["springnight", "spring"];

pub struct Group {
    pub name: &'static str,
    pub views: Vec<View>,
    pub known: &'static [Known],
}

impl Group {
    pub fn check(&self, fill: Fill) {
        let filled = |view: &&View| view.fills.contains(&fill);
        let views: Vec<&View> = self.views.iter().filter(filled).collect();
        assert!(
            !views.is_empty(),
            "no {} view has the state {fill:?}, so this test checks nothing",
            self.name
        );
        let found: Vec<Found> = views.iter().flat_map(|view| view.found(fill)).collect();
        let known = self.known.iter().filter(|row| row.place.fill == fill);
        if let Err(said) = Known::compare(known, &found) {
            panic!("the {} views:\n{said}", self.name);
        }
    }

    pub fn draw(&self, folder: &Path, wanted: &Wanted) -> Vec<String> {
        let mut panicked = Vec::new();
        for view in &self.views {
            for fill in view.fills {
                let pictures = |width: u16| self.pictures(view, *fill, width, wanted);
                if WIDTHS.into_iter().all(|width| pictures(width).is_empty()) {
                    continue;
                }
                let drawn = view.at_each_width(*fill, Face::Machine, |window, width| {
                    for Picture { name, scheme } in pictures(width) {
                        let mode = if scheme.dark { Mode::Dark } else { Mode::Light };
                        dress(window, mode, scheme.id);
                        save_window(window, &folder.join(name));
                    }
                });
                for (width, stood) in drawn {
                    if let Err(Fault::Panicked { why }) = stood {
                        panicked.push(format!("{} {fill:?} {width}: {why}", view.name));
                    }
                }
            }
        }
        panicked
    }

    fn pictures(&self, view: &View, fill: Fill, width: u16, wanted: &Wanted) -> Vec<Picture> {
        if wanted.every_theme && !(fill == Fill::Full && width == THEME_WIDTH) {
            return Vec::new();
        }
        let named = Scheme::ALL.iter().map(|scheme| Picture {
            name: format!(
                "{}/{}-{}-{width}-{}.png",
                self.name,
                view.name,
                fill.word(),
                scheme.id
            ),
            scheme,
        });
        named.filter(|picture| wanted.holds(picture)).collect()
    }
}

struct Picture {
    name: String,
    scheme: &'static Scheme,
}

pub struct Wanted {
    part: String,
    every_theme: bool,
}

impl Wanted {
    pub fn asked() -> Wanted {
        Wanted {
            part: std::env::var("PRW_VIEWS").unwrap_or_default(),
            every_theme: std::env::var("PRW_THEMES").is_ok_and(|themes| themes == "all"),
        }
    }

    fn holds(&self, picture: &Picture) -> bool {
        let id = picture.scheme.id;
        let themed = self.every_theme || THEMES.contains(&id);
        themed && picture.name.contains(&self.part)
    }
}
