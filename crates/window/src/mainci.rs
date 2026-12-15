use crate::logrow::LogRow;
use crate::myprs::{null_default, Watched};
use eframe::egui::{CursorIcon, OpenUrl, Pos2, Role, Sense, Stroke, Ui, WidgetInfo};
use prw_types::clock;
use prw_ui::theme;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MainCiState {
    Green,
    Red,
    Running,
    None,
    #[default]
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FailingCheck {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub url: String,
    #[serde(deserialize_with = "null_default")]
    pub at: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RunningCheck {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub status: String,
    #[serde(deserialize_with = "null_default")]
    pub url: String,
    #[serde(deserialize_with = "null_default")]
    pub started: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MainCi {
    #[serde(deserialize_with = "null_default")]
    pub state: MainCiState,
    #[serde(deserialize_with = "null_default")]
    pub sha: String,
    #[serde(deserialize_with = "null_default")]
    pub commit: String,
    #[serde(deserialize_with = "null_default")]
    pub failing: Vec<FailingCheck>,
    #[serde(deserialize_with = "null_default")]
    pub going: Vec<RunningCheck>,
    #[serde(deserialize_with = "null_default")]
    pub red_since: String,
    #[serde(deserialize_with = "null_default")]
    pub error: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DotLook {
    Error,
    Red,
    Running,
    Green,
    Grey,
}

pub struct CiDot<'a> {
    repo: &'a Watched,
}

impl<'a> CiDot<'a> {
    pub fn of(repo: &'a Watched) -> Self {
        Self { repo }
    }

    pub fn look(&self) -> DotLook {
        if !self.repo.error.is_empty() {
            return DotLook::Error;
        }
        match self.repo.main_ci.as_ref().map(|ci| ci.state) {
            Some(MainCiState::Red) => DotLook::Red,
            Some(MainCiState::Running) => DotLook::Running,
            Some(MainCiState::Green) => DotLook::Green,
            Some(MainCiState::None | MainCiState::Unknown) | None => DotLook::Grey,
        }
    }

    pub fn url(&self) -> Option<String> {
        let ci = self.repo.main_ci.as_ref()?;
        match self.look() {
            DotLook::Red => ci
                .failing
                .iter()
                .find_map(|check| non_empty(&check.url).map(ToString::to_string))
                .or_else(|| self.commit_checks_url(ci)),
            DotLook::Running => ci
                .going
                .iter()
                .find_map(|check| non_empty(&check.url).map(ToString::to_string))
                .or_else(|| self.commit_checks_url(ci)),
            DotLook::Green => self.commit_checks_url(ci),
            DotLook::Error | DotLook::Grey => None,
        }
    }

    pub fn hover(&self, now: i64) -> String {
        if !self.repo.error.is_empty() {
            return self.repo.error.clone();
        }
        let branch = non_empty(&self.repo.branch).unwrap_or("main");
        let Some(ci) = self.repo.main_ci.as_ref() else {
            return "Not read yet".into();
        };
        match ci.state {
            MainCiState::Red => red_hover(branch, ci, now),
            MainCiState::Running => running_hover(branch, ci),
            MainCiState::Green => match non_empty(&ci.sha) {
                Some(sha) => format!("{branch} passed at {sha}"),
                None => format!("{branch} passed"),
            },
            MainCiState::None => format!("No checks on {branch}"),
            MainCiState::Unknown => {
                non_empty(&ci.error).map_or_else(|| "Not read yet".into(), ToString::to_string)
            }
        }
    }

    pub fn label(&self) -> String {
        format!("Main CI, {}", self.repo.name)
    }

    pub fn paint(&self, ui: &Ui, center: Pos2) {
        let t = theme::tokens(ui.ctx());
        match self.look() {
            DotLook::Error => {
                ui.painter().circle_filled(center, 3.5, t.red);
            }
            DotLook::Red => {
                ui.painter()
                    .circle_filled(center, 6.0, t.red.gamma_multiply(0.24));
                ui.painter().circle_filled(center, 3.5, t.red);
            }
            DotLook::Running => {
                ui.painter().circle_filled(center, 3.5, t.blue);
            }
            DotLook::Green => {
                ui.painter()
                    .circle_filled(center, 3.5, t.green.gamma_multiply(0.75));
            }
            DotLook::Grey => {
                ui.painter()
                    .circle_stroke(center, 3.0, Stroke::new(1.2, t.muted));
            }
        }
    }

    pub fn show(&self, ui: &mut Ui) -> bool {
        let url = self.url();
        let sense = if url.is_some() {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), sense);
        let role = if url.is_some() {
            Role::Button
        } else {
            Role::Label
        };
        let label = self.label();
        response.widget_info(|| WidgetInfo::labeled(role, true, label.clone()));
        self.paint(ui, rect.center());
        let response = if url.is_some() {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        };
        let response = response.on_hover_text(self.hover(clock::now()));
        if let Some(target) = url.filter(|_| response.clicked()) {
            ui.ctx().open_url(OpenUrl::new_tab(target));
            return true;
        }
        false
    }

    fn commit_checks_url(&self, ci: &MainCi) -> Option<String> {
        let commit = non_empty(&ci.commit)?;
        let slug = non_empty(&self.repo.repo)?;
        let host = non_empty(&self.repo.host).unwrap_or("github.com");
        Some(format!("https://{host}/{slug}/commit/{commit}/checks"))
    }
}

fn non_empty(text: &str) -> Option<&str> {
    let trimmed = text.trim();
    (!trimmed.is_empty()).then_some(trimmed)
}

fn join_names<'a>(names: impl Iterator<Item = &'a str>) -> String {
    names.filter_map(non_empty).collect::<Vec<_>>().join(", ")
}

fn red_hover(branch: &str, ci: &MainCi, now: i64) -> String {
    let names = join_names(ci.failing.iter().map(|check| check.name.as_str()));
    let since = non_empty(&ci.red_since)
        .map(|at| clock::parse(at).map_or_else(|| at.to_string(), |secs| LogRow::ago(secs, now)));
    match (names.is_empty(), since) {
        (false, Some(when)) => format!("{branch} failed: {names} · since {when}"),
        (false, None) => format!("{branch} failed: {names}"),
        (true, Some(when)) => format!("{branch} failed · since {when}"),
        (true, None) => format!("{branch} failed"),
    }
}

fn running_hover(branch: &str, ci: &MainCi) -> String {
    let names = join_names(ci.going.iter().map(|check| check.name.as_str()));
    if names.is_empty() {
        format!("{branch} checks running")
    } else {
        format!("{branch} running: {names}")
    }
}
