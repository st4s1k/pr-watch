use crate::detail::pick_text;
use crate::mainview::MainView;
use crate::myprs::Watched;
use eframe::egui::Ui;
use prw_types::PrKey;
use prw_ui::controls;

pub enum PrPlace {
    Mine,
    Reviews,
    Merged { older: bool, pr: UnlistedPr },
    Unlisted(UnlistedPr),
}

enum Stage {
    Reading(String),
    Unlisted(UnlistedPr),
}

pub struct ClickedPr {
    stage: Stage,
    view: MainView,
}

impl ClickedPr {
    pub fn reading(key: String, view: MainView) -> Self {
        ClickedPr {
            stage: Stage::Reading(key),
            view,
        }
    }

    pub fn unlisted(pr: UnlistedPr, view: MainView) -> Self {
        ClickedPr {
            stage: Stage::Unlisted(pr),
            view,
        }
    }

    pub fn is_on(&self, view: MainView) -> bool {
        self.view == view
    }

    pub fn waiting_key(&self) -> Option<&str> {
        match &self.stage {
            Stage::Reading(key) => Some(key),
            Stage::Unlisted(_) => None,
        }
    }

    pub fn unlisted_pr(&self) -> Option<&UnlistedPr> {
        match &self.stage {
            Stage::Reading(_) => None,
            Stage::Unlisted(pr) => Some(pr),
        }
    }
}

pub struct UnlistedPr {
    name: String,
    why: Unlisted,
}

enum Unlisted {
    Gone { url: Option<String> },
    Unread { why: String },
}

impl UnlistedPr {
    pub fn gone(key: &str, watched: &[Watched]) -> Self {
        let (repo, number) = PrKey::parts_of(key);
        let watched = watched.iter().find(|watched| watched.name == repo);
        UnlistedPr {
            name: PrKey::shown_of(key),
            why: Unlisted::Gone {
                url: watched.and_then(|watched| watched.pr_url(number)),
            },
        }
    }

    pub fn unread(key: &str, why: &str) -> Self {
        UnlistedPr {
            name: PrKey::shown_of(key),
            why: Unlisted::Unread { why: why.into() },
        }
    }

    pub fn show(&self, ui: &mut Ui) {
        let name = &self.name;
        match &self.why {
            Unlisted::Gone { url } => {
                pick_text(ui, &format!("{name} is no longer open."));
                if let Some(url) = url {
                    ui.vertical_centered(|ui| {
                        controls::web_link(ui, &format!("{name} \u{2197}"), url);
                    });
                }
            }
            Unlisted::Unread { why } => {
                pick_text(ui, &format!("{name} could not be looked up: {why}"));
            }
        }
    }
}
