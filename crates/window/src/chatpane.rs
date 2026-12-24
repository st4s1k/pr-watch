use crate::chatstate::ChatUse;
use crate::chattabs::ChatTabs;
use crate::chattabview::ChatTabView;
use crate::draftrow::DraftGo;
use crate::framelayout::ChatTabSide;
use crate::panelgrip::PanelGrip;
use crate::sessions::Watch;
use eframe::egui::{
    CentralPanel, Frame, Panel, Pos2, Rect, RectAlign, RichText, Role, Sense, Shape, TextStyle, Ui,
    Vec2, WidgetInfo,
};
use prw_ui::buttonpopup::ButtonPopup;
use prw_ui::icons::Icon;
use prw_ui::surface::Held;
use prw_ui::tabs::{TabGo, TabRail, TabStrip};
use prw_ui::theme;
use prw_ui::widgets;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum ChatGo {
    Open(ChatUse),
    Pick(usize),
    Hide(usize),
    Add,
    TabSide(ChatTabSide),
    TabWidth(f32),
    AskClear,
    Clear,
    Send,
    Say(String),
    Again,
    Stop,
    Undo(i64),
    Card(i64, String),
    Widget(i64, String),
    WidgetWrite(i64, String, Held),
    CloseWidget(i64),
    Round(String, serde_json::Value),
    Terminal(Watch),
    Draft(DraftGo),
    Files,
    Model(String, String),
    File(PathBuf),
    #[cfg(feature = "dev")]
    DevChat,
}

pub struct ChatPane<'a> {
    pub tabs: &'a mut ChatTabs,
    pub draft_on: bool,
    pub tab_side: ChatTabSide,
    pub tab_width: f32,
}

