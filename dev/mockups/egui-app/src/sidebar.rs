// The sidebar: what the icon bar picked. Repos with their switches and counts, or one of the plain lists.
use crate::data;
use crate::fonts;
use crate::icons::Icon;
use crate::state::{SidebarView, State};
use crate::theme::{self, Tone};
use crate::widgets;
use eframe::egui::{
    self, Align2, Margin, Pos2, Rect, RichText, Sense, Ui, UiBuilder, Vec2, WidgetInfo,
};

pub fn ui(ui: &mut Ui, state: &mut State) {
    egui::Frame::new()
        .inner_margin(Margin::symmetric(6, 6))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            match state.sidebar {
                SidebarView::Repos => repos(ui, state),
                SidebarView::MyPrs => lines(ui, &data::MY_PRS),
                SidebarView::MyTickets => lines(ui, &data::MY_TICKETS),
                SidebarView::Activity => lines(ui, &data::LOGS[..4]),
                SidebarView::Errors => lines(ui, &data::ERRORS),
            }
        });
}

fn repos(ui: &mut Ui, state: &mut State) {
    ui.horizontal(|ui| {
        ui.set_height(theme::HEAD_ROW);
        ui.add_space(8.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(4.0);
            widgets::switch(ui, &mut state.auto_review, "Auto review, all repos");
            ui.label(RichText::new("Auto review").color(theme::MUTED).size(11.5));
        });
    });
    // All repos
    let picked = state.repo_filter.is_none();
    let total: u32 = data::REPOS.iter().map(|r| r.count).sum();
    let (rect, response) = item(ui, "All repos", picked);
    Icon::Repos.paint(
        ui,
        Rect::from_center_size(
            Pos2::new(rect.left() + 16.0, rect.center().y),
            Vec2::splat(14.0),
        ),
        if picked { theme::GREEN } else { theme::MUTED },
    );
    count(ui, rect, total);
    if response.clicked() {
        state.repo_filter = None;
    }
    for (i, repo) in data::REPOS.iter().enumerate() {
        let (rect, response) = item(ui, repo.name, state.repo_filter == Some(i));
        widgets::dot(
            ui,
            Pos2::new(rect.left() + 16.0, rect.center().y),
            if repo.dot == Tone::Green {
                theme::GREEN
            } else {
                theme::RED
            },
        );
        if repo.count > 0 {
            count(ui, rect, repo.count);
        }
        let switch_rect = Rect::from_center_size(
            Pos2::new(rect.right() - 22.0, rect.center().y),
            egui::vec2(28.0, 16.0),
        );
        let mut on = state.repo_auto[i];
        ui.scope_builder(UiBuilder::new().max_rect(switch_rect), |ui| {
            widgets::switch(ui, &mut on, &format!("Auto review, {}", repo.name));
        });
        state.repo_auto[i] = on;
        if response.clicked() {
            state.repo_filter = Some(i);
        }
    }
}

/// A 22 px item of the list, lit when picked. Its name starts after the icon's room.
fn item(ui: &mut Ui, name: &str, picked: bool) -> (Rect, egui::Response) {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::ROW), Sense::click());
    response.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, picked, name));
    if picked {
        ui.painter()
            .rect_filled(rect, theme::corner(), theme::SELECTED);
    } else if response.hovered() {
        ui.painter()
            .rect_filled(rect, theme::corner(), theme::HOVER);
    }
    let font = if picked {
        fonts::semibold(theme::BODY)
    } else {
        fonts::regular(theme::BODY)
    };
    ui.painter().text(
        Pos2::new(rect.left() + 30.0, rect.center().y),
        Align2::LEFT_CENTER,
        name,
        font,
        theme::TEXT,
    );
    (rect, response)
}

/// The count box, left of the switch
fn count(ui: &Ui, rect: Rect, n: u32) {
    let box_rect = Rect::from_center_size(
        Pos2::new(rect.right() - 54.0, rect.center().y),
        egui::vec2(18.0, 16.0),
    );
    widgets::badge(ui, box_rect, &n.to_string(), Tone::Amber);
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
