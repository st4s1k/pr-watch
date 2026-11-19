// The three bars around the tiles: the top bar (status, Check now, icons), the icon bar that picks the sidebar's view,
// and the status bar. They are fixed; only what is inside the tiles can be moved.
use crate::app::{App, Pane};
use crate::data;
use crate::fonts;
use crate::icons::Icon;
use crate::state::SidebarView;
use crate::theme::{self, Tone};
use crate::widgets;
use eframe::egui::{
    self, Align, Frame, Layout, Margin, Panel, Pos2, Rect, Response, RichText, Sense, Stroke, Ui,
    Vec2,
};

impl App {
    pub fn top_bar(&mut self, ui: &mut Ui) {
        let frame = Frame::new()
            .fill(theme::CHROME)
            .inner_margin(Margin::symmetric(10, 0));
        Panel::top("top_bar")
            .exact_size(theme::BAR)
            .frame(frame)
            .show_separator_line(false)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(RichText::new("PR Watch").font(fonts::semibold(theme::BODY)));
                    ui.separator();
                    self.status_chip(ui);
                    check_now(ui);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.top_icons(ui)
                    });
                });
            });
    }

    /// "OK · 20 s ago  next in 40 s": the check's state; it opens a menu for the interval
    fn status_chip(&mut self, ui: &mut Ui) {
        let (ring, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
        ui.painter()
            .circle_stroke(ring.center(), 5.5, Stroke::new(2.0, theme::EDGE));
        let arc: Vec<Pos2> = (0..=18)
            .map(|i| {
                let a =
                    -std::f32::consts::FRAC_PI_2 + i as f32 / 18.0 * std::f32::consts::TAU * 0.68;
                ring.center() + 5.5 * egui::vec2(a.cos(), a.sin())
            })
            .collect();
        ui.painter()
            .add(egui::Shape::line(arc, Stroke::new(2.0, theme::GREEN)));
        let words = (
            RichText::new("OK · 20 s ago").font(fonts::semibold(theme::BODY)),
            RichText::new("next in 40 s").color(theme::MUTED),
        );
        ui.menu_button(words, |ui| {
            ui.horizontal(|ui| {
                ui.label("Every");
                egui::ComboBox::from_id_salt("every")
                    .selected_text(self.state.every)
                    .width(50.0)
                    .show_ui(ui, |ui| {
                        for every in ["30s", "1m", "5m", "15m"] {
                            ui.selectable_value(&mut self.state.every, every, every);
                        }
                    });
                ui.label(RichText::new("between checks").color(theme::MUTED));
            });
            ui.separator();
            let _ = ui.button("Check steps");
        });
    }

    fn top_icons(&mut self, ui: &mut Ui) {
        let power = widgets::icon_button(ui, Icon::Power, "Shut down", false);
        ui.painter().rect(
            power.rect,
            theme::corner(),
            theme::RED_WASH,
            Stroke::new(1.0, theme::RED_EDGE),
            egui::StrokeKind::Inside,
        );
        Icon::Power.paint(
            ui,
            Rect::from_center_size(power.rect.center(), Vec2::splat(14.0)),
            theme::RED,
        );
        ui.separator();
        let gear = widgets::icon_button(ui, Icon::Gear, "Settings", false);
        egui::Popup::menu(&gear).show(|ui| {
            if ui.button("Reset layout").clicked() {
                self.reset_layout();
                ui.close();
            }
            ui.separator();
            for pane in Pane::ALL {
                let shown = self.tree.tiles.find_pane(&pane).is_some();
                if ui
                    .add_enabled(!shown, egui::Button::new(format!("Show {}", pane.title())))
                    .clicked()
                {
                    self.show_pane(pane);
                    ui.close();
                }
            }
        });
        widgets::icon_button(ui, Icon::Bell, "Notifications", false);
        widgets::icon_button(ui, Icon::Moon, "Theme", false);
        let bottom_shown = self
            .tree
            .tiles
            .find_pane(&Pane::Recent)
            .is_some_and(|id| self.tree.is_visible(id));
        if widgets::icon_button(ui, Icon::BottomPanel, "Bottom panel", bottom_shown).clicked() {
            self.toggle_bottom();
        }
    }

    /// The icon bar: it picks what the sidebar shows
    pub fn icon_bar(&mut self, ui: &mut Ui) {
        let frame = Frame::new()
            .fill(theme::SIDE)
            .inner_margin(Margin::symmetric(5, 6));
        Panel::left("icon_bar")
            .exact_size(theme::ACTS)
            .frame(frame)
            .resizable(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                for view in SidebarView::ALL {
                    let picked = self.state.sidebar == view;
                    let (rect, response) =
                        ui.allocate_exact_size(egui::vec2(30.0, 30.0), Sense::click());
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(egui::Role::Button, true, picked, view.title())
                    });
                    if picked || response.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            theme::corner(),
                            if picked { theme::RAISED } else { theme::HOVER },
                        );
                    }
                    view.icon().paint(
                        ui,
                        Rect::from_center_size(rect.center(), Vec2::splat(theme::ICON + 2.0)),
                        if picked { theme::TEXT } else { theme::MUTED },
                    );
                    let (count, tone) = match view {
                        SidebarView::Repos => ("2", Tone::Amber),
                        SidebarView::Errors => ("1", Tone::Red),
                        _ => ("", Tone::Plain),
                    };
                    if !count.is_empty() {
                        let badge = Rect::from_min_size(
                            rect.right_top() + egui::vec2(-9.0, -3.0),
                            egui::vec2(13.0, 13.0),
                        );
                        widgets::badge(ui, badge, count, tone);
                    }
                    if response.on_hover_text(view.title()).clicked() {
                        self.state.sidebar = view;
                        self.focus_pane(Pane::Sidebar);
                    }
                }
            });
    }

    pub fn status_bar(&mut self, ui: &mut Ui) {
        let frame = Frame::new()
            .fill(theme::CHROME)
            .inner_margin(Margin::symmetric(10, 0));
        Panel::bottom("status_bar")
            .exact_size(theme::STATUS)
            .frame(frame)
            .show_separator_line(true)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    if status_item(ui, Some(Icon::BottomPanel), "Logs", None).clicked() {
                        self.focus_pane(Pane::Logs);
                    }
                    if status_item(ui, Some(Icon::Activity), "Activity", None).clicked() {
                        self.state.sidebar = SidebarView::Activity;
                        self.focus_pane(Pane::Sidebar);
                    }
                    if status_item(ui, Some(Icon::Repos), "Sessions", None).clicked() {
                        self.focus_pane(Pane::Sessions);
                    }
                    if status_item(ui, Some(Icon::Warning), "Errors", Some(data::ERRORS.len()))
                        .clicked()
                    {
                        self.state.sidebar = SidebarView::Errors;
                        self.focus_pane(Pane::Sidebar);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        queue_item(ui, "My PRs: idle, 1 worker", theme::MUTED);
                        queue_item(ui, "PR reviews: 2 running, 1 worker", theme::BLUE);
                    });
                });
            });
    }
}

