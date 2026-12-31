use crate::addrepo::AddRepo;
use crate::chatstate::ChatUse;
use crate::mainci::CiDot;
use crate::myprs::Watched;
use crate::pending::{Control, Intent, Pending};
use crate::prw::CardAction;
use crate::rowactions::Show;
use crate::state::State;
use eframe::egui::{
    self, Frame, Label, Margin, Pos2, Rect, RichText, Sense, Ui, UiBuilder, Vec2, WidgetInfo,
};
use prw_ui::chatbutton::ChatButton;
use prw_ui::icons::Icon;
use prw_ui::parts;
use prw_ui::splitrow::SplitRow;
use prw_ui::theme;
use prw_ui::widgets;

const ICON_CENTER: f32 = 16.0;

pub struct Sidebar<'a> {
    pub state: &'a mut State,
}

struct RepoOutcome {
    chatted: bool,
    flipped: Option<bool>,
    selected: bool,
}

impl Sidebar<'_> {
    pub fn ui(&mut self, ui: &mut Ui) {
        egui::Frame::new()
            .inner_margin(Margin::same(theme::SMALL_MARGIN))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                self.repos(ui);
            });
    }

    fn repos(&mut self, ui: &mut Ui) {
        let master_on = self.header(ui);
        self.all_repos(ui);
        let none_yet = self
            .state
            .my_prs
            .as_ref()
            .is_some_and(|read| read.watched.is_empty());
        if none_yet {
            Self::say_no_repo(ui);
        }
        let State {
            my_prs,
            repo_filter,
            repo_switch,
            pending,
            show,
            ..
        } = &mut *self.state;
        let watched = my_prs
            .as_ref()
            .map_or(&[][..], |read| read.watched.as_slice());
        for repo in watched {
            let picked = repo_filter.as_deref() == Some(repo.name.as_str());
            let outcome = Self::repo_row(ui, repo, picked, master_on, pending);
            if outcome.chatted {
                *show = Some(Show::Chat(ChatUse::repo(&repo.name)));
            }
            if let Some(on) = outcome.flipped {
                *repo_switch = Some(CardAction::RepoAutoReview {
                    repo: repo.repo.clone(),
                    on,
                });
            } else if outcome.selected {
                *repo_filter = Some(repo.name.clone());
            }
        }
    }

    fn say_no_repo(ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        ui.horizontal(|ui| {
            ui.add_space(theme::SIDEBAR_INDENT);
            ui.add(
                Label::new(RichText::new("No repos yet. Press + to add one.").color(t.muted))
                    .wrap(),
            );
        });
    }

    fn header(&mut self, ui: &mut Ui) -> bool {
        let t = theme::tokens(ui.ctx());
        let mut master_on = match self.state.pending.intent(&Control::AutoReview, "") {
            Some(Intent::On(on)) => on,
            _ => self
                .state
                .my_prs
                .as_ref()
                .is_none_or(|read| read.auto_review),
        };
        let master_waits = self.state.pending.waits(&Control::AutoReview, "");
        Frame::new()
            .inner_margin(Margin {
                left: theme::TIGHT_MARGIN,
                right: theme::PAD_MARGIN,
                top: theme::NO_MARGIN,
                bottom: theme::NO_MARGIN,
            })
            .show(ui, |ui| {
                let label_w =
                    parts::text_width(ui.ctx(), "Auto review", theme::regular(theme::MAP_SMALL));
                let right_w = SplitRow::sum_w(ui, &[label_w, SplitRow::switch_w()]);
                SplitRow::single(right_w).min_height(theme::HEAD_ROW).show(
                    ui,
                    |ui| {
                        if widgets::icon_button(ui, Icon::Plus, "Add repo", false).clicked() {
                            self.state.add_repo.get_or_insert_with(AddRepo::new);
                        }
                    },
                    |ui| {
                        ui.label(
                            RichText::new("Auto review")
                                .color(t.muted)
                                .size(theme::MAP_SMALL),
                        );
                        let flipped = widgets::pending(ui, master_waits, |ui| {
                            widgets::switch(ui, &mut master_on, "Auto review, all repos")
                        })
                        .changed();
                        if flipped {
                            self.state.repo_switch = Some(CardAction::AutoReview { on: master_on });
                        }
                    },
                );
            });
        master_on
    }

    fn all_repos(&mut self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let picked = self.state.repo_filter.is_none();
        let (rect, response) = Self::item(ui, "All repos", picked, theme::NO_GAP);
        Icon::Repos.paint(
            ui,
            Rect::from_center_size(
                Pos2::new(rect.left() + ICON_CENTER, rect.center().y),
                Vec2::splat(14.0),
            ),
            if picked { t.green } else { t.muted },
        );
        if response.clicked() {
            self.state.repo_filter = None;
        }
    }

    fn repo_row(
        ui: &mut Ui,
        repo: &Watched,
        picked: bool,
        master_on: bool,
        pending: &Pending,
    ) -> RepoOutcome {
        let t = theme::tokens(ui.ctx());
        let keep = 36.0 + theme::WIDE_GAP + theme::ICON_BUTTON.x;
        let (rect, response) = Self::item(ui, &repo.name, picked, keep);
        let dot_rect = Rect::from_center_size(
            Pos2::new(rect.left() + ICON_CENTER, rect.center().y),
            theme::SIDEBAR_DOT_BOX,
        );
        let dot_clicked = CiDot::of(repo).show(&mut Self::over(ui, dot_rect));
        let switch_rect = Rect::from_center_size(
            Pos2::new(rect.right() - 22.0, rect.center().y),
            egui::vec2(28.0, 16.0),
        );
        let chat_rect = Rect::from_center_size(
            Pos2::new(
                switch_rect.left() - theme::WIDE_GAP - theme::ICON_BUTTON.x / 2.0,
                rect.center().y,
            ),
            theme::ICON_BUTTON,
        );
        let chat = ChatButton {
            about: &repo.name,
            words: false,
            unread: false,
        };
        let chatted = chat.show(&mut Self::over(ui, chat_rect)).clicked();
        let flipped = Self::repo_switch(ui, switch_rect, repo, master_on, pending);
        let selected = response.clicked() && !chatted && !dot_clicked;
        if !repo.error.is_empty() {
            widgets::tooltip(response, &repo.error);
        }
        if let Some(why) = pending.reason(&Control::RepoAutoReview, &repo.repo) {
            let room = ui.available_width() - theme::SIDEBAR_INDENT - theme::PAD;
            let galley = widgets::truncated(ui, why, theme::regular(theme::BODY), t.red, room);
            ui.horizontal(|ui| {
                ui.add_space(theme::SIDEBAR_INDENT);
                let label = ui.label(galley);
                widgets::tooltip(label, why);
            });
        }
        RepoOutcome {
            chatted,
            flipped,
            selected,
        }
    }

    fn repo_switch(
        ui: &mut Ui,
        switch_rect: Rect,
        repo: &Watched,
        master_on: bool,
        pending: &Pending,
    ) -> Option<bool> {
        let mut on = match pending.intent(&Control::RepoAutoReview, &repo.repo) {
            Some(Intent::On(on)) => on,
            _ => repo.auto_review,
        };
        let waits = pending.waits(&Control::RepoAutoReview, &repo.repo);
        let flipped = Self::over(ui, switch_rect)
            .add_enabled_ui(master_on, |ui| {
                let switch = widgets::pending(ui, waits, |ui| {
                    widgets::switch(ui, &mut on, &format!("Auto review, {}", repo.name))
                });
                let flipped = switch.changed();
                if !master_on {
                    widgets::disabled_tooltip(switch, "Auto review is off for every repo");
                }
                flipped
            })
            .inner;
        flipped.then_some(on)
    }

    fn over(ui: &mut Ui, rect: Rect) -> Ui {
        ui.new_child(UiBuilder::new().max_rect(rect))
    }

    fn item(ui: &mut Ui, name: &str, picked: bool, keep: f32) -> (Rect, egui::Response) {
        let t = theme::tokens(ui.ctx());
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::ROW), Sense::click());
        response.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, picked, name));
        if picked {
            ui.painter()
                .add(prw_ui::widgets::picked_shape_in(ui, rect, theme::corner()));
        } else if response.hovered() {
            ui.painter().rect_filled(rect, theme::corner(), t.hover);
        }
        let font = if picked {
            theme::semibold(theme::BODY)
        } else {
            theme::regular(theme::BODY)
        };
        let room = (rect.width() - theme::SIDEBAR_INDENT - theme::PAD - keep).max(0.0);
        let galley = widgets::truncated(ui, name, font, t.text, room);
        let cut = galley.elided;
        let at = Pos2::new(
            rect.left() + theme::SIDEBAR_INDENT,
            rect.center().y - galley.size().y / 2.0,
        );
        ui.painter().galley(at, galley, t.text);
        let response = if cut {
            widgets::tooltip(response, name)
        } else {
            response
        };
        (rect, response)
    }
}
