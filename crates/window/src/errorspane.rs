// The Errors tab: Health on top, then the filters and every error below it, drawn over `ErrorsState`. It draws what `prw`
// gave and returns what was pressed; the window sends the press.
use crate::errors::{
    Acknowledge, ErrorRow, ErrorsAnswer, ErrorsAsk, ErrorsState, Filter, Reveal, Severity,
};
use crate::health::{Check, Said};
use eframe::egui::{
    self, containers::Sides, Frame, Margin, Response, RichText, Role, ScrollArea, Sense, Ui,
    WidgetInfo,
};
use prw_ui::controls::{self, Barred};
use prw_ui::parts;
use prw_ui::spin::Spin;
use prw_ui::theme::{self, board::Tone as BoardTone, Palette, Tone};
use prw_ui::widgets::{self, FoldNote};

/// The words of a filter's first choice: no filter.
const ALL: &str = "All";

/// The empty list's words, as the page says them.
const NO_ERRORS: &str =
    "No errors so far. Each one PR Watch runs into shows here once, with how often and when.";
const NO_MATCH: &str = "Nothing matches these filters.";
const NO_OPEN: &str = "No open errors.";

/// Why a button that presses something of `prw` is off: one press runs at a time.
const PRESS_RUNS: &str = "Waiting for the last press to finish";

/// The Errors tab over the window's state.
pub struct ErrorsPane<'a> {
    pub state: &'a mut ErrorsState,
}

