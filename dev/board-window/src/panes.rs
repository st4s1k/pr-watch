use crate::cards::{SIDE, TOP};
use crate::confirm;
use crate::digscard::DigsCard;
use crate::jobs::Jobs;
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

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum DevCard {
    BuildUsage,
    Runners,
    BuildSettings,
    Jobs,
    Sources,
    BuildNotifications,
    BuildErrors,
    BuildSessions,
    Released,
    Lanes,
    Topics,
    Digs,
}

impl DevCard {
    pub const ALL: [DevCard; 12] = [
        DevCard::BuildUsage,
        DevCard::Runners,
        DevCard::BuildSettings,
        DevCard::Jobs,
        DevCard::Sources,
        DevCard::BuildNotifications,
        DevCard::BuildErrors,
        DevCard::BuildSessions,
        DevCard::Released,
        DevCard::Lanes,
        DevCard::Topics,
        DevCard::Digs,
    ];

    pub fn title(self) -> &'static str {
        match self {
            DevCard::BuildUsage => "Build usage",
            DevCard::Runners => "Runners",
            DevCard::BuildSettings => "Build settings",
            DevCard::Jobs => "Jobs",
            DevCard::Sources => "Sources",
            DevCard::BuildNotifications => "Build notifications",
            DevCard::BuildErrors => "Build errors",
            DevCard::BuildSessions => "Build sessions",
            DevCard::Released => "Released",
            DevCard::Lanes => "Lanes",
            DevCard::Topics => "Topics",
            DevCard::Digs => "Digs",
        }
    }

    pub fn draw(self, ui: &mut Ui, board: &mut Board) {
        egui::ScrollArea::vertical()
            .id_salt(("dev_card", self))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(SIDE, TOP))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = crate::theme::SMALL_GAP;
                        match self {
                            DevCard::BuildUsage => UsageCard::body(ui, board),
                            DevCard::Runners => runners::body(ui, board),
                            DevCard::BuildSettings => settings::settings(ui, board),
                            DevCard::Jobs => Jobs::body(ui, board),
                            DevCard::Sources => Sources::body(ui, board),
                            DevCard::BuildNotifications => notes::notifications_body(ui, board),
                            DevCard::BuildErrors => notes::errors_body(ui, board),
                            DevCard::BuildSessions => Side::sessions_body(ui, board),
                            DevCard::Released => Side::released_body(ui, board),
                            DevCard::Lanes => Lanes::body(ui, board),
                            DevCard::Topics => TopicsCard::body(ui, board),
                            DevCard::Digs => DigsCard::body(ui, board),
                        }
                    });
                pin::pinned(ui, board);
            });
        confirm::show(ui, board);
    }
}
