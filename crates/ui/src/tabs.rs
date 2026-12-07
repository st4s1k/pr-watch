use crate::controls;
use crate::icons::Icon;
use crate::theme;
use crate::widgets;
use egui::{Popup, Pos2, RichText, Sense, Stroke, Ui, Vec2};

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

    fn paint(self, ui: &mut Ui) {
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
            TabMark::Stopped | TabMark::None => {}
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabGo {
    Pick(usize),
    Hide(usize),
    Add,
    Extra(usize),
}

pub struct AddButton<'a> {
    pub extra: &'a [&'a str],
}

impl AddButton<'_> {
    pub fn show(&self, ui: &mut Ui) -> Option<TabGo> {
        let plus = widgets::icon_button(ui, Icon::Plus, "New chat", false);
        if self.extra.is_empty() {
            return plus.clicked().then_some(TabGo::Add);
        }
        Popup::menu(&plus)
            .show(|ui| {
                let mut go = controls::menu_item(ui, "New chat")
                    .clicked()
                    .then_some(TabGo::Add);
                for (at, kind) in self.extra.iter().enumerate() {
                    if controls::menu_item(ui, kind).clicked() {
                        go = Some(TabGo::Extra(at));
                    }
                }
                go
            })
            .and_then(|shown| shown.inner)
    }
}

pub struct TabStrip<'a> {
    pub tabs: &'a [(String, TabMark)],
    pub picked: usize,
    pub extra: &'a [&'a str],
}

impl TabStrip<'_> {
    pub fn show(&self, ui: &mut Ui) -> Option<TabGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::TIGHT_GAP;
            for (at, (title, mark)) in self.tabs.iter().enumerate() {
                mark.paint(ui);
                let ink = if at != self.picked && mark.is_dim() {
                    t.faint
                } else {
                    t.text
                };
                if ui
                    .selectable_label(at == self.picked, RichText::new(title).color(ink))
                    .clicked()
                {
                    go = Some(TabGo::Pick(at));
                }
                if widgets::icon_button(ui, Icon::Cross, &format!("Hide {title}"), false).clicked()
                {
                    go = Some(TabGo::Hide(at));
                }
                ui.add_space(theme::SMALL_GAP);
            }
            go = AddButton { extra: self.extra }.show(ui).or(go);
        });
        go
    }
}
