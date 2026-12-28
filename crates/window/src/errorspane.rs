use crate::copylink::CopyLink;
use crate::errors::{
    Acknowledge, ErrorRow, ErrorsAnswer, ErrorsAsk, ErrorsState, Filter, Reveal, Severity,
    SeverityUi,
};
use crate::health::{Check, CheckUi, Said};
use crate::helplinks::HelpLinks;
use crate::logrow;
use crate::longlist::LongList;
use eframe::egui::{
    self, containers::Sides, Frame, IdSalt, Margin, Response, RichText, Role, Sense, Ui, WidgetInfo,
};
use prw_core::support::SupportBundle;
use prw_ui::controls::{self, Barred};
use prw_ui::parts;
use prw_ui::spin::Spin;
use prw_ui::splitrow::SplitRow;
use prw_ui::theme::{self, Palette, Tone};
use prw_ui::widgets::{self, FoldNote};

const ALL: &str = "All";

const NO_ERRORS: &str =
    "No errors so far. Each one PR Watch runs into shows here once, with how often and when.";
const NO_MATCH: &str = "Nothing matches these filters.";
const NO_OPEN: &str = "No open errors.";

const PRESS_RUNS: &str = "Waiting for the last press to finish";

pub struct ErrorsPane<'a> {
    pub state: &'a mut ErrorsState,
}

