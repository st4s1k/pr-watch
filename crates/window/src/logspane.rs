use crate::errors::Severity;
use crate::logdays::Day;
use crate::logrow::{self, LogRow};
use crate::logs::{LogLine, LogName, LogsState, ALL, SCROLLED_DOWN};
use eframe::egui::{self, Button, Frame, Margin, OpenUrl, RichText, ScrollArea, TextEdit, Ui};
use prw_core::clock;
use prw_ui::controls::{self, Barred};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Tone};
use prw_ui::widgets::{self, FoldNote};
use std::borrow::Cow;
use std::collections::HashSet;

const NO_MATCH: &str = "Nothing matches these filters.";
const NO_EVENTS: &str = "Nothing logged yet. What the watcher sees on GitHub shows here.";
const NO_ERRORS: &str = "No error yet. Each time something fails, it shows here as it happened.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogsGo {
    Pick(LogName),
    Older,
    ShowFile(LogName),
    OpenErrors,
}

pub struct LogsPane<'a> {
    pub state: &'a mut LogsState,
    pub errors_open: usize,
}

impl LogsPane<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> Option<LogsGo> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        Frame::new()
            .fill(t.bg)
            .inner_margin(Margin::symmetric(theme::KIT_MARGIN, theme::TIGHT_GAP as i8))
            .show(ui, |ui| {
                if self.bar(ui, &mut go) {
                    self.state.to_newest();
                }
                self.says(ui);
                self.foot(ui, &mut go);
                self.list(ui, &mut go);
            });
        go
    }

    fn bar(&mut self, ui: &mut Ui, go: &mut Option<LogsGo>) -> bool {
        let t = theme::tokens(ui.ctx());
        let chevron = |ui: &Ui, rect: egui::Rect, open: bool| {
            widgets::caret(ui, rect.center(), open);
        };
        let barred = Barred::default();
        let mut changed = false;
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
            changed = match self.state.picked {
                LogName::Events => self.event_filters(ui, chevron, &barred),
                LogName::Errors => self.error_filters(ui, chevron, &barred),
            };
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
        changed
    }

    fn event_filters(
        &mut self,
        ui: &mut Ui,
        chevron: impl FnOnce(&Ui, egui::Rect, bool) + Copy + 'static,
        barred: &Barred<'_>,
    ) -> bool {
        let t = theme::tokens(ui.ctx());
        ui.label(RichText::new("Repo").color(t.muted));
        let shown = self.state.filter.repo.as_deref().unwrap_or(ALL);
        let picked = controls::dropdown_with(
            ui,
            "Repo",
            shown,
            &self.state.events.names,
            &[],
            None,
            barred,
            chevron,
        );
        let mut changed = false;
        if let Some(picked) = picked {
            let repo = (picked != ALL).then_some(picked);
            changed = repo != self.state.filter.repo;
            self.state.filter.repo = repo;
        }
        let words = self.state.filter.words.clone();
        ui.add(
            TextEdit::singleline(&mut self.state.filter.words)
                .hint_text("Filter: a PR number, a person, a word")
                .desired_width(theme::LOG_FILTER_WIDTH),
        );
        changed || self.state.filter.words != words
    }

    fn error_filters(
        &mut self,
        ui: &mut Ui,
        chevron: impl FnOnce(&Ui, egui::Rect, bool) + Copy + 'static,
        barred: &Barred<'_>,
    ) -> bool {
        let t = theme::tokens(ui.ctx());
        ui.label(RichText::new("Severity").color(t.muted));
        let severities: Vec<&str> = std::iter::once(ALL)
            .chain(Severity::ALL.map(Severity::word))
            .collect();
        let shown = self.state.filter.severity.map_or(ALL, Severity::word);
        let mut changed = false;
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
            let severity = Severity::ALL.into_iter().find(|s| s.word() == picked);
            changed = severity != self.state.filter.severity;
            self.state.filter.severity = severity;
        }
        ui.label(RichText::new("Source").color(t.muted));
        let shown = self.state.filter.source.as_deref().unwrap_or(ALL);
        let picked = controls::dropdown_with(
            ui,
            "Source",
            shown,
            &self.state.errors.names,
            &[],
            None,
            barred,
            chevron,
        );
        if let Some(picked) = picked {
            let source = (picked != ALL).then_some(picked);
            changed |= source != self.state.filter.source;
            self.state.filter.source = source;
        }
        changed
    }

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
        let (days, follow) = self.state.days(now);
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
        for day in days {
            Self::day(ui, name, day, &follow.lines, now, &mut details);
        }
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

    fn day(
        ui: &mut Ui,
        name: LogName,
        day: &Day,
        lines: &[LogLine],
        now: i64,
        details: &mut HashSet<i64>,
    ) {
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
        for line in day.lines(lines) {
            match name {
                LogName::Events => Self::event(ui, line, now),
                LogName::Errors => Self::error(ui, line, now, details),
            }
        }
    }

    fn event(ui: &mut Ui, line: &LogLine, now: i64) {
        let (icon, tone) = Self::event_look(&line.kind);
        let what = match (&line.repo, line.number) {
            (Some(repo), Some(number)) => Cow::Owned(format!("{repo} #{number}: {}", line.text)),
            (Some(repo), None) => Cow::Owned(format!("{repo}: {}", line.text)),
            (None, _) => Cow::Borrowed(line.text.as_str()),
        };
        let when = line.when(now, line.details.iter().map(String::as_str));
        let url = line.url.as_deref().filter(|url| !url.is_empty());
        let row = LogRow {
            icon,
            tone,
            what,
            when,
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

    fn error(ui: &mut Ui, line: &LogLine, now: i64, details: &mut HashSet<i64>) {
        let severity = Severity::of(&line.severity);
        let (icon, tone) = match severity {
            Severity::Critical | Severity::Error => (Icon::Warning, Tone::Red),
            Severity::Warning => (Icon::Warning, Tone::Amber),
            Severity::Info => (Icon::Commit, Tone::Blue),
        };
        let more = [severity.key(), line.source.as_str()]
            .into_iter()
            .chain(line.repo.as_deref());
        LogRow {
            icon,
            tone,
            what: Cow::Borrowed(&line.message),
            when: line.when(now, more),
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
