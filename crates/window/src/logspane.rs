// The Logs pane: a bar with the log picked (Events or Errors) and its filters, then the log's lines newest first under their
// day, "Show older", and the foot with the file. It draws `LogsState` and returns what was pressed that `prw` or the window
// does; the filters, the "N new" link and the scroll are the pane's own.
use crate::errors::Severity;
use crate::logrow::{self, LogRow};
use crate::logs::{Day, LogFollow, LogLine, LogName, LogsState, SCROLLED_DOWN};
use eframe::egui::{self, Button, Frame, Margin, OpenUrl, RichText, ScrollArea, TextEdit, Ui};
use prw_core::clock;
use prw_ui::controls::{self, Barred};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Tone};
use prw_ui::widgets::{self, FoldNote};
use std::collections::HashSet;

/// The words of a filter's first choice: no filter.
const ALL: &str = "All";

/// What an empty log says, and what a log says when the filters hide every line.
const NO_MATCH: &str = "Nothing matches these filters.";
const NO_EVENTS: &str = "Nothing logged yet. What the watcher sees on GitHub shows here.";
const NO_ERRORS: &str = "No error yet. Each time something fails, it shows here as it happened.";

/// What the Logs pane asks of the window in a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogsGo {
    /// The other log: read at once.
    Pick(LogName),
    /// Show older.
    Older,
    /// Show the file in Finder.
    ShowFile(LogName),
    /// The link to the Errors tab.
    OpenErrors,
}

/// The Logs pane over the window's state. `errors_open` is how many errors are open, as the Errors tab counts them.
pub struct LogsPane<'a> {
    pub state: &'a mut LogsState,
    pub errors_open: usize,
}