/// The "Check now" button: a green wash with a green edge
fn check_now(ui: &mut Ui) -> Response {
    let button = egui::Button::new(
        RichText::new("Check now")
            .color(theme::GREEN)
            .font(fonts::semibold(12.5)),
    )
    .fill(theme::GREEN_WASH)
    .stroke(Stroke::new(1.0, theme::GREEN_EDGE))
    .min_size(egui::vec2(0.0, 24.0));
    ui.add(button)
}

/// One item of the status bar: a small icon, its name, a red count when there is one
fn status_item(ui: &mut Ui, icon: Option<Icon>, text: &str, count: Option<usize>) -> Response {
    let font = fonts::regular(12.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, theme::MUTED);
    let width = 16.0 + galley.size().x + if count.is_some() { 22.0 } else { 0.0 };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, theme::STATUS), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let colour = if response.hovered() {
        theme::TEXT
    } else if count.is_some() {
        theme::RED
    } else {
        theme::MUTED
    };
    if let Some(icon) = icon {
        icon.paint(
            ui,
            Rect::from_center_size(
                Pos2::new(rect.left() + 6.0, rect.center().y),
                Vec2::splat(12.0),
            ),
            colour,
        );
    }
    let text_pos = Pos2::new(rect.left() + 16.0, rect.center().y - galley.size().y / 2.0);
    let x_end = text_pos.x + galley.size().x;
    ui.painter().galley(text_pos, galley, colour);
    if let Some(n) = count {
        let badge = Rect::from_min_size(
            Pos2::new(x_end + 5.0, rect.center().y - 7.0),
            egui::vec2(14.0, 14.0),
        );
        widgets::badge(ui, badge, &n.to_string(), Tone::Red);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The queue's state at the right of the status bar: a dot, then words
fn queue_item(ui: &mut Ui, text: &str, dot: egui::Color32) {
    ui.label(RichText::new(text).size(12.0).color(theme::MUTED));
    let (rect, _) = ui.allocate_exact_size(egui::vec2(8.0, theme::STATUS), Sense::hover());
    widgets::dot(ui, Pos2::new(rect.center().x, rect.center().y), dot);
}
