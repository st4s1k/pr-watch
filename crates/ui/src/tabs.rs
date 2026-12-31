use crate::controls;
use crate::icons::Icon;
use crate::splitrow::SplitRow;
use crate::tablist::TabList;
use crate::theme::{self, Palette};
use crate::widgets;
use egui::{
    Align, Color32, Frame, Layout, Margin, Pos2, Rect, Response, Role, ScrollArea, Sense, Stroke,
    TextStyle, Ui, Vec2, Visuals, WidgetInfo,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabMark {
    None,
    Waits,
    Unread,
    Working,
    Stopped,
    Ended,
}

impl TabMark {
    pub fn of(waits: bool, unread: bool, busy: bool, state: &str) -> TabMark {
        if waits {
            TabMark::Waits
        } else if unread {
            TabMark::Unread
        } else if busy {
            TabMark::Working
        } else if state == "ended" {
            TabMark::Ended
        } else if state == "stopped" {
            TabMark::Stopped
        } else {
            TabMark::None
        }
    }

    pub fn is_dim(self) -> bool {
        matches!(self, TabMark::Stopped | TabMark::Ended)
    }

    fn paint(self, ui: &mut Ui, idle: Option<Color32>, on: bool) {
        let t = theme::tokens(ui.ctx());
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(theme::MARK_BOX), Sense::hover());
        let c = rect.center();
        let paint_dot = |colour| {
            if on {
                widgets::raw_dot(ui, c, colour);
            } else {
                widgets::dot(ui, c, colour);
            }
        };
        match self {
            TabMark::Waits => paint_dot(t.amber_mark),
            TabMark::Unread => paint_dot(t.blue_mark),
            TabMark::Working => {
                for step in [-1.0, 0.0, 1.0] {
                    ui.painter().circle_filled(
                        Pos2::new(c.x + step * theme::TAB_DOT_GAP, c.y),
                        theme::TAB_DOT,
                        t.muted,
                    );
                }
            }
            TabMark::Ended => {
                paint_dot(t.guide);
                let half = Vec2::splat(theme::TAB_STRIKE);
                ui.painter()
                    .line_segment([c - half, c + half], Stroke::new(1.0, t.guide));
            }
            TabMark::Stopped | TabMark::None => {
                if let Some(colour) = idle {
                    paint_dot(colour);
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabGo {
    Pick(usize),
    Hide(usize),
    Add,
}

#[derive(Clone, Copy)]
pub(crate) struct Wash {
    fill: Color32,
    edge: Color32,
}

#[derive(Clone, Copy)]
pub(crate) struct Washes {
    picked: Wash,
    hover: Wash,
}

impl Washes {
    fn of_tab(t: &Palette, visuals: &Visuals, active: bool) -> Washes {
        if !active {
            let hover = if theme::is_dark(t) {
                let hovered = visuals.widgets.hovered;
                Wash {
                    fill: hovered.bg_fill,
                    edge: hovered.bg_stroke.color,
                }
            } else {
                Wash {
                    fill: t.hover,
                    edge: t.edge,
                }
            };
            return Washes {
                picked: Wash {
                    fill: t.inactive_picked(),
                    edge: t.edge,
                },
                hover,
            };
        }
        if theme::is_dark(t) {
            let hovered = visuals.widgets.hovered;
            Washes {
                picked: Wash {
                    fill: t.picked,
                    edge: t.raised_edge,
                },
                hover: Wash {
                    fill: hovered.bg_fill,
                    edge: hovered.bg_stroke.color,
                },
            }
        } else {
            Washes {
                picked: Wash {
                    fill: t.panel,
                    edge: t.edge,
                },
                hover: Wash {
                    fill: t.hover,
                    edge: t.edge,
                },
            }
        }
    }

    pub(crate) fn unedged(t: &Palette, visuals: &Visuals, active: bool) -> Washes {
        Washes {
            picked: Wash {
                fill: if active {
                    t.picked
                } else {
                    t.inactive_picked()
                },
                edge: Color32::TRANSPARENT,
            },
            hover: Wash {
                fill: visuals.widgets.hovered.bg_fill,
                edge: Color32::TRANSPARENT,
            },
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TabLabels<'a> {
    pub add: &'a str,
    pub close_verb: &'a str,
    pub more: &'a str,
}

impl TabLabels<'static> {
    pub const CHAT: Self = Self {
        add: "New chat",
        close_verb: "Hide",
        more: "More chats",
    };
    pub const TERMINAL: Self = Self {
        add: "New terminal",
        close_verb: "Close",
        more: "More terminals",
    };
}

pub struct TabStrip<'a> {
    pub tabs: &'a [(String, TabMark)],
    pub picked: usize,
    pub dot: Option<(usize, Color32)>,
}

impl TabStrip<'_> {
    pub fn show(&self, ui: &mut Ui) -> Option<TabGo> {
        self.show_enabled(ui, true)
    }

    pub fn show_enabled(&self, ui: &mut Ui, add_enabled: bool) -> Option<TabGo> {
        self.show_inner(ui, TabLabels::CHAT, 0.0, |_| {}, add_enabled)
    }

    pub fn show_with_extra(
        &self,
        ui: &mut Ui,
        labels: TabLabels<'_>,
        extra_w: f32,
        extra: impl FnOnce(&mut Ui),
    ) -> Option<TabGo> {
        self.show_inner(ui, labels, extra_w, extra, true)
    }

    fn show_inner(
        &self,
        ui: &mut Ui,
        labels: TabLabels<'_>,
        extra_w: f32,
        extra: impl FnOnce(&mut Ui),
        add_enabled: bool,
    ) -> Option<TabGo> {
        let avail = ui.available_width().max(0.0);
        let extra_take = if extra_w > 0.0 {
            extra_w + theme::TIGHT_GAP
        } else {
            0.0
        };
        let strip_avail = (avail - extra_take).max(0.0);
        let widths: Vec<f32> = self
            .tabs
            .iter()
            .map(|(title, _)| Self::box_width(ui, title))
            .collect();
        let shown = self.shown(&widths, strip_avail);
        let has_more = shown.len() < self.tabs.len();
        let right_w = if has_more {
            SplitRow::icon_button_w()
        } else {
            0.0
        };
        let gap = if has_more {
            theme::TIGHT_GAP
        } else {
            theme::NO_GAP
        };
        let left_avail = if has_more {
            (strip_avail - right_w - gap).max(0.0)
        } else {
            strip_avail
        };
        let chrome = 2.0 * theme::TAB_EDGE + theme::MARK_BOX + theme::ICON_BUTTON.x;
        let single_cap = (shown.len() == 1)
            .then(|| (left_avail - theme::ICON_BUTTON.x - theme::TIGHT_GAP - chrome).max(0.0));
        let (left_go, right_go) = SplitRow::single(right_w)
            .gap(gap)
            .min_height(theme::ICON_BUTTON.y + 2.0 * theme::TAB_EDGE)
            .show(
                ui,
                |ui| {
                    ui.spacing_mut().item_spacing.x = theme::TIGHT_GAP;
                    let mut go = None;
                    for &at in &shown {
                        go = self.tab_box(ui, at, single_cap, labels.close_verb).or(go);
                    }
                    if ui
                        .add_enabled_ui(add_enabled, |ui| {
                            widgets::icon_button(ui, Icon::Plus, labels.add, false)
                        })
                        .inner
                        .clicked()
                    {
                        go = Some(TabGo::Add);
                    }
                    extra(ui);
                    go
                },
                |ui| {
                    if has_more {
                        let news = self.hidden_news(&shown);
                        TabList {
                            strip: self,
                            news,
                            labels,
                        }
                        .show(ui)
                    } else {
                        None
                    }
                },
            );
        right_go.or(left_go)
    }

    pub fn shown(&self, widths: &[f32], room: f32) -> Vec<usize> {
        let button = theme::TIGHT_GAP + theme::ICON_BUTTON.x;
        let takes = |at: usize| widths[at] + theme::TIGHT_GAP;
        let all: f32 = (0..widths.len()).map(takes).sum();
        if all + theme::ICON_BUTTON.x <= room {
            return (0..widths.len()).collect();
        }
        let room = room - theme::ICON_BUTTON.x - button;
        let mut used = 0.0;
        let mut shown: Vec<usize> = (0..widths.len())
            .take_while(|&at| {
                used += takes(at);
                used <= room
            })
            .collect();
        if self.picked < widths.len() && !shown.contains(&self.picked) {
            let mut used: f32 = shown.iter().map(|&at| takes(at)).sum();
            while used + takes(self.picked) > room {
                let Some(last) = shown.pop() else { break };
                used -= takes(last);
            }
            shown.push(self.picked);
        }
        shown
    }

    pub fn hidden_news(&self, shown: &[usize]) -> Option<TabMark> {
        [TabMark::Waits, TabMark::Unread].into_iter().find(|news| {
            self.tabs
                .iter()
                .enumerate()
                .any(|(at, (_, mark))| mark == news && !shown.contains(&at))
        })
    }

    pub(crate) fn name_width(ui: &Ui, title: &str) -> f32 {
        let font = TextStyle::Button.resolve(ui.style());
        ui.painter()
            .layout_no_wrap(title.to_string(), font, theme::tokens(ui.ctx()).text)
            .size()
            .x
    }

    fn box_width(ui: &Ui, title: &str) -> f32 {
        2.0 * theme::TAB_EDGE + theme::MARK_BOX + Self::name_width(ui, title) + theme::ICON_BUTTON.x
    }

    fn tab_box(&self, ui: &mut Ui, at: usize, cap: Option<f32>, close_verb: &str) -> Option<TabGo> {
        let title = &self.tabs[at].0;
        let natural = Self::name_width(ui, title);
        let width = cap.map_or(natural, |max| natural.min(max));
        let washes = Washes::of_tab(
            theme::tokens(ui.ctx()),
            ui.visuals(),
            theme::window_focused(ui.ctx()),
        );
        self.entry(ui, at, title, close_verb, width, washes)
    }

    pub(crate) fn entry(
        &self,
        ui: &mut Ui,
        at: usize,
        label: &str,
        close_verb: &str,
        name_width: f32,
        washes: Washes,
    ) -> Option<TabGo> {
        let (title, mark) = &self.tabs[at];
        let on = at == self.picked;
        let t = theme::tokens(ui.ctx());
        let ink = if !on && mark.is_dim() {
            t.faint
        } else {
            t.text
        };
        let own = self.dot.filter(|(own, _)| *own == at);
        let mut face = Frame::new()
            .corner_radius(theme::corner())
            .stroke(Stroke::new(theme::TAB_EDGE, Color32::TRANSPARENT))
            .begin(ui);
        let size = Vec2::new(
            theme::MARK_BOX + name_width + theme::ICON_BUTTON.x,
            theme::ICON_BUTTON.y,
        );
        let go = face
            .content_ui
            .allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = theme::NO_GAP;
                mark.paint(ui, own.map(|(_, colour)| colour), on);
                let mut go = None;
                if TabStrip::tab_name(
                    ui,
                    title,
                    label,
                    Vec2::new(name_width, theme::ICON_BUTTON.y),
                    ink,
                    on,
                    false,
                )
                .clicked()
                {
                    go = Some(TabGo::Pick(at));
                }
                if controls::close_mark(ui, &format!("{close_verb} {title}")).clicked() {
                    go = Some(TabGo::Hide(at));
                }
                go
            })
            .inner;
        let rect = face.content_ui.min_rect().expand(theme::TAB_EDGE);
        let wash = if on {
            Some(washes.picked)
        } else if ui.rect_contains_pointer(rect) || theme::forced_hover(ui.ctx()) {
            Some(washes.hover)
        } else {
            None
        };
        if let Some(Wash { fill, edge }) = wash {
            face.frame.fill = fill;
            face.frame.stroke.color = edge;
        }
        face.end(ui);
        go
    }

    pub(crate) fn tab_name(
        ui: &mut Ui,
        title: &str,
        label: &str,
        size: Vec2,
        ink: Color32,
        on: bool,
        always_tip: bool,
    ) -> Response {
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), on, label));
        let font = TextStyle::Button.resolve(ui.style());
        let galley = widgets::truncated(ui, title, font, ink, size.x);
        let cut = galley.elided;
        let painter = ui.painter_at(rect.intersect(ui.clip_rect()));
        painter.galley(
            Pos2::new(rect.left(), rect.center().y - galley.size().y / 2.0),
            galley,
            ink,
        );
        widgets::focus_if(ui, &response, rect, theme::corner());
        if always_tip || cut {
            widgets::tooltip(response, title)
        } else {
            response
        }
    }
}

