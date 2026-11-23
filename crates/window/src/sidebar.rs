// The sidebar: what the icon bar picked. Repos with their switches and counts, or one of the plain lists.
use crate::activity::ActivityKind;
use crate::addrepo::AddRepo;
use crate::errors::Filter;
use crate::pane::Pane;
use crate::prw::CardAction;
use crate::state::{SidebarView, State};
use eframe::egui::{self, Margin, Pos2, Rect, RichText, Sense, Ui, UiBuilder, Vec2, WidgetInfo};
use prw_ui::icons::Icon;
use prw_ui::theme;
use prw_ui::widgets;

/// How many of the newest rows of Activity the sidebar lists.
const ACTIVITY_LINES: usize = 8;

/// The sidebar pane, over the window's state
pub struct Sidebar<'a> {
    pub state: &'a mut State,
}

impl Sidebar<'_> {
    /// The sidebar; the pane a click on one of its lines asks to show, when there was one this frame.
    pub fn ui(&mut self, ui: &mut Ui) -> Option<Pane> {
        let mut show = None;
        egui::Frame::new()
            .inner_margin(Margin::symmetric(6, 6))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                match self.state.sidebar {
                    SidebarView::Repos => self.repos(ui),
                    SidebarView::MyPrs => self.my_prs_lines(ui),
                    SidebarView::MyTickets if self.state.jira_signed_in => self.ticket_lines(ui),
                    SidebarView::MyTickets => self.repos(ui),
                    SidebarView::Activity => show = self.activity_lines(ui),
                    SidebarView::Errors => show = self.error_lines(ui),
                }
            });
        show
    }

    fn repos(&mut self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        ui.horizontal(|ui| {
            ui.set_height(theme::HEAD_ROW);
            ui.add_space(8.0);
            if widgets::icon_button(ui, Icon::Plus, "Add repo", false).clicked() {
                self.state.add_repo.get_or_insert_with(AddRepo::new);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(4.0);
                widgets::switch(ui, &mut self.state.auto_review, "Auto review, all repos");
                ui.label(RichText::new("Auto review").color(t.muted).size(11.5));
            });
        });
        // All repos
        let picked = self.state.repo_filter.is_none();
        let (rect, response) = Self::item(ui, "All repos", picked);
        Icon::Repos.paint(
            ui,
            Rect::from_center_size(
                Pos2::new(rect.left() + 16.0, rect.center().y),
                Vec2::splat(14.0),
            ),
            if picked { t.green } else { t.muted },
        );
        if response.clicked() {
            self.state.repo_filter = None;
        }
        // The repos `prw` watches, as its last My PRs read lists them
        let watched = self
            .state
            .my_prs
            .as_ref()
            .map(|read| read.watched.clone())
            .unwrap_or_default();
        for repo in &watched {
            let (rect, response) = Self::item(
                ui,
                &repo.name,
                self.state.repo_filter.as_deref() == Some(repo.name.as_str()),
            );
            let dot = match (repo.error.is_empty(), repo.waiting) {
                (false, _) => t.red,
                (true, true) => t.amber,
                (true, false) => t.green,
            };
            widgets::dot(ui, Pos2::new(rect.left() + 16.0, rect.center().y), dot);
            let switch_rect = Rect::from_center_size(
                Pos2::new(rect.right() - 22.0, rect.center().y),
                egui::vec2(28.0, 16.0),
            );
            // `prw` keeps the repo's switch: a flip is sent as a press, and the switch shows what the read says
            let mut on = repo.auto_review;
            let flipped = ui
                .scope_builder(UiBuilder::new().max_rect(switch_rect), |ui| {
                    widgets::switch(ui, &mut on, &format!("Auto review, {}", repo.name)).changed()
                })
                .inner;
            if flipped {
                self.state.repo_switch = Some(CardAction::RepoAutoReview {
                    repo: repo.repo.clone(),
                    on,
                });
            } else if response.clicked() {
                self.state.repo_filter = Some(repo.name.clone());
            }
            if !repo.error.is_empty() {
                response.on_hover_text(&repo.error);
            }
        }
    }

    /// A 22 px item of the list, lit when picked. Its name starts after the icon's room.
    fn item(ui: &mut Ui, name: &str, picked: bool) -> (Rect, egui::Response) {
        let t = theme::tokens(ui.ctx());
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::ROW), Sense::click());
        response.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, picked, name));
        if picked {
            ui.painter().rect_filled(rect, theme::corner(), t.selected);
        } else if response.hovered() {
            ui.painter().rect_filled(rect, theme::corner(), t.hover);
        }
        let font = if picked {
            theme::semibold(theme::BODY)
        } else {
            theme::regular(theme::BODY)
        };
        let room = rect.width() - 30.0 - theme::PAD;
        let galley = widgets::truncated(ui, name, font, t.text, room);
        let at = Pos2::new(rect.left() + 30.0, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(at, galley, t.text);
        (rect, response)
    }

    fn lines(ui: &mut Ui, items: &[&str]) {
        for text in items {
            ui.horizontal(|ui| {
                ui.set_height(theme::ROW);
                ui.add_space(8.0);
                ui.add(widgets::selectable(*text));
            });
        }
    }

    /// "KEY title" for each ticket of the last read of My tickets.
    fn ticket_lines(&self, ui: &mut Ui) {
        let Some(answer) = &self.state.tickets.answer else {
            return;
        };
        let lines: Vec<String> = answer
            .lines()
            .into_iter()
            .map(|line| format!("{} {}", line.key, line.title))
            .collect();
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        Self::lines(ui, &lines);
    }

    /// The open errors of the last read, each a line behind a dot in its severity's colour. A click asks for the Errors tab.
    fn error_lines(&self, ui: &mut Ui) -> Option<Pane> {
        let t = theme::tokens(ui.ctx());
        let answer = self.state.errors.answer.as_ref()?;
        let (open, _) = Filter::default().shown(&answer.errors);
        let mut show = None;
        for row in open {
            let (rect, response) = Self::item(ui, &row.message, false);
            let dot = Pos2::new(rect.left() + 16.0, rect.center().y);
            widgets::dot(ui, dot, row.severity().tone().colour(t));
            if response.clicked() {
                show = Some(Pane::Errors);
            }
        }
        show
    }

    /// The newest rows of Activity, whatever page or kind the tab shows, each a line behind its kind's icon. A click asks for
    /// the Activity tab.
    fn activity_lines(&self, ui: &mut Ui) -> Option<Pane> {
        let t = theme::tokens(ui.ctx());
        let answer = self.state.activity.newest.answer.as_ref()?;
        let mut show = None;
        for row in answer.items.iter().take(ACTIVITY_LINES) {
            let (rect, response) = Self::item(ui, &row.text, false);
            let kind = row.kind();
            let at = Pos2::new(rect.left() + 16.0, rect.center().y);
            kind.map_or(Icon::Activity, ActivityKind::icon).paint(
                ui,
                Rect::from_center_size(at, Vec2::splat(theme::ICON)),
                kind.map_or(t.muted, |kind| kind.tone().colour(t)),
            );
            if response.clicked() {
                show = Some(Pane::Activity);
            }
        }
        show
    }

    fn my_prs_lines(&self, ui: &mut Ui) {
        let Some(data) = &self.state.my_prs else {
            return;
        };
        for card in &data.band.cards {
            let line = format!("#{} {}", card.number, card.title);
            ui.horizontal(|ui| {
                ui.set_height(theme::ROW);
                ui.add_space(theme::PAD);
                ui.add(widgets::selectable(line));
            });
        }
    }
}
