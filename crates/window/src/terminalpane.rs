use crate::screendialog::{CellMetrics, ScreenDialog};
use crate::sessionkeys::SessionKeys;
use crate::sessions::ScreenSize;
use crate::terminal::{TermSelection, TerminalGo, TerminalState, TerminalTab};
use crate::terminaldata::{TermPos, TerminalSnapshot};
use eframe::egui::{
    containers::Sides, Event, EventFilter, Frame, Key, Label, Margin, Panel, Popup,
    PopupCloseBehavior, Pos2, Rect, RectAlign, RichText, Role, ScrollArea, Sense, Stroke,
    TextStyle, TextWrapMode, Ui, UiBuilder, Vec2, WidgetInfo,
};
use num_traits::ToPrimitive;
use prw_ui::controls;
use prw_ui::icons::Icon;
use prw_ui::tabs::{TabGo, TabLabels, TabStrip};
use prw_ui::theme;
use prw_ui::widgets;
use std::sync::Arc;

const FOLDER_LABEL: &str = "New in folder";

const ALL_KEYS: EventFilter = EventFilter {
    tab: true,
    horizontal_arrows: true,
    vertical_arrows: true,
    escape: true,
};

const NO_TERMINAL: &str = "No terminal open. Press + to open one.";
const NO_FOLDER: &str = "No folder yet. Set a repo's folder in Settings › Repos & rules.";

pub struct TerminalPane<'a> {
    pub state: &'a mut TerminalState,
}

