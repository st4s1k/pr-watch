use crate::icons::Icon;
use crate::tabs::{TabGo, TabLabels, TabMark, TabStrip, Washes};
use crate::theme;
use crate::widgets;
use egui::{Frame, Popup, PopupCloseBehavior, RectAlign, Response, Stroke, Ui, Vec2};

pub struct TabList<'a> {
    pub strip: &'a TabStrip<'a>,
    pub news: Option<TabMark>,
    pub labels: TabLabels<'a>,
}

impl TabList<'_> {
    pub fn show(&self, ui: &mut Ui) -> Option<TabGo> {
        let button = widgets::icon_button(ui, Icon::Down, self.labels.more, false);
        self.news_dot(ui, &button);
        let t = theme::tokens(ui.ctx());
        Popup::from_toggle_button_response(&button)
            .align(RectAlign::BOTTOM_END)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .frame(
                Frame::popup(ui.style())
                    .fill(t.panel)
                    .stroke(Stroke::new(1.0, t.hair)),
            )
            .show(|ui| self.rows(ui))
            .and_then(|list| list.inner)
    }

    fn news_dot(&self, ui: &Ui, button: &Response) {
        let t = theme::tokens(ui.ctx());
        let colour = match self.news {
            Some(TabMark::Waits) => t.amber_mark,
            Some(_) => t.blue_mark,
            None => return,
        };
        let inset = Vec2::new(-theme::TAB_NEWS_INSET, theme::TAB_NEWS_INSET);
        widgets::dot(ui, button.rect.right_top() + inset, colour);
    }

    fn rows(&self, ui: &mut Ui) -> Option<TabGo> {
        ui.spacing_mut().item_spacing.y = theme::NO_GAP;
        let around = 2.0 * theme::TAB_EDGE + theme::MARK_BOX + theme::ICON_BUTTON.x;
        let width = self
            .strip
            .tabs
            .iter()
            .map(|(title, _)| TabStrip::name_width(ui, title))
            .fold(theme::TAB_LIST_WIDTH - around, f32::max);
        let washes = Washes::unedged(
            crate::theme::tokens(ui.ctx()),
            ui.visuals(),
            crate::theme::window_focused(ui.ctx()),
        );
        let mut go = None;
        for (at, (title, _)) in self.strip.tabs.iter().enumerate() {
            let label = format!("Open {title}");
            go = self
                .strip
                .entry(ui, at, &label, self.labels.close_verb, width, washes)
                .or(go);
        }
        if matches!(go, Some(TabGo::Pick(_))) {
            ui.close();
        }
        go
    }
}