impl ChatPane<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> Option<ChatGo> {
        crate::profile_fn!();
        let marks = self.tabs.marks();
        #[cfg(feature = "dev")]
        let dot = self
            .tabs
            .dev_chat_at()
            .map(|at| (at, theme::tokens(ui.ctx()).violet));
        #[cfg(not(feature = "dev"))]
        let dot = None;
        let opening = self.tabs.is_opening();
        let avail = ui.available_width();
        let effective = if avail < theme::CHAT_VERTICAL_MIN {
            ChatTabSide::Top
        } else {
            self.tab_side
        };
        if marks.len() >= 2 && effective != ChatTabSide::Top {
            return self.vertical_ui(ui, effective, &marks, dot, !opening);
        }
        let strip = if marks.len() < 2 {
            None
        } else {
            Frame::new()
                .inner_margin(theme::PANE_TIGHT_PAD)
                .show(ui, |ui| {
                    TabStrip {
                        tabs: &marks,
                        picked: self.tabs.picked,
                        dot,
                    }
                    .show_enabled(ui, !opening)
                })
                .inner
        };
        let shown = self.body(ui);
        strip.map(Self::from_tab_go).or(shown)
    }

    fn vertical_ui(
        &mut self,
        ui: &mut Ui,
        side: ChatTabSide,
        marks: &[(String, prw_ui::tabs::TabMark)],
        dot: Option<(usize, eframe::egui::Color32)>,
        add_enabled: bool,
    ) -> Option<ChatGo> {
        let t = theme::tokens(ui.ctx());
        let avail = ui.available_width();
        let max_w = ChatTabSide::max_width(avail);
        let wanted = ChatTabSide::fit_width(self.tab_width, avail);
        let panel_name = match side {
            ChatTabSide::Left => "chat_tab_rail_left",
            ChatTabSide::Right | ChatTabSide::Top => "chat_tab_rail_right",
        };
        let grip = PanelGrip::wide(ui, panel_name, wanted);
        grip.hold(ui);
        let panel = match side {
            ChatTabSide::Left => Panel::left(panel_name),
            ChatTabSide::Right | ChatTabSide::Top => Panel::right(panel_name),
        };
        let rail = panel
            .resizable(true)
            .default_size(wanted)
            .size_range(theme::TAB_RAIL_MIN..=max_w)
            .frame(Frame::new().fill(t.side))
            .show(ui, |ui| {
                TabRail {
                    tabs: marks,
                    picked: self.tabs.picked,
                    dot,
                }
                .show_enabled(ui, add_enabled)
            });
        let kept = grip.kept(self.tab_width, rail.response.rect.width());
        let resized = ((kept - self.tab_width).abs() > 0.5)
            .then_some(ChatGo::TabWidth(ChatTabSide::clamp_width(kept)));
        let shown = CentralPanel::default()
            .frame(Frame::new())
            .show(ui, |ui| self.body(ui))
            .inner;
        rail.inner.map(Self::from_tab_go).or(resized).or(shown)
    }

    fn body(&mut self, ui: &mut Ui) -> Option<ChatGo> {
        match self.tabs.current_mut() {
            Some(state) => ChatTabView {
                state,
                draft_on: self.draft_on,
            }
            .ui(ui),
            None => Self::empty(ui),
        }
    }

    fn from_tab_go(go: TabGo) -> ChatGo {
        match go {
            TabGo::Pick(at) => ChatGo::Pick(at),
            TabGo::Hide(at) => ChatGo::Hide(at),
            TabGo::Add => ChatGo::Add,
        }
    }

    fn empty(ui: &mut Ui) -> Option<ChatGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        ui.add_space(theme::WIDE_GAP);
        Frame::new()
            .inner_margin(theme::PANE_TEXT_PAD)
            .show(ui, |ui| {
                ui.label(RichText::new("No chat is open.").color(t.muted));
                ui.label(RichText::new("A card's Chat button opens its chat here.").color(t.muted));
                ui.add_space(theme::SMALL_GAP);
                ui.horizontal(|ui| {
                    if widgets::main_button(ui, "New chat").clicked() {
                        go = Some(ChatGo::Add);
                    }
                    #[cfg(feature = "dev")]
                    if widgets::link(ui, "Dev chat", false).clicked() {
                        go = Some(ChatGo::DevChat);
                    }
                });
            });
        go
    }

    pub fn controls(&mut self, ui: &mut Ui) -> Option<ChatGo> {
        let marks_len = self.tabs.marks().len();
        let alone = marks_len == 1;
        let opening = self.tabs.is_opening();
        let add = alone
            && self.tabs.current().is_some()
            && ui
                .add_enabled_ui(!opening, |ui| {
                    widgets::icon_button(ui, Icon::Plus, "New chat", false)
                })
                .inner
                .clicked();
        let switcher = self.tab_switcher(ui, marks_len);
        let clear = self.tabs.current_mut().and_then(|state| {
            ChatTabView {
                state,
                draft_on: self.draft_on,
            }
            .controls(ui)
        });
        switcher.or(add.then_some(ChatGo::Add)).or(clear)
    }

    fn tab_switcher(&self, ui: &mut Ui, marks_len: usize) -> Option<ChatGo> {
        let button = widgets::icon_button(ui, self.tab_side.icon(), "Chat tabs", false);
        ButtonPopup::under(&button)
            .align(RectAlign::BOTTOM_END)
            .show(|ui| {
                let t = theme::tokens(ui.ctx());
                ui.set_min_width(theme::TAB_RAIL_WIDTH);
                ui.label(RichText::new("Chat tabs").color(t.muted));
                ui.add_space(theme::ROW_GAP);
                let mut picked = None;
                for side in ChatTabSide::ALL {
                    if Self::side_row(ui, side, side == self.tab_side) {
                        picked = Some(ChatGo::TabSide(side));
                        ui.close();
                    }
                }
                if marks_len < 2 {
                    ui.add_space(theme::ROW_GAP);
                    ui.label(RichText::new("Shows when 2+ chats are open.").color(t.muted));
                }
                picked
            })
            .and_then(|inner| inner.inner)
    }

    fn side_row(ui: &mut Ui, side: ChatTabSide, active: bool) -> bool {
        let t = theme::tokens(ui.ctx());
        let width = ui.available_width().max(140.0);
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(width, theme::TAB_RAIL_ROW), Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, active, side.label()));
        let hovered = response.hovered() || response.has_focus();
        let shape = if active {
            widgets::picked_shape(t, rect, theme::corner())
        } else if hovered {
            Shape::rect_filled(rect, theme::corner(), ui.visuals().widgets.hovered.bg_fill)
        } else {
            Shape::Noop
        };
        ui.painter().add(shape);
        let lead = theme::PAD;
        let icon_rect = Rect::from_center_size(
            Pos2::new(rect.left() + lead + theme::ICON / 2.0, rect.center().y),
            Vec2::splat(theme::ICON),
        );
        side.icon().paint(ui, icon_rect, t.text);
        let text_left = rect.left() + lead + theme::ICON + theme::SMALL_GAP;
        let font = TextStyle::Button.resolve(ui.style());
        let galley = ui
            .painter()
            .layout_no_wrap(side.label().to_string(), font, t.text);
        ui.painter().galley(
            Pos2::new(text_left, rect.center().y - galley.size().y / 2.0),
            galley,
            t.text,
        );
        if active {
            let check_rect = Rect::from_center_size(
                Pos2::new(rect.right() - lead - theme::ICON / 2.0, rect.center().y),
                Vec2::splat(theme::ICON - 2.0),
            );
            Icon::Check.paint(ui, check_rect, t.blue);
        }
        response.clicked()
    }
}