impl LogsPane<'_> {
    /// The pane; what a press asked for, when there was one this frame.
    pub fn ui(&mut self, ui: &mut Ui) -> Option<LogsGo> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        Frame::new()
            .fill(t.bg)
            .inner_margin(Margin::symmetric(theme::KIT_MARGIN, theme::TIGHT_GAP as i8))
            .show(ui, |ui| {
                let before = self.state.filter.clone();
                self.bar(ui, &mut go);
                if self.state.filter != before {
                    self.state.to_newest();
                }
                self.says(ui);
                self.foot(ui, &mut go);
                self.list(ui, &mut go);
            });
        go
    }

    /// The log picked and its filters, and the link to the Errors tab at the right.
    fn bar(&mut self, ui: &mut Ui, go: &mut Option<LogsGo>) {
        let t = theme::tokens(ui.ctx());
        let chevron = |ui: &Ui, rect: egui::Rect, open: bool| {
            widgets::caret(ui, rect.center(), open);
        };
        let barred = Barred::default();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Log").color(t.muted));
            let names: Vec<&str> = LogName::ALL.map(LogName::word).to_vec();
            let picked = self.state.picked.word();
            if let Some(chosen) =
                controls::dropdown_with(ui, "Log", picked, &names, &[], None, &barred, chevron)
            {
                if let Some(name) = LogName::ALL.into_iter().find(|n| n.word() == chosen) {
                    if name != self.state.picked {
                        *go = Some(LogsGo::Pick(name));
                    }
                }
            }
            match self.state.picked {
                LogName::Events => self.event_filters(ui, chevron, &barred),
                LogName::Errors => self.error_filters(ui, chevron, &barred),
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let words = match self.errors_open {
                    0 => "Errors · none open".to_string(),
                    open => format!("Errors · {open} open"),
                };
                let hover = "The Errors panel: each error once, how often and when, Acknowledge, and the health check";
                if widgets::link(ui, &words, false).on_hover_text(hover).clicked() {
                    *go = Some(LogsGo::OpenErrors);
                }
            });
        });
    }

    /// Events: Repo, and a few words every line must have.
    fn event_filters(
        &mut self,
        ui: &mut Ui,
        chevron: impl FnOnce(&Ui, egui::Rect, bool) + Copy + 'static,
        barred: &Barred<'_>,
    ) {
        let t = theme::tokens(ui.ctx());
        let repos = Self::names(&self.state.events, |line| line.repo.clone());
        ui.label(RichText::new("Repo").color(t.muted));
        let shown = self.state.filter.repo.as_deref().unwrap_or(ALL);
        if let Some(picked) =
            controls::dropdown_with(ui, "Repo", shown, &repos, &[], None, barred, chevron)
        {
            self.state.filter.repo = (picked != ALL).then_some(picked);
        }
        ui.add(
            TextEdit::singleline(&mut self.state.filter.words)
                .hint_text("Filter: a PR number, a person, a word")
                .desired_width(theme::LOG_FILTER_WIDTH),
        );
    }

    /// Errors: Severity and Source.
    fn error_filters(
        &mut self,
        ui: &mut Ui,
        chevron: impl FnOnce(&Ui, egui::Rect, bool) + Copy + 'static,
        barred: &Barred<'_>,
    ) {
        let t = theme::tokens(ui.ctx());
        ui.label(RichText::new("Severity").color(t.muted));
        let severities: Vec<&str> = std::iter::once(ALL)
            .chain(Severity::ALL.map(Severity::word))
            .collect();
        let shown = self.state.filter.severity.map_or(ALL, Severity::word);
        if let Some(picked) = controls::dropdown_with(
            ui,
            "Severity",
            shown,
            &severities,
            &[],
            None,
            barred,
            chevron,
        ) {
            self.state.filter.severity = Severity::ALL.into_iter().find(|s| s.word() == picked);
        }
        ui.label(RichText::new("Source").color(t.muted));
        let sources = Self::names(&self.state.errors, |line| Some(line.source.clone()));
        let shown = self.state.filter.source.as_deref().unwrap_or(ALL);
        if let Some(picked) =
            controls::dropdown_with(ui, "Source", shown, &sources, &[], None, barred, chevron)
        {
            self.state.filter.source = (picked != ALL).then_some(picked);
        }
    }

    /// "All", then each name that some line of the log has, once, in order.
    fn names(follow: &LogFollow, name: impl Fn(&LogLine) -> Option<String>) -> Vec<String> {
        let mut names: Vec<String> = follow
            .lines
            .iter()
            .filter_map(name)
            .filter(|name| !name.is_empty())
            .collect();
        names.sort();
        names.dedup();
        std::iter::once(ALL.to_string()).chain(names).collect()
    }

    /// Why the last read failed, and the link to the lines that came on top while the view was further down.
    fn says(&mut self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let follow = self.state.follow();
        if let Some(why) = &follow.failed {
            let words = format!("{} did not answer: {why}", self.state.picked.word());
            ui.label(RichText::new(words).color(t.amber));
        }
        let fresh = follow.fresh;
        if fresh > 0 && widgets::link(ui, &format!("{fresh} new"), false).clicked() {
            self.state.to_newest();
        }
    }

    /// The lines, newest first under their day, then Show older and the foot. The view holds still while lines come on
    /// top of it, when it is scrolled down.
    fn list(&mut self, ui: &mut Ui, go: &mut Option<LogsGo>) {
        let name = self.state.picked;
        let mut area = ScrollArea::vertical()
            .id_salt(("logs_scroll", name.key()))
            .auto_shrink([false, false]);
        if let Some(to) = self.state.scroll.to.take() {
            area = area.vertical_scroll_offset(to);
        }
        let output = area.show(ui, |ui| self.lines(ui, go));
        let offset = output.state.clamped_offset().y;
        let scroll = &mut self.state.scroll;
        if std::mem::take(&mut scroll.held) && scroll.height > 0.0 {
            let grew = output.content_size.y - scroll.height;
            if grew > 0.0 {
                scroll.to = Some(offset + grew);
                ui.ctx().request_repaint();
            }
        }
        scroll.height = output.content_size.y;
        scroll.offset = offset;
        if offset < SCROLLED_DOWN {
            self.state.seen();
        }
    }

    fn lines(&mut self, ui: &mut Ui, go: &mut Option<LogsGo>) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let name = self.state.picked;
        let now = clock::now();
        let mut details = std::mem::take(&mut self.state.details);
        let days = self.state.days(now);
        let follow = self.state.follow();
        if days.is_empty() {
            let words = match (follow.is_loaded(), follow.lines.is_empty()) {
                (false, _) if follow.failed.is_some() => "",
                (false, _) => "Reading the log…",
                (true, true) if name == LogName::Events => NO_EVENTS,
                (true, true) => NO_ERRORS,
                (true, false) => NO_MATCH,
            };
            ui.add_space(theme::KIT_SECTION_GAP);
            ui.vertical_centered(|ui| ui.label(RichText::new(words).color(t.muted)));
        }
        for day in &days {
            Self::day(ui, name, day, now, &mut details);
        }
        drop(days);
        self.state.details = details;
        let follow = self.state.follow();
        if follow.older {
            ui.add_space(theme::ROW_GAP);
            let button = ui.add_enabled(!follow.is_reading(), Button::new("Show older"));
            if button.clicked() {
                *go = Some(LogsGo::Older);
            }
        }
    }

    /// One day: its heading, then its lines.
    fn day(ui: &mut Ui, name: LogName, day: &Day<'_>, now: i64, details: &mut HashSet<i64>) {
        let t = theme::tokens(ui.ctx());
        ui.add_space(theme::ROW_GAP);
        ui.horizontal(|ui| {
            ui.add_space(theme::PAD);
            ui.label(
                RichText::new(&day.name)
                    .font(theme::semibold(theme::BODY))
                    .color(t.muted),
            );
        });
        for line in &day.lines {
            match name {
                LogName::Events => Self::event(ui, line, now),
                LogName::Errors => Self::error(ui, line, now, details),
            }
        }
    }

    /// An event: "repo #12: what it says", then when, how long ago and the details. A click opens its PR.
    fn event(ui: &mut Ui, line: &LogLine, now: i64) {
        let (icon, tone) = Self::event_look(&line.kind);
        let place = match (&line.repo, line.number) {
            (Some(repo), Some(number)) => format!("{repo} #{number}: "),
            (Some(repo), None) => format!("{repo}: "),
            (None, _) => String::new(),
        };
        let what = format!("{place}{}", line.text);
        let when = Self::when(line, now, line.details.clone());
        let url = line.url.as_deref().filter(|url| !url.is_empty());
        let row = LogRow {
            icon,
            tone,
            what: &what,
            when: &when,
            at: &line.at,
            title: if url.is_some() {
                "Open the PR on GitHub"
            } else {
                ""
            },
            link: url.is_some(),
        }
        .show(ui);
        if let (true, Some(url)) = (row.clicked(), url) {
            ui.ctx().open_url(OpenUrl::new_tab(url));
        }
    }

    /// An error: its message, then when, how long ago, its severity, source and repo, and a Details fold under it.
    fn error(ui: &mut Ui, line: &LogLine, now: i64, details: &mut HashSet<i64>) {
        let severity = Severity::of(&line.severity);
        let (icon, tone) = match severity {
            Severity::Critical | Severity::Error => (Icon::Warning, Tone::Red),
            Severity::Warning => (Icon::Warning, Tone::Amber),
            Severity::Info => (Icon::Commit, Tone::Blue),
        };
        let more = [
            Some(severity.key().to_string()),
            Some(line.source.clone()),
            line.repo.clone(),
        ]
        .into_iter()
        .flatten()
        .collect();
        let when = Self::when(line, now, more);
        LogRow {
            icon,
            tone,
            what: &line.message,
            when: &when,
            at: &line.at,
            title: "",
            link: false,
        }
        .show(ui);
        let Some(detail) = line.detail.as_deref().filter(|detail| !detail.is_empty()) else {
            return;
        };
        let mut open = details.contains(&line.n);
        ui.push_id(line.n, |ui| {
            widgets::fold_header(ui, "Details", "", FoldNote::default(), None, &mut open);
            if open {
                logrow::detail_box(ui, detail);
            }
        });
        if open {
            details.insert(line.n);
        } else {
            details.remove(&line.n);
        }
    }

    /// "14:41 · 5 min ago · what else": the time of day (the day is the heading's), how long ago, then `more`.
    fn when(line: &LogLine, now: i64, more: Vec<String>) -> String {
        let time = match clock::parse(&line.at) {
            Some(secs) => [clock::local_time(secs), LogRow::ago(secs, now)].to_vec(),
            None => vec![line.at.clone()],
        };
        time.into_iter()
            .chain(more)
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }

    /// The icon of an event by its kind, and its colour.
    fn event_look(kind: &str) -> (Icon, Tone) {
        match kind {
            "comment" => (Icon::Comment, Tone::Amber),
            "approval" => (Icon::Check, Tone::Green),
            "merge" => (Icon::PullRequest, Tone::Green),
            "closed" => (Icon::Cross, Tone::Muted),
            "red-check" => (Icon::Warning, Tone::Red),
            _ => (Icon::Commit, Tone::Muted),
        }
    }

    /// The foot, kept at the bottom of the pane while the lines scroll above it: "events.log · 120 lines · newest first",
    /// and Show the file at the right. None until the first answer has named the file.
    fn foot(&self, ui: &mut Ui, go: &mut Option<LogsGo>) {
        let t = theme::tokens(ui.ctx());
        let follow = self.state.follow();
        if follow.file.is_empty() {
            return;
        }
        let words = format!(
            "{} · {} {} · newest first",
            follow.file,
            follow.total,
            if follow.total == 1 { "line" } else { "lines" }
        );
        egui::Panel::bottom("logs_foot")
            .exact_size(theme::ROW)
            .frame(Frame::new().fill(t.bg))
            .show_separator_line(false)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(RichText::new(words).color(t.muted));
                    let hover = "The file itself, in Finder: to copy it or open it in another app";
                    if widgets::link(ui, "Show the file", false)
                        .on_hover_text(hover)
                        .clicked()
                    {
                        *go = Some(LogsGo::ShowFile(self.state.picked));
                    }
                });
            });
    }
}
