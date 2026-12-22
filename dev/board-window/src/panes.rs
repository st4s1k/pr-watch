use crate::cards::TOP;
use crate::jobs::Jobs;
use crate::jobset;
use crate::lane::Lanes;
use crate::notes;
use crate::pin;
use crate::runners;
use crate::settings;
use crate::side::Side;
use crate::sources::Sources;
use crate::topicscard::TopicsCard;
use crate::usage::UsageCard;
use crate::Board;
use eframe::egui::{self, Ui};
use prw_ui::theme;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum ActivityTab {
    #[default]
    Runners,
    Jobs,
    Sessions,
    Released,
}

impl ActivityTab {
    pub const ALL: [ActivityTab; 4] = [
        ActivityTab::Runners,
        ActivityTab::Jobs,
        ActivityTab::Sessions,
        ActivityTab::Released,
    ];

    pub fn title(self) -> &'static str {
        match self {
            ActivityTab::Runners => "Runners",
            ActivityTab::Jobs => "Jobs",
            ActivityTab::Sessions => "Sessions",
            ActivityTab::Released => "Released",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum SettingsTab {
    #[default]
    Sources,
    Runners,
    BySize,
    Jobs,
}

impl SettingsTab {
    pub const ALL: [SettingsTab; 4] = [
        SettingsTab::Sources,
        SettingsTab::Runners,
        SettingsTab::BySize,
        SettingsTab::Jobs,
    ];

    pub fn title(self) -> &'static str {
        match self {
            SettingsTab::Sources => "Sources",
            SettingsTab::Runners => "Runners",
            SettingsTab::BySize => "By size",
            SettingsTab::Jobs => "Jobs",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum DevCard {
    BuildUsage,
    BuildActivity,
    BuildAlerts,
    Lanes,
    Topics,
    BuildSettings,
}

impl DevCard {
    pub const ALL: [DevCard; 6] = [
        DevCard::BuildUsage,
        DevCard::BuildActivity,
        DevCard::BuildAlerts,
        DevCard::Lanes,
        DevCard::Topics,
        DevCard::BuildSettings,
    ];

    pub fn title(self) -> &'static str {
        match self {
            DevCard::BuildUsage => "Build usage",
            DevCard::BuildActivity => "Build activity",
            DevCard::BuildAlerts => "Build alerts",
            DevCard::Lanes => "Lanes",
            DevCard::Topics => "Topics",
            DevCard::BuildSettings => "Build settings",
        }
    }

    pub fn draw(self, ui: &mut Ui, board: &mut Board) {
        egui::ScrollArea::vertical()
            .id_salt(("dev_card", self))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(theme::PAD_MARGIN, TOP))
                    .show(ui, |ui| {
                        let inner_w = ui.available_width();
                        ui.set_width(inner_w);
                        ui.set_max_width(inner_w);
                        ui.spacing_mut().item_spacing.y = theme::SMALL_GAP;
                        match self {
                            DevCard::BuildUsage => UsageCard::body(ui, board),
                            DevCard::BuildActivity => activity_body(ui, board),
                            DevCard::BuildAlerts => notes::alerts_body(ui, board),
                            DevCard::Lanes => Lanes::body(ui, board),
                            DevCard::Topics => TopicsCard::pane_body(ui, board),
                            DevCard::BuildSettings => build_settings_body(ui, board),
                        }
                    });
                pin::pinned(ui, board);
            });
    }
}

fn tab_strip<T: Copy + PartialEq>(
    ui: &mut Ui,
    all: &[T],
    title: fn(T) -> &'static str,
    picked: &mut T,
) -> bool {
    let t = theme::tokens(ui.ctx());
    let was = *picked;
    let full_x = ui.available_rect_before_wrap().x_range();
    let bar = ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = theme::NO_GAP;
        let mut active_rect = None;
        for &tab in all {
            let active = *picked == tab;
            let font = if active {
                theme::semibold(theme::BODY)
            } else {
                theme::regular(theme::BODY)
            };
            let galley =
                ui.painter()
                    .layout_no_wrap(title(tab).to_string(), font, theme::INHERITED);
            let size = egui::vec2(
                galley.size().x + theme::PAD + theme::PAD,
                theme::CONTROL_HIGH + theme::TIGHT_GAP,
            );
            let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::accesskit::Role::Tab, true, active, title(tab))
            });
            let colour = if active || response.hovered() {
                t.text
            } else {
                t.muted
            };
            let text_pos = egui::pos2(
                rect.left() + theme::PAD,
                rect.center().y - galley.size().y / 2.0,
            );
            ui.painter().galley(text_pos, galley, colour);
            if response.clicked() {
                *picked = tab;
            }
            if *picked == tab {
                active_rect = Some(rect);
            }
        }
        active_rect
    });
    let y = bar.response.rect.bottom();
    ui.painter()
        .hline(full_x, y, egui::Stroke::new(theme::TAB_EDGE, t.hair));
    if let Some(rect) = bar.inner {
        ui.painter().hline(
            rect.x_range(),
            y,
            egui::Stroke::new(theme::TIGHT_GAP, t.blue),
        );
    }
    ui.add_space(theme::SMALL_GAP);
    *picked != was
}

fn activity_body(ui: &mut Ui, board: &mut Board) {
    if tab_strip(
        ui,
        &ActivityTab::ALL,
        ActivityTab::title,
        &mut board.activity_tab,
    ) {
        board.opened = None;
    }
    match board.activity_tab {
        ActivityTab::Runners => runners::body(ui, board),
        ActivityTab::Jobs => Jobs::body(ui, board),
        ActivityTab::Sessions => Side::sessions_body(ui, board),
        ActivityTab::Released => Side::released_body(ui, board),
    }
}

fn build_settings_body(ui: &mut Ui, board: &mut Board) {
    tab_strip(
        ui,
        &SettingsTab::ALL,
        SettingsTab::title,
        &mut board.settings_tab,
    );
    match board.settings_tab {
        SettingsTab::Sources => Sources::body(ui, board),
        SettingsTab::Runners => settings::runners_body(ui, board),
        SettingsTab::BySize => settings::by_size_body(ui, board),
        SettingsTab::Jobs => jobset::settings(ui, board),
    }
}
