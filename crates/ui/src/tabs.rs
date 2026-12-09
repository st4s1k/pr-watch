use crate::controls;
use crate::icons::Icon;
use crate::tablist::TabList;
use crate::theme;
use crate::widgets;
use egui::{
    Align, Align2, Color32, Frame, Layout, Pos2, Response, Role, Sense, Stroke, TextStyle, Ui,
    Vec2, Visuals, WidgetInfo,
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

    fn paint(self, ui: &mut Ui, idle: Option<Color32>) {
        let t = theme::tokens(ui.ctx());
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(theme::MARK_BOX), Sense::hover());
        let c = rect.center();
        match self {
            TabMark::Waits => widgets::dot(ui, c, t.amber),
            TabMark::Unread => widgets::dot(ui, c, t.blue),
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
                widgets::dot(ui, c, t.faint);
                let half = Vec2::splat(theme::TAB_STRIKE);
                ui.painter()
                    .line_segment([c - half, c + half], Stroke::new(1.0, t.faint));
            }
            TabMark::Stopped | TabMark::None => {
                if let Some(colour) = idle {
                    widgets::dot(ui, c, colour);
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
    fn of_tab(visuals: &Visuals) -> Washes {
        let hovered = visuals.widgets.hovered;
        Washes {
            picked: Wash {
                fill: visuals.selection.bg_fill,
                edge: visuals.selection.stroke.color,
            },
            hover: Wash {
                fill: hovered.bg_fill,
                edge: hovered.bg_stroke.color,
            },
        }
    }

    pub(crate) fn unedged(visuals: &Visuals) -> Washes {
        let mut washes = Washes::of_tab(visuals);
        washes.picked.edge = Color32::TRANSPARENT;
        washes.hover.edge = Color32::TRANSPARENT;
        washes
    }
}

pub struct TabStrip<'a> {
    pub tabs: &'a [(String, TabMark)],
    pub picked: usize,
    pub dot: Option<(usize, Color32)>,
}

impl TabStrip<'_> {
    pub fn show(&self, ui: &mut Ui) -> Option<TabGo> {
        let widths: Vec<f32> = self
            .tabs
            .iter()
            .map(|(title, _)| Self::box_width(ui, title))
            .collect();
        let shown = self.shown(&widths, ui.available_width());
        let mut go = None;
        ui.horizontal(|ui| {
            ui.set_min_height(theme::ICON_BUTTON.y + 2.0 * theme::TAB_EDGE);
            ui.spacing_mut().item_spacing.x = theme::TIGHT_GAP;
            for &at in &shown {
                go = self.tab_box(ui, at).or(go);
            }
            if widgets::icon_button(ui, Icon::Plus, "New chat", false).clicked() {
                go = Some(TabGo::Add);
            }
            if shown.len() < self.tabs.len() {
                let news = self.hidden_news(&shown);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    go = TabList { strip: self, news }.show(ui).or(go);
                });
            }
        });
        go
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

    fn tab_box(&self, ui: &mut Ui, at: usize) -> Option<TabGo> {
        let title = &self.tabs[at].0;
        let width = Self::name_width(ui, title);
        let washes = Washes::of_tab(ui.visuals());
        self.entry(ui, at, title, width, washes)
    }

    pub(crate) fn entry(
        &self,
        ui: &mut Ui,
        at: usize,
        label: &str,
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
                mark.paint(ui, own.map(|(_, colour)| colour));
                let mut go = None;
                if Self::name(ui, title, label, name_width, ink, on).clicked() {
                    go = Some(TabGo::Pick(at));
                }
                if controls::close_mark(ui, &format!("Hide {title}")).clicked() {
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

    fn name(ui: &mut Ui, title: &str, label: &str, width: f32, ink: Color32, on: bool) -> Response {
        let size = Vec2::new(width, theme::ICON_BUTTON.y);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), on, label));
        let font = TextStyle::Button.resolve(ui.style());
        ui.painter()
            .text(rect.left_center(), Align2::LEFT_CENTER, title, font, ink);
        response
    }
}
