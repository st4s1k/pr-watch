use crate::activity::{
    ActivityAnswer, ActivityGo, ActivityKind, ActivityRow, ActivityState, RowGo,
};
use crate::logrow::LogRow;
use crate::pager::Pager;
use crate::panehead::PaneHead;
use eframe::egui::{self, Frame, Margin, RichText, ScrollArea, Ui};
use prw_core::clock;
use prw_ui::controls::{self, Barred};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Tone};
use prw_ui::widgets::{self, FoldNote};
use std::borrow::Cow;

const ALL: &str = "All";

const NOTHING_YET: &str = "Nothing yet. Each review pass, update and settings change shows here.";
const NO_MATCH: &str = "Nothing matches these filters.";

const MODELS_NOTE: &str =
    "Last 7 days. Use in units, tokens weighed as your plan weighs them (Sonnet 0.6 of Opus). \
The shares are of these sessions' use.";

pub struct ActivityPane<'a> {
    pub state: &'a mut ActivityState,
}

impl ActivityPane<'_> {
    pub fn controls(&self, ui: &mut Ui) -> Option<ActivityGo> {
        PaneHead::controls(ui, "Refresh Activity", self.state.is_reading())
            .then_some(ActivityGo::Read)
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Option<ActivityGo> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        Frame::new()
            .fill(t.bg)
            .inner_margin(Margin::same(theme::KIT_MARGIN))
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("activity_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.head(ui);
                        ui.add_space(theme::KIT_SECTION_GAP);
                        self.body(ui, &mut go);
                    });
            });
        go
    }

    fn head(&self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        if let Some(answer) = self.state.answer.as_ref().filter(|a| !a.path.is_empty()) {
            let words = format!(
                "From actions.log, settings.log and the review marks in {}",
                answer.path
            );
            ui.label(RichText::new(words).color(t.muted));
        }
        if let Some(why) = &self.state.failed {
            let words = format!("Activity did not answer: {why}");
            ui.label(RichText::new(words).color(t.amber));
        }
    }

    fn body(&mut self, ui: &mut Ui, go: &mut Option<ActivityGo>) {
        let t = theme::tokens(ui.ctx());
        let state = &mut *self.state;
        let Some(answer) = &state.answer else {
            if state.failed.is_none() {
                ui.label(RichText::new("Reading Activity…").color(t.muted));
            }
            return;
        };
        Self::filters(ui, answer, state, go);
        Self::models(ui, answer, &mut state.models_open);
        let filtered = state.ask.kind.is_some() || state.ask.repo.is_some();
        if answer.items.is_empty() {
            let words = if filtered { NO_MATCH } else { NOTHING_YET };
            ui.add_space(theme::KIT_SECTION_GAP);
            ui.vertical_centered(|ui| ui.label(RichText::new(words).color(t.muted)));
            ui.add_space(theme::KIT_SECTION_GAP);
        }
        let now = clock::now();
        for row in &answer.items {
            if let Some(row_go) = Self::row(ui, row, now) {
                *go = Some(match row_go {
                    RowGo::Open(url) => ActivityGo::Open(url.to_string()),
                    RowGo::Settings => ActivityGo::Settings,
                });
            }
        }
        if let Some(page) = Pager::show(ui, answer.page, answer.pages) {
            *go = Some(ActivityGo::Page(page));
        }
        let all = answer.all();
        let words = format!(
            "{all} {} · newest first",
            if all == 1 { "action" } else { "actions" }
        );
        ui.add_space(theme::ROW_GAP);
        ui.label(RichText::new(words).color(t.muted));
    }

    fn filters(
        ui: &mut Ui,
        answer: &ActivityAnswer,
        state: &ActivityState,
        go: &mut Option<ActivityGo>,
    ) {
        let t = theme::tokens(ui.ctx());
        let chevron = |ui: &Ui, rect: egui::Rect, open: bool| {
            widgets::caret(ui, rect.center(), open);
        };
        let barred = Barred::default();
        let label = |kind: ActivityKind| format!("{} ({})", kind.word(), answer.count(kind));
        ui.horizontal(|ui| {
            ui.label(RichText::new("Kind").color(t.muted));
            let listed = answer.listed(state.ask.kind);
            let kinds: Vec<String> = std::iter::once(ALL.to_string())
                .chain(listed.iter().map(|kind| label(*kind)))
                .collect();
            let shown = state.ask.kind.map_or(ALL.to_string(), label);
            if let Some(picked) =
                controls::dropdown_with(ui, "Kind", &shown, &kinds, &[], None, &barred, chevron)
            {
                let kind = listed.iter().copied().find(|kind| label(*kind) == picked);
                *go = Some(ActivityGo::Kind(kind));
            }
            ui.label(RichText::new("Repo").color(t.muted));
            let repos: Vec<&str> = std::iter::once(ALL)
                .chain(answer.repos.iter().map(String::as_str))
                .collect();
            let shown = state.ask.repo.as_deref().unwrap_or(ALL);
            if let Some(picked) =
                controls::dropdown_with(ui, "Repo", shown, &repos, &[], None, &barred, chevron)
            {
                *go = Some(ActivityGo::Repo((picked != ALL).then_some(picked)));
            }
        });
        ui.add_space(theme::ROW_GAP);
    }

    fn models(ui: &mut Ui, answer: &ActivityAnswer, open: &mut bool) {
        if answer.models.is_empty() {
            return;
        }
        let t = theme::tokens(ui.ctx());
        widgets::fold_header(ui, "Models this week", "", FoldNote::default(), None, open);
        if !*open {
            return;
        }
        for line in &answer.models {
            ui.horizontal_wrapped(|ui| {
                ui.add_space(theme::PAD);
                ui.label(
                    RichText::new(format!("{} · {}", line.label, line.model))
                        .font(theme::semibold(theme::BODY))
                        .color(t.text),
                );
                ui.label(RichText::new(&line.facts).color(t.muted));
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.add_space(theme::PAD);
            ui.label(RichText::new(MODELS_NOTE).color(t.faint));
        });
        ui.add_space(theme::ROW_GAP);
    }

    fn row<'a>(ui: &mut Ui, row: &'a ActivityRow, now: i64) -> Option<RowGo<'a>> {
        crate::profile_fn!();
        let kind = row.kind();
        let when = LogRow::when_ago(&row.at, now);
        let go = row.go();
        let shown = LogRow {
            icon: kind.map_or(Icon::Activity, ActivityKind::icon),
            tone: kind.map_or(Tone::Plain, ActivityKind::tone),
            what: Cow::Borrowed(&row.text),
            when,
            at: &row.at,
            title: &row.detail,
            link: go.is_some(),
        }
        .show(ui);
        shown.clicked().then_some(go).flatten()
    }
}
