use crate::app::App;
use crate::errors::{Severity, SeverityUi};
use crate::mainview::MainView;
use crate::slot::Slot;
use crate::tool::Tool;
#[cfg(feature = "dev")]
use eframe::egui::Stroke;
use eframe::egui::{self, Align, Frame, Layout, Margin, Panel, Pos2, Rect, Role, Sense, Ui, Vec2};
use prw_ui::icons::Icon;
use prw_ui::stripebutton::{StripeButton, StripeColours};
use prw_ui::tabs::TabMark;
use prw_ui::theme::{self, Tone};
use prw_ui::widgets;
use std::borrow::Cow;

pub struct IconRails<'a> {
    pub app: &'a mut App,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fold {
    Open,
    Closed,
    NoRoom,
}

impl Fold {
    fn of(ui: &Ui, wants_labels: bool) -> Self {
        if ui.ctx().content_rect().width() < theme::RAIL_FOLD {
            Self::NoRoom
        } else if wants_labels {
            Self::Open
        } else {
            Self::Closed
        }
    }
}

#[cfg(feature = "dev")]
const DEV_CHAT: &str = "Dev chat";

#[cfg(feature = "dev")]
const DEV_ZONE_PAD: f32 = 8.0;

#[cfg(feature = "dev")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DevZoneFills {
    pub top: egui::Color32,
    pub bottom: egui::Color32,
}

#[cfg(feature = "dev")]
pub fn dev_zone_fills(t: &theme::Palette) -> DevZoneFills {
    let dark = theme::is_dark(t);
    DevZoneFills {
        top: t.violet.gamma_multiply(if dark { 0.16 } else { 0.12 }),
        bottom: t.violet.gamma_multiply(if dark { 0.06 } else { 0.05 }),
    }
}

