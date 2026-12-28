use crate::activity::{
    promote_key, undo_key, ActivityAnswer, ActivityGo, ActivityKind, ActivityKindUi, ActivityRow,
    ActivityState, ModelLine, RowGo,
};
use crate::logrow::LogRow;
use crate::longlist::LongList;
use crate::pager::Pager;
use crate::panehead::PaneHead;
use crate::toolfeed::Presses;
use crate::toolparts;
use eframe::egui::{self, Frame, IdSalt, Margin, RichText, Role, Sense, Ui, WidgetInfo};
use prw_types::clock;
use prw_ui::controls::{self, Barred};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Tone};
use prw_ui::widgets::{self, FoldNote};
use std::borrow::Cow;

const ALL: &str = "All";

const NOTHING_YET: &str = "Nothing yet. Each review pass, update and settings change shows here.";
const NO_MATCH: &str = "Nothing matches these filters.";

const MODELS_NOTE_CLAUDE: &str = "Last 7 days, in plan units";
const MODELS_NOTE_PLAIN: &str = "Last 7 days, in units";

pub struct ActivityPane<'a> {
    pub state: &'a mut ActivityState,
}

impl ActivityPane<'_> {
    pub fn controls(&self, ui: &mut Ui) -> Option<ActivityGo> {
        PaneHead::controls(ui, "Refresh Activity", self.state.is_reading())
            .then_some(ActivityGo::Read)
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Option<ActivityGo> {
        let t = theme::tokens(ui.ctx());
        Frame::new()
            .fill(t.bg)
            .inner_margin(Margin::same(theme::PANE_PAD))
            .show(ui, |ui| {
                self.foot(ui);
                self.scroll_body(ui)
            })
            .inner
    }

    fn scroll_body(&mut self, ui: &mut Ui) -> Option<ActivityGo> {
        let mut go = None;
        LongList::area()
            .id_salt("activity_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.head(ui);
                self.body(ui, &mut go);
            });
        go
    }

    fn foot(&self, ui: &mut Ui) {
        let Some(answer) = self.state.reading.answer() else {
            return;
        };
        let all = answer.all();
        if all == 0 {
            return;
        }
        let t = theme::tokens(ui.ctx());
        let words = format!(
            "{all} {} · newest first",
            if all == 1 { "action" } else { "actions" }
        );
        egui::Panel::bottom("activity_foot")
            .exact_size(theme::ROW)
            .frame(Frame::new().fill(t.bg))
            .show_separator_line(false)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(RichText::new(words).color(t.muted));
                });
            });
    }

    fn head(&self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        if let Some(why) = self.state.failed() {
            let words = format!("Activity did not answer: {why}");
            ui.label(RichText::new(words).color(t.amber));
            ui.add_space(theme::SECTION_BREAK);
        }
    }

    fn body(&mut self, ui: &mut Ui, go: &mut Option<ActivityGo>) {
        let t = theme::tokens(ui.ctx());
        let state = &mut *self.state;
        let Some(answer) = state.reading.answer() else {
            if state.reading.failed().is_none() {
                ui.label(RichText::new("Reading Activity…").color(t.muted));
            }
            return;
        };
        Self::filters(ui, answer, state, go);
        Self::models(ui, answer, &mut state.models_open);
        let filtered = state.ask.kind.is_some() || state.ask.repo.is_some();
        if answer.items.is_empty() {
            let words = if filtered { NO_MATCH } else { NOTHING_YET };
            ui.add_space(theme::SECTION_BREAK);
            ui.vertical_centered(|ui| ui.label(RichText::new(words).color(t.muted)));
            ui.add_space(theme::SECTION_BREAK);
        }
        let now = clock::now();
        LongList::new("activity", "Activity", "action").show(
            ui,
            answer.items.len(),
            |at| IdSalt::new((answer.page, at)),
            |ui, at| {
                if let Some(row_go) = Self::row(ui, &answer.items[at], now, &state.presses) {
                    *go = Some(row_go);
                }
            },
        );
        if let Some(page) = Pager::show(ui, answer.page, answer.pages) {
            *go = Some(ActivityGo::Page(page));
        }
    }

    fn filters(
        ui: &mut Ui,
        answer: &ActivityAnswer,
        state: &ActivityState,
        go: &mut Option<ActivityGo>,
    ) {
        let t = theme::tokens(ui.ctx());
        let barred = Barred::default();
        let label = |kind: ActivityKind| format!("{} ({})", kind.word(), answer.count(kind));
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Kind").color(t.muted));
            let listed = answer.listed(state.ask.kind);
            let kinds: Vec<String> = std::iter::once(ALL.to_string())
                .chain(listed.iter().map(|kind| label(*kind)))
                .collect();
            let shown = state.ask.kind.map_or(ALL.to_string(), label);
            if let Some(picked) =
                controls::dropdown_with(ui, "Kind", &shown, &kinds, &[], None, &barred)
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
                controls::dropdown_with(ui, "Repo", shown, &repos, &[], None, &barred)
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
        let mut columns = [0.0_f32; 3];
        for line in &answer.models {
            for (width, cell) in columns.iter_mut().zip(&line.cells) {
                *width = width.max(prw_ui::splitrow::SplitRow::label_w(ui, cell.as_str()));
            }
        }
        let cells_w: f32 = columns.iter().sum::<f32>() + theme::WIDE_GAP * 3.0;
        let note = if answer.has_claude {
            MODELS_NOTE_CLAUDE
        } else {
            MODELS_NOTE_PLAIN
        };
        Frame::new()
            .inner_margin(Margin {
                left: theme::HEAD_TEXT_MARGIN,
                right: theme::NO_MARGIN,
                top: theme::NO_MARGIN,
                bottom: theme::NO_MARGIN,
            })
            .show(ui, |ui| {
                let name_w = ui.available_width() - cells_w;
                if name_w >= theme::KIT_CUT_WIDTH {
                    Self::models_in_columns(ui, &answer.models, name_w, columns);
                } else {
                    Self::models_stacked(ui, &answer.models);
                }
                ui.label(RichText::new(note).color(t.faint));
            });
        ui.add_space(theme::ROW_GAP);
    }

    fn model_name(line: &ModelLine) -> String {
        format!("{} · {}", line.label, line.model)
    }

    fn models_in_columns(ui: &mut Ui, models: &[ModelLine], name_w: f32, columns: [f32; 3]) {
        let t = theme::tokens(ui.ctx());
        let row_h = ui.text_style_height(&egui::TextStyle::Body).max(theme::ROW);
        egui::Grid::new("activity_models")
            .num_columns(columns.len() + 1)
            .spacing(egui::vec2(theme::WIDE_GAP, theme::ROW_GAP))
            .show(ui, |ui| {
                for line in models {
                    let full = Self::model_name(line);
                    let galley =
                        widgets::truncated(ui, &full, theme::semibold(theme::BODY), t.text, name_w);
                    let cut = galley.elided;
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(name_w, galley.size().y.max(row_h)),
                        Sense::hover(),
                    );
                    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &full));
                    ui.painter().galley(
                        egui::pos2(rect.left(), rect.center().y - galley.size().y / 2.0),
                        galley,
                        t.text,
                    );
                    if cut {
                        widgets::tooltip(response, &full);
                    }
                    for (i, width) in columns.iter().enumerate() {
                        let cell = line.cells.get(i).map_or("", String::as_str);
                        ui.allocate_ui_with_layout(
                            egui::vec2(*width, row_h),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if !cell.is_empty() {
                                    ui.label(RichText::new(cell).color(t.muted));
                                }
                            },
                        );
                    }
                    ui.end_row();
                }
            });
    }

    fn models_stacked(ui: &mut Ui, models: &[ModelLine]) {
        let t = theme::tokens(ui.ctx());
        ui.spacing_mut().item_spacing.y = theme::NO_GAP;
        for line in models {
            let name = RichText::new(Self::model_name(line))
                .font(theme::semibold(theme::BODY))
                .color(t.text);
            ui.label(name);
            ui.label(RichText::new(&line.facts).color(t.muted));
            ui.add_space(theme::ROW_GAP);
        }
    }

    fn row(
        ui: &mut Ui,
        row: &ActivityRow,
        now: i64,
        presses: &Presses<String>,
    ) -> Option<ActivityGo> {
        let kind = row.kind();
        let when = LogRow::when_ago(&row.at, now);
        let go = row.go();
        let icon = if row.repeat {
            Icon::Warning
        } else {
            kind.map_or(Icon::Activity, ActivityKind::icon)
        };
        let tone = if row.repeat {
            Tone::Amber
        } else {
            kind.map_or(Tone::Plain, ActivityKind::tone)
        };
        let what = if row.repeat && !row.text.starts_with("Repeat") {
            Cow::Owned(format!("Repeat · {}", row.text))
        } else {
            Cow::Borrowed(row.text.as_str())
        };
        let shown = LogRow {
            icon,
            tone,
            what,
            when,
            full: &row.detail,
            link: go.is_some(),
            leaves: matches!(go, Some(RowGo::Open(_))),
        }
        .show(ui);
        let clicked = if shown.clicked() {
            go.map(|where_to| match where_to {
                RowGo::Open(url) => ActivityGo::Open(url.to_string()),
                RowGo::Settings => ActivityGo::Settings,
            })
        } else {
            None
        };
        Self::learned_links(ui, row, presses).or(clicked)
    }

    fn learned_links(
        ui: &mut Ui,
        row: &ActivityRow,
        presses: &Presses<String>,
    ) -> Option<ActivityGo> {
        let undo_id = row
            .rev_id
            .as_deref()
            .filter(|id| !id.is_empty() && !row.undone);
        let promote_id = row.promote_id.as_deref().filter(|id| !id.is_empty());
        if undo_id.is_none() && promote_id.is_none() {
            return None;
        }
        let undo = undo_id.map(|rev_id| (rev_id, undo_key(rev_id)));
        let promote = promote_id.map(|rev_id| (rev_id, promote_key(rev_id)));
        let mut action = None;
        ui.horizontal_top(|ui| {
            ui.add_space(LogRow::text_left());
            ui.vertical(|ui| {
                ui.horizontal_wrapped(|ui| {
                    if let Some((rev_id, key)) = &undo {
                        if Self::learned_link(ui, "Undo", presses.is_flying(key)) {
                            action = Some(ActivityGo::UndoLearned((*rev_id).to_string()));
                        }
                    }
                    if let Some((rev_id, key)) = &promote {
                        let waits = presses.is_flying(key);
                        for (label, accept) in [("Move to Every repo", true), ("Dismiss", false)] {
                            if Self::learned_link(ui, label, waits) {
                                action = Some(ActivityGo::PromoteLearned {
                                    rev_id: (*rev_id).to_string(),
                                    accept,
                                });
                            }
                        }
                    }
                });
                for (_, key) in undo.iter().chain(&promote) {
                    toolparts::said(ui, presses.said(key).filter(|said| !said.ok));
                }
            });
        });
        action
    }

    fn learned_link(ui: &mut Ui, label: &str, waits: bool) -> bool {
        widgets::pending(ui, waits, |ui| {
            ui.add_enabled(!waits, |ui: &mut Ui| widgets::link(ui, label, false))
        })
        .clicked()
    }
}
