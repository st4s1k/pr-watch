use crate::controls::Controls;
use crate::links::Links;
use crate::queue::pictures;
use crate::Board;
use eframe::egui::{self, Ui};
use prw_ui::icons::Icon;
use prw_ui::splitrow::SplitRow;
use std::path::{Path, PathBuf};

pub const LABEL: &str = "Discuss";
pub const OPEN_PICTURE: &str = "Open picture";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Discuss {
    pub id: String,
    pub title: String,
    pub picture: Option<String>,
}

impl Discuss {
    pub fn new(id: impl Into<String>, title: impl Into<String>, picture: Option<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            picture,
        }
    }

    pub fn prefill(&self) -> String {
        let head = if self.id.is_empty() {
            format!("Discuss {}", self.title)
        } else {
            format!("Discuss {} \u{2014} {}", self.id, self.title)
        };
        match self.picture.as_deref().filter(|p| !p.is_empty()) {
            Some(path) => format!("{head}\nMockup: {path}"),
            None => head,
        }
    }

    pub fn chip_name(&self) -> &str {
        if self.id.is_empty() {
            &self.title
        } else {
            &self.id
        }
    }

    pub fn picture_path(&self, home: &Path) -> Option<PathBuf> {
        let written = self.picture.as_deref().filter(|p| !p.is_empty())?;
        let full = pictures::placed(written, home);
        full.is_file().then_some(full)
    }

    pub fn picture_url(written: &str, home: &Path) -> Option<String> {
        let full = pictures::placed(written, home);
        Links::file(&full.to_string_lossy())
    }

    fn open_picture(ui: &mut Ui, b: &mut Board, title: &str, url: &str) {
        if Controls::row_action(ui, b, Icon::External, OPEN_PICTURE, title, vec![]) {
            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
        }
    }

    fn discuss_button(ui: &mut Ui, b: &mut Board, discuss: &Discuss) {
        if Controls::row_action(ui, b, Icon::DevChat, LABEL, &discuss.title, vec![]) {
            b.ask_discuss(discuss.clone());
        }
    }

    pub fn buttons_w(ui: &Ui, has_pic: bool) -> f32 {
        if has_pic {
            SplitRow::sum_w(
                ui,
                &[
                    Controls::row_button_w(ui, OPEN_PICTURE),
                    Controls::row_button_w(ui, LABEL),
                ],
            )
        } else {
            Controls::row_button_w(ui, LABEL)
        }
    }

    pub fn buttons(ui: &mut Ui, b: &mut Board, discuss: &Discuss, picture_url: Option<&str>) {
        if let Some(url) = picture_url {
            Self::open_picture(ui, b, &discuss.title, url);
        }
        Self::discuss_button(ui, b, discuss);
    }
}
