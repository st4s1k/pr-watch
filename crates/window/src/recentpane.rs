// The Recent pane, a tab of the strip under the panes: what happened, five a page, newest first. A line is its kind's icon, its
// words (a file's path cut to the file's name, the whole text on hover) and under them "14:41 · 5 min ago" and "· by James
// Okafor". A line with an address opens that PR on GitHub; an update line opens the Update available dialog. The pager shows
// only past one page. It draws what `prw` gave and returns what was pressed.
use crate::logrow::LogRow;
use crate::pager::Pager;
use crate::panehead::PaneHead;
use crate::recent::{RecentItem, RecentKind, RecentState};
use eframe::egui::{OpenUrl, ScrollArea, Ui};
use prw_core::clock;
use prw_ui::theme;
use std::borrow::Cow;

/// What the Recent pane asks of the window in a frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecentGo {
    /// Another page, counted from 1.
    Page(usize),
    /// An update line: the Update available dialog.
    Update,
}

/// The Recent pane over the window's state.
pub struct RecentPane<'a> {
    pub state: &'a RecentState,
}

impl RecentPane<'_> {
    pub fn ui(&self, ui: &mut Ui) -> Option<RecentGo> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        ui.spacing_mut().item_spacing.y = theme::NO_GAP;
        if let Some(why) = &self.state.failed {
            PaneHead::line(ui, &format!("Recent did not answer: {why}"), t.amber);
        }
        let now = clock::now();
        ScrollArea::vertical()
            .id_salt("recent_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = theme::NO_GAP;
                let Some(answer) = &self.state.answer else {
                    if self.state.failed.is_none() {
                        PaneHead::line(ui, "Reading Recent\u{2026}", t.muted);
                    }
                    return;
                };
                if answer.items.is_empty() {
                    PaneHead::line(ui, "Nothing yet", t.muted);
                }
                for item in &answer.items {
                    if let Some(press) = Self::line(ui, item, now) {
                        go = Some(press);
                    }
                }
                if let Some(page) = Pager::show(ui, answer.page, answer.pages) {
                    go = Some(RecentGo::Page(page));
                }
            });
        go
    }

    /// One line; its press when it opens something.
    fn line(ui: &mut Ui, item: &RecentItem, now: i64) -> Option<RecentGo> {
        crate::profile_fn!();
        let kind = item.kind();
        let url = item.url.as_deref().filter(|url| !url.is_empty());
        let update = kind == RecentKind::Update && url.is_none();
        let when = item.when(now);
        let shown = LogRow {
            icon: kind.icon(),
            tone: kind.tone(),
            what: Cow::Borrowed(&item.what),
            when,
            at: &item.at,
            title: item.full.as_deref().unwrap_or(""),
            link: url.is_some() || update,
        }
        .show(ui);
        if !shown.clicked() {
            return None;
        }
        match url {
            Some(url) => {
                ui.ctx().open_url(OpenUrl::new_tab(url));
                None
            }
            None => update.then_some(RecentGo::Update),
        }
    }
}