pub struct TabRail<'a> {
    pub tabs: &'a [(String, TabMark)],
    pub picked: usize,
    pub dot: Option<(usize, Color32)>,
}

impl TabRail<'_> {
    pub fn show(&self, ui: &mut Ui) -> Option<TabGo> {
        self.show_enabled(ui, true)
    }

    pub fn show_enabled(&self, ui: &mut Ui, add_enabled: bool) -> Option<TabGo> {
        self.show_with_labels(ui, TabLabels::CHAT, add_enabled)
    }

    pub fn show_with_labels(
        &self,
        ui: &mut Ui,
        labels: TabLabels<'_>,
        add_enabled: bool,
    ) -> Option<TabGo> {
        Frame::new()
            .inner_margin(Margin::symmetric(theme::SMALL_MARGIN, theme::ROW_MARGIN))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = theme::TIGHT_GAP;
                let add_h = theme::TAB_RAIL_ROW + theme::ROW_GAP;
                let max_list_h = (ui.available_height() - add_h).max(theme::TAB_RAIL_ROW);
                let mut go = ScrollArea::vertical()
                    .id_salt("tab_rail")
                    .auto_shrink([false, true])
                    .max_height(max_list_h)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = theme::TIGHT_GAP;
                        let mut picked = None;
                        for at in 0..self.tabs.len() {
                            picked = self.row(ui, at, labels.close_verb).or(picked);
                        }
                        picked
                    })
                    .inner;
                ui.add_space(theme::ROW_GAP);
                let added = ui
                    .add_enabled_ui(add_enabled, |ui| Self::add_row(ui, labels.add))
                    .inner;
                if added {
                    go = Some(TabGo::Add);
                }
                go
            })
            .inner
    }

    fn row(&self, ui: &mut Ui, at: usize, close_verb: &str) -> Option<TabGo> {
        let (title, mark) = &self.tabs[at];
        let on = at == self.picked;
        let t = theme::tokens(ui.ctx());
        let ink = if !on && mark.is_dim() {
            t.faint
        } else {
            t.text
        };
        let own = self.dot.filter(|(own, _)| *own == at);
        let washes = Washes::of_tab(t, ui.visuals(), theme::window_focused(ui.ctx()));
        let row_w = ui.available_width().max(0.0);
        let row_rect = Rect::from_min_size(ui.cursor().min, Vec2::new(row_w, theme::TAB_RAIL_ROW));
        let hovered = ui.rect_contains_pointer(row_rect) || theme::forced_hover(ui.ctx());
        let show_close = on || hovered;
        let wash = if on {
            Some(washes.picked)
        } else if hovered {
            Some(washes.hover)
        } else {
            None
        };
        let (fill, edge) = wash.map_or((Color32::TRANSPARENT, Color32::TRANSPARENT), |w| {
            (w.fill, w.edge)
        });
        let inner_w = (row_w - 2.0 * theme::TAB_EDGE).max(0.0);
        let inner_h = (theme::TAB_RAIL_ROW - 2.0 * theme::TAB_EDGE).max(theme::ICON_BUTTON.y);
        let close_w = if show_close {
            theme::ICON_BUTTON.x
        } else {
            0.0
        };
        let lead = f32::from(theme::ROW_MARGIN);
        let name_w = (inner_w - lead - theme::MARK_BOX - close_w).max(0.0);
        Frame::new()
            .corner_radius(theme::corner())
            .fill(fill)
            .stroke(Stroke::new(theme::TAB_EDGE, edge))
            .show(ui, |ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(inner_w, inner_h),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = theme::NO_GAP;
                        ui.add_space(lead);
                        mark.paint(ui, own.map(|(_, colour)| colour), on);
                        let mut go = None;
                        if TabStrip::tab_name(
                            ui,
                            title,
                            title,
                            Vec2::new(name_w, inner_h),
                            ink,
                            on,
                            true,
                        )
                        .clicked()
                        {
                            go = Some(TabGo::Pick(at));
                        }
                        if show_close
                            && controls::close_mark(ui, &format!("{close_verb} {title}")).clicked()
                        {
                            go = Some(TabGo::Hide(at));
                        }
                        go
                    },
                )
                .inner
            })
            .inner
    }

    fn add_row(ui: &mut Ui, label: &str) -> bool {
        let t = theme::tokens(ui.ctx());
        let row_w = ui.available_width().max(0.0);
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(row_w, theme::TAB_RAIL_ROW), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
        let hovered = response.hovered() && ui.is_enabled();
        if hovered {
            let washes = Washes::of_tab(t, ui.visuals(), theme::window_focused(ui.ctx()));
            ui.painter()
                .rect_filled(rect, theme::corner(), washes.hover.fill);
        }
        let ink = if !ui.is_enabled() {
            t.faint
        } else if hovered {
            t.text
        } else {
            t.muted
        };
        let lead = f32::from(theme::ROW_MARGIN) + theme::TAB_EDGE;
        let icon_rect = Rect::from_center_size(
            Pos2::new(rect.left() + lead + theme::MARK_BOX / 2.0, rect.center().y),
            Vec2::splat(theme::ICON - 2.0),
        );
        Icon::Plus.paint(ui, icon_rect, ink);
        let text_left = rect.left() + lead + theme::MARK_BOX;
        let text_w = (rect.right() - text_left - lead).max(0.0);
        let font = TextStyle::Button.resolve(ui.style());
        let galley = widgets::truncated(ui, label, font, ink, text_w);
        ui.painter().galley(
            Pos2::new(text_left, rect.center().y - galley.size().y / 2.0),
            galley,
            ink,
        );
        widgets::focus_if(ui, &response, rect, theme::corner());
        response.clicked()
    }
}