impl ErrorsPane<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> Option<ErrorsAsk> {
        let t = theme::tokens(ui.ctx());
        let now = ui.input(|input| input.time);
        let free = !self.state.is_pressing();
        let mut ask = None;
        Frame::new()
            .fill(t.bg)
            .inner_margin(Margin::same(theme::PANE_PAD))
            .show(ui, |ui| {
                LongList::area()
                    .id_salt("errors_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.head(ui, free, &mut ask);
                        ui.add_space(theme::SECTION_BREAK);
                        self.list(ui, free, &mut ask);
                        ui.add_space(theme::SECTION_BREAK);
                        self.health(ui, now, &mut ask);
                    });
            });
        ask
    }

    fn head(&self, ui: &mut Ui, free: bool, ask: &mut Option<ErrorsAsk>) {
        let t = theme::tokens(ui.ctx());
        if let Some(why) = self.state.failed() {
            ui.label(RichText::new(why).color(t.red));
        }
        let bundle_hover = SupportBundle::hover();
        let logs_hover = format!(
            "Opens the folder with every log of PR Watch in {}, for a closer look at what happened",
            prw_types::System::current().file_manager()
        );
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::WIDE_GAP;
            let links = [
                (Reveal::Logs, "Logs folder", logs_hover.as_str()),
                (
                    Reveal::SupportBundle,
                    "Support bundle",
                    bundle_hover.as_str(),
                ),
            ];
            for (reveal, words, hover) in links {
                if widgets::tooltip(Self::press_link(ui, words, free), hover).clicked() {
                    *ask = Some(ErrorsAsk::Reveal(reveal));
                }
            }
            if widgets::tooltip(
                widgets::link(ui, "Report a bug", true),
                HelpLinks::BUG_REPORT_HOVER,
            )
            .clicked()
            {
                ui.ctx()
                    .open_url(egui::OpenUrl::new_tab(HelpLinks::current_bug_report_url()));
            }
        });
    }

    fn health(&mut self, ui: &mut Ui, now: f64, ask: &mut Option<ErrorsAsk>) {
        let t = theme::tokens(ui.ctx());
        let Some(answer) = self.state.health.answer.as_ref() else {
            self.health_loading(ui, t, ask);
            return;
        };
        let all_green = answer.checks.iter().all(|c| c.tone() == Tone::Green);
        let mut open = self.state.health_open.unwrap_or(!all_green);
        let was = open;
        let checking = self.state.health.is_checking();
        let said_text = self.state.health.said.text();
        let warm = matches!(self.state.health.said, Said::Failed(_))
            || matches!(
                &self.state.health.said,
                Said::Checked { moved: Some(m), .. } if !m.is_empty()
            );
        let green_note = Self::health_green_note(all_green, &said_text);
        let right_w = Self::health_action_w(ui, checking);
        let note = Self::health_note(warm, all_green, &said_text, &green_note, right_w);
        let room = widgets::fold_header(ui, "Health", "", note, None, &mut open);
        if Self::health_action(ui, room, checking, t, ask) {
            open = was;
        }
        if open != was {
            self.state.health_open = Some(open);
        }
        if open {
            Self::fold_body(ui, |ui| {
                widgets::busy_faded(ui, checking, |ui| {
                    for check in &answer.checks {
                        Self::check(ui, check, self.state.health.is_lit(&check.id, now), t, ask);
                    }
                });
            });
        }
    }

    fn health_loading(&self, ui: &mut Ui, t: &Palette, ask: &mut Option<ErrorsAsk>) {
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
                } else if widgets::tooltip(
                    widgets::link(ui, "Check again", false),
                    "Run the self-check now, and check who is signed in to GitHub",
                )
                .clicked()
                {
                    *ask = Some(ErrorsAsk::CheckAgain);
                }
            },
        );
        let words = health.failed.as_deref().unwrap_or("Checking…");
        let colour = if health.failed.is_some() {
            t.red
        } else {
            t.muted
        };
        ui.label(RichText::new(words).color(colour));
    }

    fn health_green_note(all_green: bool, said_text: &str) -> String {
        if !all_green {
            String::new()
        } else if said_text.is_empty() {
            "all green".to_string()
        } else {
            format!("all green \u{b7} {said_text}")
        }
    }

    fn health_action_w(ui: &Ui, checking: bool) -> f32 {
        if checking {
            SplitRow::sum_w(
                ui,
                &[
                    theme::SPINNER_SMALL,
                    SplitRow::link_w(ui, "Checking\u{2026}", false),
                ],
            ) + theme::PAD
        } else {
            SplitRow::link_w(ui, "Check again", false) + theme::PAD
        }
    }

    fn health_note<'a>(
        warm: bool,
        all_green: bool,
        said_text: &'a str,
        green_note: &'a str,
        room: f32,
    ) -> FoldNote<'a> {
        if warm {
            FoldNote {
                lead: said_text,
                warm: true,
                rest: if all_green { "\u{b7} all green" } else { "" },
                room,
            }
        } else {
            FoldNote {
                rest: if all_green { green_note } else { said_text },
                room,
                ..FoldNote::default()
            }
        }
    }

    fn health_action(
        ui: &mut Ui,
        room: egui::Rect,
        checking: bool,
        t: &Palette,
        ask: &mut Option<ErrorsAsk>,
    ) -> bool {
        let right_rect = egui::Rect::from_min_max(
            room.min,
            egui::pos2((room.right() - theme::PAD).max(room.left()), room.bottom()),
        );
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(right_rect)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        child.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        if checking {
            child.add_enabled_ui(false, |ui| widgets::link(ui, "Checking\u{2026}", false));
            Spin::spinner(&mut child, theme::SPINNER_SMALL, t.muted);
            false
        } else if widgets::tooltip(
            widgets::link(&mut child, "Check again", false),
            "Run the self-check now, and check who is signed in to GitHub",
        )
        .clicked()
        {
            *ask = Some(ErrorsAsk::CheckAgain);
            true
        } else {
            false
        }
    }

    fn fold_body(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
        Frame::new()
            .inner_margin(Margin {
                left: theme::HEAD_TEXT_MARGIN,
                right: theme::NO_MARGIN,
                top: theme::NO_MARGIN,
                bottom: theme::NO_MARGIN,
            })
            .show(ui, add);
    }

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

    fn check(ui: &mut Ui, check: &Check, lit: bool, t: &Palette, ask: &mut Option<ErrorsAsk>) {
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
                if !check.sign_in.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(theme::MARK_BOX);
                        if widgets::link(ui, "Sign in…", false).clicked() {
                            *ask = Some(ErrorsAsk::SignIn(check.sign_in.clone()));
                        }
                    });
                    if !check.command.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.add_space(theme::MARK_BOX);
                            ui.label(
                                RichText::new(format!("Or run {} in a terminal.", check.command))
                                    .color(t.muted),
                            );
                        });
                    }
                } else if let Some(fix) = check.fix_shown() {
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

    fn press_link(ui: &mut Ui, words: &str, free: bool) -> Response {
        if free {
            return widgets::link(ui, words, false);
        }
        if ui.available_width() < SplitRow::link_w(ui, words, false) {
            ui.end_row();
        }
        let link = ui
            .add_enabled_ui(false, |ui| widgets::link(ui, words, false))
            .inner;
        widgets::disabled_tooltip(link, PRESS_RUNS)
    }

    fn list(&mut self, ui: &mut Ui, free: bool, ask: &mut Option<ErrorsAsk>) {
        let t = theme::tokens(ui.ctx());
        let state = &mut *self.state;
        let Some(answer) = state.reading.answer() else {
            if state.reading.failed().is_none() {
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
            ui.add_space(theme::SECTION_BREAK);
            ui.vertical_centered(|ui| ui.label(RichText::new(words).color(t.muted)));
            ui.add_space(theme::SECTION_BREAK);
        }
        let list = LongList::new(("errors", "open"), "Open errors", "error");
        Self::rows(ui, list, &open, &mut state.details, free, ask);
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
                Self::fold_body(ui, |ui| {
                    let list = LongList::new(("errors", "resolved"), "Resolved errors", "error");
                    Self::rows(ui, list, &resolved, &mut state.details, free, ask);
                });
            }
        }
    }

    fn bar(
        ui: &mut Ui,
        answer: &ErrorsAnswer,
        filter: &mut Filter,
        free: bool,
        ask: &mut Option<ErrorsAsk>,
    ) {
        let t = theme::tokens(ui.ctx());
        let barred = Barred::default();
        let can_acknowledge = filter.has_open(&answer.errors);
        let words = if filter.is_set() {
            "Acknowledge shown"
        } else {
            "Acknowledge all"
        };
        let right_w = SplitRow::main_button_w(ui, words);
        let ((), ack_clicked) = SplitRow::wrap(right_w, theme::KIT_INLINE_WIDTH).show(
            ui,
            |ui| {
                ui.horizontal_wrapped(|ui| {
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
                    ) {
                        filter.severity = Severity::ALL.into_iter().find(|s| s.word() == picked);
                    }
                    ui.label(RichText::new("Source").color(t.muted));
                    let sources: Vec<&str> = std::iter::once(ALL).chain(answer.sources()).collect();
                    let shown = filter.source.as_deref().unwrap_or(ALL);
                    if let Some(picked) =
                        controls::dropdown_with(ui, "Source", shown, &sources, &[], None, &barred)
                    {
                        filter.source = (picked != ALL).then_some(picked);
                    }
                });
            },
            |ui| {
                let button = ui
                    .add_enabled_ui(can_acknowledge && free, |ui| {
                        widgets::main_button(ui, words)
                    })
                    .inner;
                let button = if can_acknowledge {
                    widgets::disabled_tooltip(button, PRESS_RUNS)
                } else {
                    button
                };
                button.clicked()
            },
        );
        if ack_clicked {
            *ask = Some(ErrorsAsk::Acknowledge(filter.acknowledge(&answer.errors)));
        }
    }

    fn rows(
        ui: &mut Ui,
        list: LongList<'_>,
        rows: &[&ErrorRow],
        details: &mut std::collections::HashSet<String>,
        free: bool,
        ask: &mut Option<ErrorsAsk>,
    ) {
        list.show(
            ui,
            rows.len(),
            |at| IdSalt::new(&rows[at].id),
            |ui, at| Self::row(ui, rows[at], details, free, ask),
        );
    }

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
                    Tone::Muted
                } else {
                    row.severity().tone()
                };
                parts::pill(ui, row.severity().word(), tone, false);
                parts::pill(ui, &row.source, Tone::Muted, false);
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
            let was = details.contains(&row.id);
            let mut open = was;
            widgets::fold_header(ui, "Details", "", FoldNote::default(), None, &mut open);
            if open {
                Self::fold_body(ui, |ui| {
                    logrow::detail_box(ui, &row.text);
                });
            }
            if open != was {
                if open {
                    details.insert(row.id.clone());
                } else {
                    details.remove(&row.id);
                }
            }
            ui.add_space(theme::ROW_GAP);
        });
    }

    fn buttons(ui: &mut Ui, row: &ErrorRow, free: bool, ask: &mut Option<ErrorsAsk>) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::WIDE_GAP;
            if let Some(words) = row.link_words() {
                let url = row.link.as_deref().unwrap_or_default();
                if widgets::link(ui, words, true).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                }
            }
            let copy = CopyLink::words(ui, &row.id, "Copy details");
            if Self::named(CopyLink::show(ui, &row.id, "Copy details"), copy, row).clicked() {
                ui.ctx().copy_text(row.text.clone());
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

    fn named(response: Response, what: &str, row: &ErrorRow) -> Response {
        response.widget_info(|| {
            let name = format!("{what}: {}", row.message);
            WidgetInfo::labeled(Role::Link, response.enabled(), name)
        });
        response
    }

    fn hair(ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), theme::KIT_STROKE),
            Sense::hover(),
        );
        ui.painter().rect_filled(rect, 0.0, t.hair);
    }
}