impl ErrorsPane<'_> {
    /// The tab; the press of a button, when there was one this frame.
    pub fn ui(&mut self, ui: &mut Ui) -> Option<ErrorsAsk> {
        let t = theme::tokens(ui.ctx());
        let now = ui.input(|input| input.time);
        let free = !self.state.is_pressing();
        let mut ask = None;
        Frame::new()
            .fill(t.bg)
            .inner_margin(Margin::same(theme::KIT_MARGIN))
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("errors_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.head(ui, free, &mut ask);
                        ui.add_space(theme::KIT_SECTION_GAP);
                        self.health(ui, now, &mut ask);
                        ui.add_space(theme::KIT_SECTION_GAP);
                        self.list(ui, free, &mut ask);
                    });
            });
        ask
    }

    /// The title, where `prw` keeps the errors, why the last read failed, and the two links that show files in Finder
    /// (off while a press runs, as `free` is false).
    fn head(&self, ui: &mut Ui, free: bool, ask: &mut Option<ErrorsAsk>) {
        let t = theme::tokens(ui.ctx());
        ui.label(
            RichText::new("Errors")
                .font(theme::semibold(theme::TITLE))
                .color(t.text),
        );
        if let Some(answer) = self.state.answer.as_ref().filter(|a| !a.path.is_empty()) {
            ui.label(RichText::new(&answer.path).color(t.muted));
        }
        if let Some(why) = &self.state.failed {
            ui.label(RichText::new(why).color(t.red));
        }
        ui.horizontal(|ui| {
            let links = [
                (
                    Reveal::Logs,
                    "Logs folder",
                    "Opens the folder with every log of PR Watch in Finder, for a closer look at what happened",
                ),
                (
                    Reveal::SupportBundle,
                    "Support bundle",
                    "For a bug report: one zip of the logs, the errors and the settings, tokens and passwords blanked out, shown in Finder",
                ),
            ];
            for (reveal, words, hover) in links {
                if Self::press_link(ui, words, free)
                    .on_hover_text(hover)
                    .clicked()
                {
                    *ask = Some(ErrorsAsk::Reveal(reveal));
                }
            }
        });
    }

    /// Health: its heading with what Check again found and the button, then a line for each check.
    fn health(&self, ui: &mut Ui, now: f64, ask: &mut Option<ErrorsAsk>) {
        let t = theme::tokens(ui.ctx());
        let health = &self.state.health;
        Sides::new().shrink_left().truncate().show(
            ui,
            |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new("Health")
                            .font(theme::semibold(theme::HEADING))
                            .color(t.text),
                    );
                    Self::said(ui, &health.said);
                });
            },
            |ui| {
                if health.is_checking() {
                    Spin::spinner(ui, theme::SPINNER_SMALL, t.muted);
                    ui.add_enabled_ui(false, |ui| widgets::link(ui, "Checking…", false));
                } else if widgets::link(ui, "Check again", false)
                    .on_hover_text(
                        "Run the self-check now, and ask gh again who it is logged in as",
                    )
                    .clicked()
                {
                    *ask = Some(ErrorsAsk::CheckAgain);
                }
            },
        );
        let Some(answer) = &health.answer else {
            let words = health.failed.as_deref().unwrap_or("Checking…");
            let colour = if health.failed.is_some() {
                t.red
            } else {
                t.muted
            };
            ui.label(RichText::new(words).color(colour));
            return;
        };
        ui.scope(|ui| {
            if health.is_checking() {
                ui.set_opacity(theme::BUSY_OPACITY);
            }
            for check in &answer.checks {
                Self::check(ui, check, health.is_lit(&check.id, now), t);
            }
        });
    }

    /// What Check again said: muted, with what changed in amber, or why it failed in red.
    fn said(ui: &mut Ui, said: &Said) {
        let t = theme::tokens(ui.ctx());
        match said {
            Said::Nothing => {}
            Said::Checked { at, moved } => {
                ui.label(RichText::new(format!("Checked {at}")).color(t.muted));
                let tail = Said::moved_tail(moved);
                if let Some(tail) = tail.strip_prefix(" · ") {
                    ui.label(RichText::new("·").color(t.muted));
                    let colour = if moved.as_ref().is_some_and(|names| !names.is_empty()) {
                        t.amber
                    } else {
                        t.muted
                    };
                    ui.label(RichText::new(tail).color(colour));
                }
            }
            Said::Failed(_) => {
                ui.label(RichText::new(said.text()).color(t.red));
            }
        }
    }

    /// One check: a dot in its colour, its name, what it found, and the fix under one that is not green. A check that moved
    /// at the last Check again stands lit.
    fn check(ui: &mut Ui, check: &Check, lit: bool, t: &Palette) {
        let fill = if lit {
            t.amber.gamma_multiply(theme::LIT_WASH)
        } else {
            egui::Color32::TRANSPARENT
        };
        let colour = check.tone().colour(t);
        let text_colour = match check.tone() {
            Tone::Green => t.muted,
            tone => tone.colour(t),
        };
        Frame::new()
            .fill(fill)
            .corner_radius(theme::corner())
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    let (rect, dot) =
                        ui.allocate_exact_size(egui::Vec2::splat(theme::MARK_BOX), Sense::hover());
                    dot.widget_info(|| WidgetInfo::labeled(Role::Image, true, check.word()));
                    widgets::dot(ui, rect.center(), colour);
                    ui.label(
                        RichText::new(&check.name)
                            .font(theme::semibold(theme::BODY))
                            .color(t.text),
                    );
                    ui.label(RichText::new(&check.text).color(text_colour));
                });
                if let Some(fix) = check.fix_shown() {
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(theme::MARK_BOX);
                        ui.label(
                            RichText::new("Fix:")
                                .font(theme::semibold(theme::BODY))
                                .color(t.text),
                        );
                        ui.label(RichText::new(fix).color(t.text));
                    });
                }
            });
    }

    /// Blue words that press something of `prw`: off, with the reason on hover, while another press runs.
    fn press_link(ui: &mut Ui, words: &str, free: bool) -> Response {
        ui.add_enabled_ui(free, |ui| widgets::link(ui, words, false))
            .inner
            .on_disabled_hover_text(PRESS_RUNS)
    }

    /// The filters, Acknowledge, then the open errors and the resolved ones folded under them.
    fn list(&mut self, ui: &mut Ui, free: bool, ask: &mut Option<ErrorsAsk>) {
        let t = theme::tokens(ui.ctx());
        let state = &mut *self.state;
        let Some(answer) = &state.answer else {
            if state.failed.is_none() {
                ui.label(RichText::new("Reading Errors…").color(t.muted));
            }
            return;
        };
        Self::bar(ui, answer, &mut state.filter, free, ask);
        let (open, resolved) = state.filter.shown(&answer.errors);
        if open.is_empty() {
            let words = match (answer.errors.is_empty(), open.len() + resolved.len()) {
                (true, _) => NO_ERRORS,
                (false, 0) => NO_MATCH,
                (false, _) => NO_OPEN,
            };
            ui.add_space(theme::KIT_SECTION_GAP);
            ui.vertical_centered(|ui| ui.label(RichText::new(words).color(t.muted)));
            ui.add_space(theme::KIT_SECTION_GAP);
        }
        for row in &open {
            Self::row(ui, row, &mut state.details, free, ask);
        }
        if !resolved.is_empty() {
            let title = format!("Resolved ({})", resolved.len());
            widgets::fold_header(
                ui,
                &title,
                "",
                FoldNote::default(),
                None,
                &mut state.resolved_open,
            );
            if state.resolved_open {
                for row in &resolved {
                    Self::row(ui, row, &mut state.details, free, ask);
                }
            }
        }
    }

    /// Severity and Source, and Acknowledge at the right: "all" while nothing is filtered, "shown" under a filter. It is
    /// off with none open to acknowledge, and while a press runs (`free` is false).
    fn bar(
        ui: &mut Ui,
        answer: &ErrorsAnswer,
        filter: &mut Filter,
        free: bool,
        ask: &mut Option<ErrorsAsk>,
    ) {
        let t = theme::tokens(ui.ctx());
        let chevron = |ui: &Ui, rect: egui::Rect, open: bool| {
            widgets::caret(ui, rect.center(), open);
        };
        let barred = Barred::default();
        let (open, _) = filter.shown(&answer.errors);
        let can_acknowledge = !open.is_empty();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Severity").color(t.muted));
            let severities: Vec<&str> = std::iter::once(ALL)
                .chain(Severity::ALL.map(Severity::word))
                .collect();
            let shown = filter.severity.map_or(ALL, Severity::word);
            if let Some(picked) = controls::dropdown_with(
                ui,
                "Severity",
                shown,
                &severities,
                &[],
                None,
                &barred,
                chevron,
            ) {
                filter.severity = Severity::ALL.into_iter().find(|s| s.word() == picked);
            }
            ui.label(RichText::new("Source").color(t.muted));
            let sources: Vec<String> = std::iter::once(ALL.to_string())
                .chain(answer.sources())
                .collect();
            let shown = filter.source.as_deref().unwrap_or(ALL);
            if let Some(picked) =
                controls::dropdown_with(ui, "Source", shown, &sources, &[], None, &barred, chevron)
            {
                filter.source = (picked != ALL).then_some(picked);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let words = if filter.is_set() {
                    "Acknowledge shown"
                } else {
                    "Acknowledge all"
                };
                let button = ui.add_enabled(can_acknowledge && free, egui::Button::new(words));
                // off with none open needs no reason; off with some open is a press that runs
                let button = if can_acknowledge {
                    button.on_disabled_hover_text(PRESS_RUNS)
                } else {
                    button
                };
                if button.clicked() {
                    *ask = Some(ErrorsAsk::Acknowledge(filter.acknowledge(&answer.errors)));
                }
            });
        });
    }

    /// One error: its severity and source, its message, how often and when, the fix, its link, its buttons and its details.
    fn row(
        ui: &mut Ui,
        row: &ErrorRow,
        details: &mut std::collections::HashSet<String>,
        free: bool,
        ask: &mut Option<ErrorsAsk>,
    ) {
        let t = theme::tokens(ui.ctx());
        ui.push_id(&row.id, |ui| {
            Self::hair(ui);
            ui.add_space(theme::ROW_GAP);
            ui.horizontal_wrapped(|ui| {
                let tone = if row.resolved {
                    BoardTone::Plain
                } else {
                    row.severity().pill()
                };
                parts::pill(ui, row.severity().word(), tone, false);
                parts::pill(ui, &row.source, BoardTone::Plain, false);
                let message = RichText::new(&row.message);
                ui.label(if row.resolved {
                    message.color(t.muted)
                } else {
                    message.font(theme::semibold(theme::BODY)).color(t.text)
                });
            });
            ui.label(RichText::new(&row.times).color(t.muted));
            if let Some(hint) = row.fix_hint.as_deref().filter(|hint| !hint.is_empty()) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Fix:")
                            .font(theme::semibold(theme::BODY))
                            .color(t.text),
                    );
                    ui.label(RichText::new(hint).color(t.text));
                });
            }
            Self::buttons(ui, row, free, ask);
            let mut open = details.contains(&row.id);
            widgets::fold_header(ui, "Details", "", FoldNote::default(), None, &mut open);
            if open {
                Self::details(ui, row);
                details.insert(row.id.clone());
            } else {
                details.remove(&row.id);
            }
            ui.add_space(theme::ROW_GAP);
        });
    }

    /// A row's link, Copy details and Acknowledge, which is off while a press runs (`free` is false). Each is named with
    /// the row's message, so a screen reader tells them apart.
    fn buttons(ui: &mut Ui, row: &ErrorRow, free: bool, ask: &mut Option<ErrorsAsk>) {
        ui.horizontal(|ui| {
            if let Some(words) = row.link_words() {
                let url = row.link.as_deref().unwrap_or_default();
                if widgets::link(ui, &words, true).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                }
            }
            if Self::named(
                widgets::link(ui, "Copy details", false),
                "Copy details",
                row,
            )
            .clicked()
            {
                ui.ctx().copy_text(row.text.clone());
                *ask = Some(ErrorsAsk::Copied);
            }
            if !row.acknowledged
                && Self::named(
                    Self::press_link(ui, "Acknowledge", free),
                    "Acknowledge",
                    row,
                )
                .clicked()
            {
                let which = Acknowledge::These(vec![row.id.clone()]);
                *ask = Some(ErrorsAsk::Acknowledge(which));
            }
        });
    }

    /// The control's name for a screen reader: what it does, then the message it does it to.
    fn named(response: Response, what: &str, row: &ErrorRow) -> Response {
        let name = format!("{what}: {}", row.message);
        response.widget_info(|| WidgetInfo::labeled(Role::Link, response.enabled(), name.as_str()));
        response
    }

    /// The row's whole text in a box, to read or select.
    fn details(ui: &mut Ui, row: &ErrorRow) {
        let t = theme::tokens(ui.ctx());
        Frame::new()
            .fill(t.panel)
            .corner_radius(theme::corner())
            .inner_margin(Margin::same(theme::KIT_CARD_PAD))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(&row.text)
                        .monospace()
                        .size(theme::CODE_SIZE)
                        .color(t.text),
                );
            });
    }

    /// The hairline between two rows.
    fn hair(ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), theme::KIT_STROKE),
            Sense::hover(),
        );
        ui.painter().rect_filled(rect, 0.0, t.hair);
    }
}