impl TerminalPane<'_> {
    pub fn controls(&mut self, ui: &mut Ui) -> Option<TerminalGo> {
        widgets::icon_button(ui, Icon::CleanUp, "Clear the screen", false)
            .clicked()
            .then_some(TerminalGo::Clear)
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Vec<TerminalGo> {
        let tab_go = self.tab_bar(ui);
        if self.state.current().is_none() {
            self.empty(ui);
            return tab_go.into_iter().collect();
        }
        let exit_go = self
            .state
            .current()
            .and_then(|tab| tab.snapshot.as_ref())
            .and_then(|snap| snap.exited)
            .and_then(|code| self.exited_bar(ui, code));
        let body_go = self.body(ui);
        tab_go.or(exit_go).map_or(body_go, |go| vec![go])
    }

    fn tab_bar(&mut self, ui: &mut Ui) -> Option<TerminalGo> {
        let t = theme::tokens(ui.ctx());
        let marks = self.state.marks();
        let cwd = self
            .state
            .current()
            .map(|tab| TerminalState::display_cwd(&tab.cwd))
            .unwrap_or_default();
        let folder_w = Self::folder_button_width(ui);
        let mut go = None;
        let bar = Frame::new()
            .fill(t.bg)
            .inner_margin(theme::PANE_TIGHT_PAD)
            .show(ui, |ui| {
                let line = theme::ICON_BUTTON.y + 2.0 * theme::TAB_EDGE;
                Sides::new().height(line).shrink_left().truncate().show(
                    ui,
                    |ui| {
                        let mut folder_go = None;
                        let strip_go = TabStrip {
                            tabs: &marks,
                            picked: self.state.picked,
                            dot: None,
                        }
                        .show_with_extra(
                            ui,
                            TabLabels::TERMINAL,
                            folder_w,
                            |ui| {
                                folder_go = self.folder_picker(ui);
                            },
                        );
                        go = folder_go.or(strip_go.map(Self::map_tab_go));
                    },
                    |ui| {
                        if !cwd.is_empty() {
                            ui.label(RichText::new(cwd).color(t.muted));
                        }
                    },
                );
            });
        let rect = bar.response.rect;
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.edge),
        );
        go
    }

    fn map_tab_go(go: TabGo) -> TerminalGo {
        match go {
            TabGo::Pick(at) => TerminalGo::Pick(at),
            TabGo::Hide(at) => TerminalGo::Close(at),
            TabGo::Add => TerminalGo::Add,
        }
    }

    fn folder_button_width(ui: &Ui) -> f32 {
        let t = theme::tokens(ui.ctx());
        let font = TextStyle::Button.resolve(ui.style());
        let text_w = ui
            .painter()
            .layout_no_wrap(FOLDER_LABEL.to_string(), font, t.muted)
            .size()
            .x;
        text_w + theme::ICON + theme::TIGHT_GAP + 14.0
    }

    fn folder_picker(&self, ui: &mut Ui) -> Option<TerminalGo> {
        let t = theme::tokens(ui.ctx());
        let button = widgets::tooltip(
            ui.add(
                controls::flat_chevron_face(FOLDER_LABEL, t)
                    .frame_when_inactive(theme::forced_hover(ui.ctx())),
            ),
            FOLDER_LABEL,
        );
        button.widget_info(|| WidgetInfo::labeled(Role::Button, true, FOLDER_LABEL));
        let mut picked = button.clicked().then_some(TerminalGo::RefreshFolders);
        Popup::from_toggle_button_response(&button)
            .align(RectAlign::BOTTOM_START)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .frame(
                Frame::popup(ui.style())
                    .fill(t.panel)
                    .stroke(Stroke::new(1.0, t.hair)),
            )
            .show(|ui| {
                ui.spacing_mut().item_spacing.y = theme::NO_GAP;
                if self.state.folders.is_empty() {
                    ui.label(RichText::new(NO_FOLDER).color(t.muted));
                    return;
                }
                for folder in &self.state.folders {
                    let row = controls::menu_item(ui, &folder.label);
                    let path_text = TerminalState::display_cwd(&folder.path);
                    let row = widgets::tooltip(row, &path_text);
                    if row.clicked() {
                        picked = Some(TerminalGo::SpawnIn(folder.path.clone()));
                        ui.close();
                    }
                }
            });
        picked
    }

    fn empty(&self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        Frame::new()
            .fill(t.code_bg)
            .inner_margin(theme::CARD_PAD)
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                let text = self.state.error.as_deref().unwrap_or(NO_TERMINAL);
                let colour = if self.state.error.is_some() {
                    t.red
                } else {
                    t.muted
                };
                ui.add_space(theme::SECTION_BREAK);
                ui.vertical_centered(|ui| ui.label(RichText::new(text).color(colour)));
            });
    }

    fn exited_bar(&self, ui: &mut Ui, code: u32) -> Option<TerminalGo> {
        let t = theme::tokens(ui.ctx());
        let picked = self.state.picked;
        let mut go = None;
        Panel::bottom("terminal_exited")
            .min_size(theme::ROW)
            .frame(
                Frame::new()
                    .fill(t.panel)
                    .inner_margin(Margin::symmetric(theme::PANE_PAD, theme::SMALL_MARGIN)),
            )
            .show_separator_line(true)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("Process exited ({code})")).color(t.muted));
                    if controls::box_button(ui, "Restart").clicked() {
                        go = Some(TerminalGo::Restart(picked));
                    }
                    if controls::box_button(ui, "Close").clicked() {
                        go = Some(TerminalGo::Close(picked));
                    }
                });
            });
        go
    }

    fn body(&mut self, ui: &mut Ui) -> Vec<TerminalGo> {
        let t = theme::tokens(ui.ctx());
        let focus_next = std::mem::take(&mut self.state.focus_next);
        let picked = self.state.picked;
        let Some(tab) = self.state.tabs.get_mut(picked) else {
            return Vec::new();
        };
        Frame::new()
            .fill(t.code_bg)
            .inner_margin(theme::PANE_TIGHT_PAD)
            .show(ui, |ui| {
                let metrics = ScreenDialog::cell_metrics(ui);
                let room = ScreenDialog::room_size(ui);
                let size = ScreenSize {
                    cols: room.cols.max(2),
                    rows: room.rows.max(1),
                };
                let resize_go =
                    (size != tab.size).then_some(TerminalGo::Resize { id: tab.id, size });
                if let Some(why) = &tab.failed {
                    ui.label(RichText::new(why).color(t.red));
                }
                let Some(snapshot) = tab.snapshot.as_ref().map(Arc::clone) else {
                    ui.label(RichText::new("Starting shell\u{2026}").color(t.muted));
                    return resize_go.into_iter().collect();
                };
                let gos = Self::screen_scroll(ui, tab, &snapshot, metrics, focus_next);
                if gos.is_empty() {
                    resize_go.into_iter().collect()
                } else {
                    gos
                }
            })
            .inner
    }

    fn screen_scroll(
        ui: &mut Ui,
        tab: &mut TerminalTab,
        snapshot: &TerminalSnapshot,
        metrics: CellMetrics,
        focus_next: bool,
    ) -> Vec<TerminalGo> {
        let t = theme::tokens(ui.ctx());
        let count = snapshot.rows.len();
        let height =
            (count.to_f32().unwrap_or_default() * metrics.height).max(ui.available_height());
        let mut area = ScrollArea::vertical()
            .id_salt(("terminal_scroll", tab.id))
            .stick_to_bottom(true)
            .auto_shrink([false, false]);
        if std::mem::take(&mut tab.snap_bottom) {
            area = area.vertical_scroll_offset(height);
        }
        let mut origin = Pos2::ZERO;
        let shown = area.show_viewport(ui, |ui, viewport| {
            ui.set_height(height);
            let top = ui.max_rect().min;
            origin = top;
            let width = ui.available_width();
            Self::paint_selection(ui, tab.selection, snapshot, top, metrics);
            for index in ScreenDialog::in_view(viewport, metrics.height, count) {
                let down = index.to_f32().unwrap_or_default() * metrics.height;
                let place = Rect::from_min_size(
                    top + Vec2::new(0.0, down),
                    Vec2::new(width, metrics.height),
                );
                let row = &snapshot.rows[index];
                if !row.is_empty() {
                    ui.scope_builder(UiBuilder::new().max_rect(place), |ui| {
                        let job = ScreenDialog::job(row, false, t);
                        ui.add(Label::new(job).wrap_mode(TextWrapMode::Extend));
                    });
                }
            }
            if ui.memory(|m| m.has_focus(TerminalState::input_id()))
                && snapshot.exited.is_none()
                && snapshot.cursor.visible
            {
                let cx = top.x + f32::from(snapshot.cursor.col) * metrics.width;
                let cy = top.y + snapshot.cursor.row.to_f32().unwrap_or_default() * metrics.height;
                let cursor_rect = Rect::from_min_size(
                    Pos2::new(cx, cy),
                    Vec2::new(metrics.width, metrics.height),
                );
                ui.painter()
                    .rect_filled(cursor_rect, 0.0, t.blue.gamma_multiply(0.75));
            }
        });
        Self::handle_interaction(
            ui,
            tab,
            snapshot,
            shown.inner_rect,
            origin,
            metrics,
            focus_next,
        )
    }

    fn paint_selection(
        ui: &Ui,
        selection: Option<TermSelection>,
        snapshot: &TerminalSnapshot,
        top: Pos2,
        metrics: CellMetrics,
    ) {
        let Some(selection) = selection else {
            return;
        };
        let range = selection.ordered();
        if range.from == range.to || snapshot.rows.is_empty() {
            return;
        }
        let fill = theme::selected_fill(ui.ctx());
        let last_row = range.to.row.min(snapshot.rows.len().saturating_sub(1));
        for row_idx in range.from.row..=last_row {
            let line_len = snapshot.rows[row_idx]
                .iter()
                .map(|r| r.text.chars().count())
                .sum::<usize>();
            let start = if row_idx == range.from.row {
                range.from.col.min(line_len)
            } else {
                0
            };
            let end = if row_idx == range.to.row {
                range.to.col.min(line_len)
            } else {
                line_len
            };
            if start < end {
                let x0 = top.x + start.to_f32().unwrap_or_default() * metrics.width;
                let x1 = top.x + end.to_f32().unwrap_or_default() * metrics.width;
                let y = top.y + row_idx.to_f32().unwrap_or_default() * metrics.height;
                let rect = Rect::from_min_max(Pos2::new(x0, y), Pos2::new(x1, y + metrics.height));
                ui.painter().rect_filled(rect, 0.0, fill);
            }
        }
    }

    fn handle_interaction(
        ui: &mut Ui,
        tab: &mut TerminalTab,
        snapshot: &TerminalSnapshot,
        rect: Rect,
        origin: Pos2,
        metrics: CellMetrics,
        focus_next: bool,
    ) -> Vec<TerminalGo> {
        let id = TerminalState::input_id();
        let response = ui.interact(rect, id, Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::labeled(Role::Terminal, true, "Terminal"));
        if focus_next || response.clicked() || response.drag_started() {
            ui.memory_mut(|memory| memory.request_focus(id));
        }
        let pos_of = |pointer: Pos2| -> TermPos {
            let col = ((pointer.x - origin.x) / metrics.width)
                .max(0.0)
                .floor()
                .to_usize()
                .unwrap_or(0);
            let row = ((pointer.y - origin.y) / metrics.height)
                .max(0.0)
                .floor()
                .to_usize()
                .unwrap_or(0);
            TermPos { row, col }
        };
        if response.drag_started() {
            if let Some(pointer) = response.interact_pointer_pos() {
                let start = pos_of(pointer);
                tab.selection = Some(TermSelection { start, end: start });
            }
        } else if response.dragged() {
            if let (Some(pointer), Some(sel)) =
                (response.interact_pointer_pos(), &mut tab.selection)
            {
                sel.end = pos_of(pointer);
            }
        } else if response.clicked() {
            tab.selection = None;
        }
        if !ui.memory(|memory| memory.has_focus(id)) {
            return Vec::new();
        }
        if snapshot.exited.is_some() {
            return Self::copy_only_events(ui, tab, snapshot)
                .into_iter()
                .collect();
        }
        ui.memory_mut(|memory| memory.set_focus_lock_filter(id, ALL_KEYS));
        Self::consume_keys(ui, tab, snapshot)
    }

    fn copy_only_events(
        ui: &Ui,
        tab: &mut TerminalTab,
        snapshot: &TerminalSnapshot,
    ) -> Option<TerminalGo> {
        let mut go = None;
        ui.ctx().input_mut(|input| {
            input.events.retain(|event| {
                if matches!(event, Event::Copy) {
                    if let Some(text) = tab.selection.and_then(|sel| sel.extract(snapshot)) {
                        go = Some(TerminalGo::Copy(text));
                        tab.selection = None;
                    }
                    false
                } else {
                    true
                }
            });
        });
        go
    }

    fn consume_keys(
        ui: &Ui,
        tab: &mut TerminalTab,
        snapshot: &TerminalSnapshot,
    ) -> Vec<TerminalGo> {
        let mut gos = Vec::new();
        let mut out = String::new();
        let flush = |out: &mut String, gos: &mut Vec<TerminalGo>| {
            if !out.is_empty() {
                gos.push(TerminalGo::Write {
                    id: tab.id,
                    bytes: std::mem::take(out).into_bytes(),
                });
            }
        };
        let mut surrender = false;
        ui.ctx().input_mut(|input| {
            let copy_as_sigint = input.modifiers.ctrl && !input.modifiers.mac_cmd;
            input.events.retain(|event| {
                if Self::is_escape_focus(event) {
                    surrender = true;
                    return false;
                }
                if matches!(event, Event::Copy) {
                    if let Some(text) = tab.selection.and_then(|sel| sel.extract(snapshot)) {
                        flush(&mut out, &mut gos);
                        gos.push(TerminalGo::Copy(text));
                        tab.selection = None;
                        return false;
                    }
                    if copy_as_sigint || !cfg!(target_os = "macos") {
                        out.push('\x03');
                        return false;
                    }
                    return true;
                }
                if Self::is_clear_shortcut(event) {
                    flush(&mut out, &mut gos);
                    gos.push(TerminalGo::Clear);
                    return false;
                }
                if let Event::Paste(text) = event {
                    if snapshot.bracketed_paste {
                        out.push_str("\x1b[200~");
                        out.push_str(text);
                        out.push_str("\x1b[201~");
                    } else {
                        out.push_str(text);
                    }
                    return false;
                }
                if SessionKeys::takes(event) {
                    out.push_str(&SessionKeys::of(std::slice::from_ref(event)));
                    return false;
                }
                true
            });
        });
        if surrender {
            ui.ctx()
                .memory_mut(|memory| memory.surrender_focus(TerminalState::input_id()));
        }
        flush(&mut out, &mut gos);
        gos
    }

    fn is_escape_focus(event: &Event) -> bool {
        let Event::Key {
            key: Key::Escape,
            pressed: true,
            modifiers,
            ..
        } = event
        else {
            return false;
        };
        modifiers.shift && !modifiers.command && !modifiers.ctrl && !modifiers.alt
    }

    fn is_clear_shortcut(event: &Event) -> bool {
        let Event::Key {
            key: Key::K,
            pressed: true,
            modifiers,
            ..
        } = event
        else {
            return false;
        };
        (modifiers.command && !modifiers.ctrl) || (modifiers.ctrl && modifiers.shift)
    }
}