impl IconRails<'_> {
    fn icon_bar_frame(ui: &Ui) -> Frame {
        Frame::new()
            .fill(theme::tokens(ui.ctx()).side)
            .inner_margin(Margin::symmetric(
                theme::ICON_BAR_PAD_X,
                theme::ICON_BAR_PAD_Y,
            ))
    }

    fn visible_tools(&self, slot: Slot) -> Vec<Tool> {
        let dev_tools = self.app.frame.dev_tools_on();
        self.app
            .frame
            .slot(slot)
            .tools
            .iter()
            .copied()
            .filter(|tool| dev_tools || !tool.is_dev())
            .collect()
    }

    fn stripe_width<'a>(ui: &Ui, open: bool, titles: impl Iterator<Item = &'a str>) -> f32 {
        if !open {
            return theme::TOOL_BUTTON;
        }
        let t = theme::tokens(ui.ctx());
        let font = theme::regular(theme::BODY);
        let widest = std::iter::once("Hide labels")
            .chain(titles)
            .map(|title| {
                ui.painter()
                    .layout_no_wrap(title.to_owned(), font.clone(), t.text)
                    .size()
                    .x
                    .ceil()
            })
            .fold(theme::NO_GAP, f32::max);
        theme::TOOL_BUTTON + theme::STRIPE_LABEL_LEFT + widest + theme::STRIPE_LABEL_RIGHT
    }

    fn draw_fold_button(ui: &mut Ui, is_left: bool, fold: Fold, width: f32) -> bool {
        let t = theme::tokens(ui.ctx());
        let icon = match (is_left, fold) {
            (true, Fold::Open) | (false, Fold::Closed | Fold::NoRoom) => Icon::FoldLeft,
            (true, Fold::Closed | Fold::NoRoom) | (false, Fold::Open) => Icon::FoldRight,
        };
        let name = match fold {
            Fold::Open => "Hide labels",
            Fold::Closed | Fold::NoRoom => "Show labels",
        };
        let (ready, sense) = match fold {
            Fold::Open | Fold::Closed => (true, Sense::click()),
            Fold::NoRoom => (false, Sense::hover()),
        };
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, theme::TOOL_BUTTON), sense);
        response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, ready, name));
        let lit = ready && response.hovered();
        if lit {
            ui.painter().rect_filled(rect, theme::corner(), t.hover);
        }
        let ink = if lit {
            t.text
        } else if ready {
            t.muted
        } else {
            t.faint
        };
        let icon_box = Rect::from_min_size(rect.min, Vec2::splat(theme::TOOL_BUTTON));
        icon.paint(
            ui,
            Rect::from_center_size(icon_box.center(), Vec2::splat(theme::TOOL_ICON)),
            ink,
        );
        match fold {
            Fold::Open => {
                let galley =
                    ui.painter()
                        .layout_no_wrap(name.to_owned(), theme::regular(theme::BODY), ink);
                let pos = Pos2::new(
                    icon_box.right() + theme::STRIPE_LABEL_LEFT,
                    rect.center().y - galley.size().y / 2.0,
                );
                ui.painter().galley(pos, galley, ink);
                response.clicked()
            }
            Fold::Closed => widgets::tooltip(response, name).clicked(),
            Fold::NoRoom => {
                widgets::tooltip(response, "Labels need a wider window");
                false
            }
        }
    }

    #[cfg(feature = "dev")]
    fn begin_dev_zone(ui: &mut Ui) -> (egui::layers::ShapeIdx, f32) {
        let bg = ui.painter().add(egui::Shape::Noop);
        let top = ui.cursor().top();
        ui.add_space(DEV_ZONE_PAD);
        (bg, top)
    }

    #[cfg(feature = "dev")]
    fn end_dev_zone(ui: &mut Ui, bg: egui::layers::ShapeIdx, top: f32) {
        let last_bottom = (ui.cursor().top() - ui.spacing().item_spacing.y).max(top + DEV_ZONE_PAD);
        let bottom = last_bottom + DEV_ZONE_PAD;
        let advance = (bottom - ui.cursor().top()).max(0.0);
        if advance > 0.0 {
            ui.add_space(advance);
        }
        let t = theme::tokens(ui.ctx());
        let dark = theme::is_dark(t);
        let pad_x = f32::from(theme::ICON_BAR_PAD_X);
        let bounds = ui.ctx().content_rect();
        let left = (ui.max_rect().left() - pad_x).max(bounds.left());
        let right = (ui.max_rect().right() + pad_x).min(bounds.right());
        let fills = dev_zone_fills(t);
        let top_fill = fills.top;
        let bot_fill = fills.bottom;
        let line_colour = t.violet.gamma_multiply(if dark { 0.35 } else { 0.28 });
        let mut mesh = egui::Mesh::default();
        for (pos, color) in [
            (Pos2::new(left, top), top_fill),
            (Pos2::new(right, top), top_fill),
            (Pos2::new(right, bottom), bot_fill),
            (Pos2::new(left, bottom), bot_fill),
        ] {
            mesh.vertices.push(egui::epaint::Vertex {
                pos,
                uv: egui::epaint::WHITE_UV,
                color,
            });
        }
        mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
        let stroke = Stroke::new(1.0, line_colour);
        ui.painter().set(bg, egui::Shape::mesh(mesh));
        ui.painter()
            .line_segment([Pos2::new(left, top), Pos2::new(right, top)], stroke);
        ui.painter()
            .line_segment([Pos2::new(left, bottom), Pos2::new(right, bottom)], stroke);
    }

    fn tool_groups(
        &mut self,
        ui: &mut Ui,
        top: Slot,
        bottom: Slot,
        labels: bool,
        button_width: f32,
        #[cfg(feature = "dev")] mut dev_zone: Option<(egui::layers::ShapeIdx, f32)>,
    ) {
        crate::profile_fn!();
        let top_tools = self.resting_tools(top);
        #[cfg(feature = "dev")]
        let mut dev_started = dev_zone.is_some();
        for (at, &tool) in top_tools.iter().enumerate() {
            #[cfg(feature = "dev")]
            if self.app.frame.dev_tools_on() && !dev_started && tool.is_dev() {
                dev_zone = Some(Self::begin_dev_zone(ui));
                if top == Slot::RightTop {
                    self.dev_chat_button(ui, labels, button_width);
                }
                dev_started = true;
            }
            #[cfg(feature = "dev")]
            if !tool.is_dev() {
                if let Some((bg, ztop)) = dev_zone.take() {
                    Self::end_dev_zone(ui, bg, ztop);
                }
            }
            self.app.tool_drag.gap(ui, top, at, false);
            self.tool_button(ui, top, tool, labels, button_width);
        }
        self.app.tool_drag.gap(ui, top, top_tools.len(), false);
        #[cfg(feature = "dev")]
        if top == Slot::RightTop && self.app.frame.dev_tools_on() && !dev_started {
            dev_zone = Some(Self::begin_dev_zone(ui));
            self.dev_chat_button(ui, labels, button_width);
        }
        #[cfg(feature = "dev")]
        if let Some((bg, ztop)) = dev_zone.take() {
            Self::end_dev_zone(ui, bg, ztop);
        }
        let bottom_tools = self.resting_tools(bottom);
        ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
            self.app.tool_drag.gap(ui, bottom, bottom_tools.len(), true);
            for (at, &tool) in bottom_tools.iter().enumerate().rev() {
                self.tool_button(ui, bottom, tool, labels, button_width);
                self.app.tool_drag.gap(ui, bottom, at, true);
            }
        });
    }

    fn resting_tools(&self, slot: Slot) -> Vec<Tool> {
        let held = self.app.tool_drag.held();
        let mut tools = self.visible_tools(slot);
        tools.retain(|tool| Some(*tool) != held);
        tools
    }

    #[cfg(feature = "dev")]
    fn dev_chat_button(&mut self, ui: &mut Ui, labels: bool, width: f32) {
        use crate::pane::Pane;
        let chats = &self.app.state.chats;
        let front = self.app.on_screen(Pane::Chat) && chats.dev_chat_at() == Some(chats.picked);
        let mark = if front {
            TabMark::None
        } else {
            chats
                .dev_chat_at()
                .and_then(|at| chats.tabs.get(at))
                .map_or(TabMark::None, crate::chatstate::ChatState::mark)
        };
        let button = StripeButton {
            icon: Icon::DevChat,
            name: DEV_CHAT,
            label: labels.then_some(DEV_CHAT),
            width,
            badge: None,
            mark,
            colours: StripeColours::violet(theme::tokens(ui.ctx())),
        };
        if button.show(ui, front, Sense::click()).clicked() {
            if front {
                self.app.close_pane(Pane::Chat);
            } else {
                self.app.open_dev_chat();
            }
        }
    }

    pub fn left(&mut self, ui: &mut Ui) {
        crate::profile_fn!();
        let fold = Fold::of(ui, self.app.frame.left_labels);
        let labels = fold == Fold::Open;
        let dev_tools = self.app.frame.dev_tools_on();
        let views = MainView::shown(self.app.state.jira_signed_in, dev_tools);
        let left_top = self.visible_tools(Slot::LeftTop);
        let left_bottom = self.visible_tools(Slot::LeftBottom);
        let titles = views
            .iter()
            .map(|view| view.pane().title())
            .chain(left_top.iter().map(|tool| tool.pane().title()))
            .chain(left_bottom.iter().map(|tool| tool.pane().title()));
        let button_width = Self::stripe_width(ui, labels, titles);
        let panel_width = button_width + 2.0 * f32::from(theme::ICON_BAR_PAD_X);
        let bar = Panel::left("icon_bar")
            .exact_size(panel_width)
            .frame(Self::icon_bar_frame(ui))
            .resizable(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = theme::ICON_BAR_GAP;
                if Self::draw_fold_button(ui, true, fold, button_width) {
                    self.app.frame.left_labels = !self.app.frame.left_labels;
                }
                ui.add_space(theme::SMALL_GAP);
                #[cfg(feature = "dev")]
                let mut dev_zone = None;
                for view in views {
                    #[cfg(feature = "dev")]
                    if dev_tools && dev_zone.is_none() && view.is_dev() {
                        dev_zone = Some(Self::begin_dev_zone(ui));
                    }
                    self.view_button(ui, *view, labels, button_width);
                }
                #[cfg(feature = "dev")]
                let next_is_dev = left_top.first().is_some_and(|tool| tool.is_dev());
                #[cfg(feature = "dev")]
                if !next_is_dev {
                    if let Some((bg, ztop)) = dev_zone.take() {
                        Self::end_dev_zone(ui, bg, ztop);
                    }
                    if !left_top.is_empty() && !dev_tools {
                        ui.separator();
                    }
                }
                #[cfg(not(feature = "dev"))]
                if !left_top.is_empty() {
                    ui.separator();
                }
                self.tool_groups(
                    ui,
                    Slot::LeftTop,
                    Slot::LeftBottom,
                    labels,
                    button_width,
                    #[cfg(feature = "dev")]
                    dev_zone,
                );
            });
        self.app
            .tool_drag
            .saw_bar(Slot::LeftTop, Slot::LeftBottom, bar.response.rect);
    }

    pub fn right(&mut self, ui: &mut Ui) {
        crate::profile_fn!();
        let fold = Fold::of(ui, self.app.frame.right_labels);
        let labels = fold == Fold::Open;
        let right_top = self.visible_tools(Slot::RightTop);
        let right_bottom = self.visible_tools(Slot::RightBottom);
        #[cfg_attr(not(feature = "dev"), allow(unused_mut))]
        let mut titles: Vec<&'static str> = right_top
            .iter()
            .map(|tool| tool.pane().title())
            .chain(right_bottom.iter().map(|tool| tool.pane().title()))
            .collect();
        #[cfg(feature = "dev")]
        if self.app.frame.dev_tools_on() {
            titles.push(DEV_CHAT);
        }
        let button_width = Self::stripe_width(ui, labels, titles.into_iter());
        let panel_width = button_width + 2.0 * f32::from(theme::ICON_BAR_PAD_X);
        let bar = Panel::right("right_icon_bar")
            .exact_size(panel_width)
            .frame(Self::icon_bar_frame(ui))
            .resizable(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = theme::ICON_BAR_GAP;
                if Self::draw_fold_button(ui, false, fold, button_width) {
                    self.app.frame.right_labels = !self.app.frame.right_labels;
                }
                ui.add_space(theme::SMALL_GAP);
                self.tool_groups(
                    ui,
                    Slot::RightTop,
                    Slot::RightBottom,
                    labels,
                    button_width,
                    #[cfg(feature = "dev")]
                    None,
                );
            });
        self.app
            .tool_drag
            .saw_bar(Slot::RightTop, Slot::RightBottom, bar.response.rect);
    }

    fn view_button(&mut self, ui: &mut Ui, view: MainView, labels: bool, button_width: f32) {
        let picked = self.app.frame.middle_pane() == view.pane();
        let (name, badge) = Self::view_label_and_badge_of(self.app, view);
        let stripe_label = view.pane().title();
        let t = theme::tokens(ui.ctx());
        let button = StripeButton {
            icon: view.icon(),
            name: &name,
            label: labels.then_some(stripe_label),
            width: button_width,
            badge,
            mark: TabMark::None,
            colours: if view.is_dev() {
                StripeColours::violet(t)
            } else {
                StripeColours::plain(t)
            },
        };
        if button.show(ui, picked, Sense::click()).clicked() {
            self.app.set_view(view);
        }
    }

    #[cfg(feature = "dev")]
    fn dev_badge_of(
        app: &App,
        card: Option<prw_dev::panes::DevCard>,
        plain: Cow<'static, str>,
    ) -> (Cow<'static, str>, Option<(String, Tone)>) {
        let Some(card) = card else {
            return (plain, None);
        };
        let Some(board) = app.state.dev_panes.board() else {
            return (plain, None);
        };
        match prw_dev::badges::TabBadge::of(card, board) {
            Some(badge) => (
                Cow::Owned(badge.label),
                Some((badge.count.to_string(), badge.tone)),
            ),
            None => (plain, None),
        }
    }

    pub fn view_label_and_badge_of(
        app: &App,
        view: MainView,
    ) -> (Cow<'static, str>, Option<(String, Tone)>) {
        let plain = Cow::Borrowed(view.pane().title());
        #[cfg(feature = "dev")]
        if view == MainView::Lanes {
            return Self::dev_badge_of(app, view.pane().dev_card(), plain);
        }
        let waiting = Self::waiting_on_you_of(app, view);
        if waiting > 0 {
            (
                Cow::Owned(format!("{}: {waiting} waiting", view.pane().title())),
                Some((waiting.to_string(), Tone::Amber)),
            )
        } else {
            (plain, None)
        }
    }

    fn waiting_on_you_of(app: &App, view: MainView) -> usize {
        let state = &app.state;
        match view {
            MainView::Reviews => state.panel.answer.as_ref().map_or(0, |a| a.your_turn),
            MainView::MyPrs => state.my_prs.as_ref().map_or(0, |read| read.band.needing()),
            MainView::MyTickets => state.tickets.answer.as_ref().map_or(0, |a| a.waiting),
            #[cfg(feature = "dev")]
            MainView::Lanes | MainView::UiKit => 0,
        }
    }

    fn tool_button(
        &mut self,
        ui: &mut Ui,
        slot: Slot,
        tool: Tool,
        labels: bool,
        button_width: f32,
    ) {
        let picked = self.app.on_screen(tool.pane());
        let (name, badge) = Self::tool_label_and_badge_of(self.app, tool);
        let stripe_label = tool.pane().title();
        let t = theme::tokens(ui.ctx());
        let response = StripeButton {
            icon: tool.icon(),
            name: &name,
            label: labels.then_some(stripe_label),
            width: button_width,
            badge,
            mark: TabMark::None,
            colours: if tool.is_dev() {
                StripeColours::violet(t)
            } else {
                StripeColours::plain(t)
            },
        }
        .show(ui, picked, Sense::click_and_drag());
        self.app.tool_drag.saw_button(slot, tool, &response);
        if response.clicked() {
            self.app.toggle_tool(tool);
        }
    }

    pub fn tool_label_and_badge_of(
        app: &App,
        tool: Tool,
    ) -> (Cow<'static, str>, Option<(String, Tone)>) {
        let plain = Cow::Borrowed(tool.pane().title());
        match tool {
            Tool::Sessions => match app.state.sessions.answer() {
                Some(answer) if answer.rogue > 0 => (
                    Cow::Owned(answer.count_name()),
                    Some((answer.rogue.to_string(), Tone::Red)),
                ),
                Some(answer) if answer.live > 0 => (
                    Cow::Owned(answer.count_name()),
                    Some((answer.live.to_string(), Tone::Muted)),
                ),
                _ => (plain, None),
            },
            Tool::Errors => {
                let open = app.state.errors.open();
                let worst = app.state.errors.worst().map_or(Tone::Amber, Severity::tone);
                if open > 0 {
                    (
                        Cow::Owned(format!("Errors: {open} open")),
                        Some((open.to_string(), worst)),
                    )
                } else {
                    (plain, None)
                }
            }
            Tool::Repos
            | Tool::Detail
            | Tool::ReviewQueue
            | Tool::Chat
            | Tool::Logs
            | Tool::Activity
            | Tool::Recent
            | Tool::Terminal => (plain, None),
            #[cfg(feature = "dev")]
            Tool::BuildUsage
            | Tool::BuildActivity
            | Tool::BuildAlerts
            | Tool::Topics
            | Tool::BuildSettings => Self::dev_badge_of(app, tool.pane().dev_card(), plain),
        }
    }
}
