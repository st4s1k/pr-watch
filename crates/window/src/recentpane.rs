use crate::logrow::LogRow;
use crate::pager::Pager;
use crate::panehead::PaneHead;
use crate::recent::{RecentItem, RecentItemUi, RecentKind, RecentKindUi, RecentState};
use eframe::egui::{self, Frame, Margin, ScrollArea, Ui};
use prw_types::clock;
use prw_ui::theme;
use prw_ui::weburl::WebUrl;
use std::borrow::Cow;

const NOTHING_YET: &str = "Nothing yet. What happens on the PRs you watch shows here.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecentGo {
    Page(usize),
    Update,
}

pub struct RecentPane<'a> {
    pub state: &'a RecentState,
}

impl RecentPane<'_> {
    pub fn ui(&self, ui: &mut Ui) -> Option<RecentGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        Frame::new()
            .fill(t.bg)
            .inner_margin(Margin::same(theme::PANE_PAD))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = theme::NO_GAP;
                if let Some(why) = self.state.failed() {
                    PaneHead::line(ui, &format!("Recent did not answer: {why}"), t.amber);
                }
                if let Some(answer) = self.state.answer().filter(|answer| answer.pages > 1) {
                    egui::Panel::bottom("recent_pager")
                        .exact_size(theme::ROW + theme::ROW_GAP)
                        .frame(Frame::new().fill(t.bg))
                        .show_separator_line(false)
                        .show(ui, |ui| {
                            if let Some(page) = Pager::show(ui, answer.page, answer.pages) {
                                go = Some(RecentGo::Page(page));
                            }
                        });
                }
                let now = clock::now();
                ScrollArea::vertical()
                    .id_salt("recent_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = theme::NO_GAP;
                        let Some(answer) = self.state.answer() else {
                            if self.state.failed().is_none() {
                                PaneHead::line(ui, "Reading Recent\u{2026}", t.muted);
                            }
                            return;
                        };
                        if answer.items.is_empty() {
                            PaneHead::line(ui, NOTHING_YET, t.muted);
                        }
                        for item in &answer.items {
                            if let Some(press) = Self::line(ui, item, now) {
                                go = Some(press);
                            }
                        }
                    });
            });
        go
    }

    fn line(ui: &mut Ui, item: &RecentItem, now: i64) -> Option<RecentGo> {
        let kind = item.kind();
        let url = item.url.as_deref().filter(|url| !url.is_empty());
        let update = kind == RecentKind::Update && url.is_none();
        let when = item.when(now);
        let shown = LogRow {
            icon: kind.icon(),
            tone: kind.tone(),
            what: Cow::Borrowed(&item.what),
            when,
            full: item.full.as_deref().unwrap_or(""),
            link: url.is_some() || update,
            leaves: url.is_some(),
        }
        .show(ui);
        if !shown.clicked() {
            return None;
        }
        match url {
            Some(url) => {
                WebUrl::open(ui.ctx(), url);
                None
            }
            None => update.then_some(RecentGo::Update),
        }
    }
}
