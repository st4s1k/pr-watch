use crate::controls;
use crate::dialog::Dialog;
use crate::spin::Spin;
use crate::splitrow::SplitRow;
use crate::surface::{FieldKind, Held, Look, Node, Place};
use crate::theme;
use crate::widgets;
use egui::accesskit::Role;
use egui::{
    Align, Frame, Layout, RichText, Sense, Separator, Slider, Stroke, TextEdit, Ui, WidgetInfo,
};

const CHAT_ABOUT: &str = "Chat about this";

pub trait BodyText {
    fn draw(&self, ui: &mut Ui, words: &str);
}

impl<F: Fn(&mut Ui, &str)> BodyText for F {
    fn draw(&self, ui: &mut Ui, words: &str) {
        self(ui, words);
    }
}
const DISMISS: &str = "Dismiss";

enum SurfaceBody<'a> {
    Node(&'a Node),
    Column { children: &'a [Node], place: Place },
}

#[derive(Clone, PartialEq, Debug)]
pub enum SurfaceGo {
    Press(String),
    Write(String, Held),
    Close,
}

pub struct SurfaceView<'a> {
    pub root: &'a Node,
    pub pressed: &'a [String],
    pub busy: Option<&'a str>,
    pub fault: &'a str,
    pub text: Option<&'a dyn BodyText>,
}

impl SurfaceView<'_> {
    pub fn show(&self, ui: &mut Ui) -> Option<SurfaceGo> {
        let mut go = None;
        let unwrapped = match self.root {
            Node::Card(child) => child.as_ref(),
            other => other,
        };
        let (body, trailing) = Self::split_trailing_action(unwrapped);
        ui.vertical(|ui| {
            let mut has_body = false;
            match body {
                SurfaceBody::Node(node) => {
                    self.node(ui, node, &mut go);
                    has_body = true;
                }
                SurfaceBody::Column { children, place } if !children.is_empty() => {
                    ui.with_layout(Layout::top_down(Self::align(place)), |ui| {
                        self.each(ui, children, &mut go);
                    });
                    has_body = true;
                }
                SurfaceBody::Column { .. } => {}
            }
            if !self.fault.is_empty() {
                widgets::refused(ui, self.fault);
                has_body = true;
            }
            if has_body {
                let t = theme::tokens(ui.ctx());
                let item_gap = ui.spacing().item_spacing.y;
                ui.add_space((theme::BAR_GAP - item_gap).max(theme::NO_GAP));
                let (line_rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width().max(theme::NO_GAP), theme::KIT_STROKE),
                    Sense::hover(),
                );
                ui.painter().hline(
                    line_rect.x_range(),
                    line_rect.center().y,
                    Stroke::new(theme::KIT_STROKE, t.hair),
                );
                ui.add_space((theme::SECTION_GAP - item_gap).max(theme::NO_GAP));
            }
            self.footer(ui, trailing, &mut go);
        });
        go
    }

    fn footer(&self, ui: &mut Ui, trailing: Option<&Node>, go: &mut Option<SurfaceGo>) {
        if self.footer_fits(ui, trailing) {
            ui.horizontal(|ui| {
                if let Some(action) = trailing {
                    self.trailing_actions(ui, action, go);
                }
                self.closing_link_right(ui, go);
            });
            return;
        }
        if let Some(action) = trailing {
            ui.horizontal_wrapped(|ui| {
                self.trailing_actions(ui, action, go);
            });
        }
        ui.horizontal(|ui| {
            self.closing_link_right(ui, go);
        });
    }

    fn footer_fits(&self, ui: &Ui, trailing: Option<&Node>) -> bool {
        let Some(action) = trailing else {
            return true;
        };
        let buttons = match action {
            Node::Row { children, .. } => children.as_slice(),
            other => std::slice::from_ref(other),
        };
        let widths: Vec<f32> = buttons
            .iter()
            .map(|node| self.button_width(ui, node))
            .collect();
        let actions_w = SplitRow::sum_w(ui, &widths);
        let closing_w = SplitRow::link_w(ui, self.closing_words(), false);
        let gap = if actions_w > 0.0 {
            ui.spacing().item_spacing.x
        } else {
            0.0
        };
        actions_w + gap + closing_w <= ui.available_width()
    }

    fn trailing_actions(&self, ui: &mut Ui, action: &Node, go: &mut Option<SurfaceGo>) {
        match action {
            Node::Row { children, .. } => self.each(ui, children, go),
            other => self.node(ui, other, go),
        }
    }

    fn closing_link_right(&self, ui: &mut Ui, go: &mut Option<SurfaceGo>) {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::muted_link(ui, self.closing_words()).clicked() {
                *go = Some(SurfaceGo::Close);
            }
        });
    }

    fn button_words(id: &str, face: &Node) -> String {
        Some(face.words())
            .filter(|w| !w.is_empty())
            .unwrap_or_else(|| id.to_owned())
    }

    fn button_width(&self, ui: &Ui, node: &Node) -> f32 {
        let Node::Button { id, face, look, .. } = node else {
            return 0.0;
        };
        let words = Self::button_words(id, face);
        let base = match look {
            Look::Main => SplitRow::main_button_w(ui, &words),
            Look::Link => SplitRow::link_w(ui, &words, false),
            Look::Plain => SplitRow::button_w(ui, &words, false),
        };
        if self.busy == Some(id.as_str()) {
            base + ui.spacing().item_spacing.x + theme::SPINNER_SMALL
        } else {
            base
        }
    }

    fn is_trailing_action(node: &Node) -> bool {
        match node {
            Node::Button { .. } => true,
            Node::Row { children, .. } => {
                !children.is_empty()
                    && children
                        .iter()
                        .all(|child| matches!(child, Node::Button { .. }))
            }
            Node::Text { .. }
            | Node::Column { .. }
            | Node::List { .. }
            | Node::Card(_)
            | Node::Divider { .. }
            | Node::TextField { .. }
            | Node::CheckBox { .. }
            | Node::Choice { .. }
            | Node::Slider { .. }
            | Node::Modal { .. }
            | Node::Tabs { .. } => false,
        }
    }

    fn split_trailing_action(node: &Node) -> (SurfaceBody<'_>, Option<&Node>) {
        if let Node::Column { children, place } = node {
            if let Some((last, rest)) = children.split_last() {
                if Self::is_trailing_action(last) {
                    return (
                        SurfaceBody::Column {
                            children: rest,
                            place: *place,
                        },
                        Some(last),
                    );
                }
            }
        }
        (SurfaceBody::Node(node), None)
    }

    fn closing_words(&self) -> &'static str {
        if self.root.offers_act() {
            CHAT_ABOUT
        } else {
            DISMISS
        }
    }

    fn node(&self, ui: &mut Ui, node: &Node, go: &mut Option<SurfaceGo>) {
        match node {
            Node::Text {
                words,
                caption: false,
            } => match self.text {
                Some(body) => body.draw(ui, words),
                None => Self::text(ui, words, false),
            },
            Node::Text {
                words,
                caption: true,
            } => Self::text(ui, words, true),
            Node::Row { children, place } => self.row(ui, children, *place, go),
            Node::Column { children, place } => {
                ui.with_layout(Layout::top_down(Self::align(*place)), |ui| {
                    self.each(ui, children, go);
                });
            }
            Node::List { children, across } => {
                if *across {
                    ui.horizontal_wrapped(|ui| self.each(ui, children, go));
                } else {
                    ui.vertical(|ui| self.each(ui, children, go));
                }
            }
            Node::Card(child) => self.card(ui, child, go),
            Node::Divider { upright } => {
                let line = Separator::default();
                ui.add(if *upright {
                    line.vertical()
                } else {
                    line.horizontal()
                });
            }
            Node::Button {
                id,
                face,
                look,
                open,
                ..
            } => self.button(ui, id, face, *look, *open, go),
            Node::TextField {
                id,
                label,
                value,
                hint,
                kind,
                fault,
            } => {
                Self::caption(ui, label);
                let held = Self::text_field(ui, label, value, hint, *kind);
                Self::fault(ui, fault);
                Self::write(go, id, held);
            }
            Node::CheckBox {
                id,
                label,
                on,
                fault,
            } => {
                let mut ticked = *on;
                let held = controls::checkbox(ui, &mut ticked, label)
                    .changed()
                    .then_some(Held::Flag(ticked));
                Self::fault(ui, fault);
                Self::write(go, id, held);
            }
            Node::Choice {
                id, label, fault, ..
            } => {
                Self::caption(ui, label);
                let held = Self::choice(ui, node);
                Self::fault(ui, fault);
                Self::write(go, id, held);
            }
            Node::Slider {
                id,
                label,
                value,
                min,
                max,
                steps,
                fault,
            } => {
                let mut now = *value;
                let mut slider = Slider::new(&mut now, *min..=*max).text(label.as_str());
                if *steps > 0 {
                    slider = slider.step_by((max - min) / f64::from(*steps));
                }
                let changed = ui.add(slider).changed();
                Self::fault(ui, fault);
                Self::write(go, id, changed.then_some(Held::Number(now)));
            }
            Node::Modal {
                id,
                trigger,
                content,
            } => self.modal(ui, id, trigger, content, go),
            Node::Tabs { id, tabs } => self.tabs(ui, id, tabs, go),
        }
    }

    fn each(&self, ui: &mut Ui, children: &[Node], go: &mut Option<SurfaceGo>) {
        for child in children {
            self.node(ui, child, go);
        }
    }

    fn align(place: Place) -> Align {
        match place {
            Place::Start => Align::Min,
            Place::Center => Align::Center,
            Place::End => Align::Max,
        }
    }

    fn text(ui: &mut Ui, words: &str, caption: bool) {
        if caption {
            let t = theme::tokens(ui.ctx());
            ui.label(
                RichText::new(words)
                    .font(theme::regular(theme::CAPTION))
                    .color(t.muted),
            );
        } else {
            ui.label(words);
        }
    }

    fn caption(ui: &mut Ui, label: &str) {
        if !label.is_empty() {
            Self::text(ui, label, true);
        }
    }

    fn fault(ui: &mut Ui, fault: &str) {
        if !fault.is_empty() {
            widgets::refused(ui, fault);
        }
    }

    fn write(go: &mut Option<SurfaceGo>, id: &str, held: Option<Held>) {
        if let Some(held) = held {
            *go = Some(SurfaceGo::Write(id.to_owned(), held));
        }
    }

    fn row(&self, ui: &mut Ui, children: &[Node], place: Place, go: &mut Option<SurfaceGo>) {
        ui.horizontal(|ui| match place {
            Place::Start => self.each(ui, children, go),
            Place::End => {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    for child in children.iter().rev() {
                        self.node(ui, child, go);
                    }
                });
            }
            Place::Center => {
                let key = ui.make_persistent_id("centred-width");
                let wide = ui.data(|d| d.get_temp::<f32>(key)).unwrap_or_default();
                ui.add_space(((ui.available_width() - wide) / 2.0).max(theme::NO_GAP));
                let left = ui.cursor().left();
                self.each(ui, children, go);
                let drawn = ui.min_rect().right() - left;
                ui.data_mut(|d| d.insert_temp(key, drawn));
                if (drawn - wide).abs() > f32::EPSILON {
                    ui.ctx().request_discard("a centred row measured its width");
                }
            }
        });
    }

    fn card(&self, ui: &mut Ui, child: &Node, go: &mut Option<SurfaceGo>) {
        let t = theme::tokens(ui.ctx());
        Frame::new()
            .fill(t.raised)
            .stroke(Stroke::new(theme::KIT_STROKE, t.raised_edge))
            .corner_radius(theme::CARD_CORNER)
            .inner_margin(theme::CARD_PAD)
            .show(ui, |ui| self.node(ui, child, go));
    }

    fn button(
        &self,
        ui: &mut Ui,
        id: &str,
        face: &Node,
        look: Look,
        open: bool,
        go: &mut Option<SurfaceGo>,
    ) {
        let words = Self::button_words(id, face);
        let enabled = open && !self.pressed.iter().any(|p| p == id);
        let mut draw = |ui: &mut Ui| {
            let response = if enabled {
                Self::button_widget(ui, &words, look)
            } else {
                ui.add_enabled_ui(false, |ui| Self::button_widget(ui, &words, look))
                    .inner
            };
            if self.busy == Some(id) {
                let t = theme::tokens(ui.ctx());
                Spin::spinner(ui, theme::SPINNER_SMALL, t.muted);
            }
            if enabled && response.clicked() {
                *go = Some(SurfaceGo::Press(id.to_owned()));
            }
        };
        if ui.layout().is_horizontal() {
            draw(ui);
        } else {
            ui.horizontal(draw);
        }
    }

    fn button_widget(ui: &mut Ui, words: &str, look: Look) -> egui::Response {
        match look {
            Look::Main => widgets::main_button(ui, words),
            Look::Link => widgets::link(ui, words, false),
            Look::Plain => controls::box_button(ui, words),
        }
    }

    fn text_field(
        ui: &mut Ui,
        label: &str,
        value: &str,
        hint: &str,
        kind: FieldKind,
    ) -> Option<Held> {
        let mut text = value.to_owned();
        let edit = match kind {
            FieldKind::Long => TextEdit::multiline(&mut text),
            FieldKind::Short | FieldKind::Number | FieldKind::Hidden => {
                crate::controls::field(&mut text)
            }
        }
        .hint_text(hint)
        .password(kind == FieldKind::Hidden);
        let response = ui.add(edit);
        let enabled = ui.is_enabled();
        let name = if label.is_empty() { hint } else { label };
        response.widget_info(|| WidgetInfo::labeled(Role::TextInput, enabled, name));
        if kind == FieldKind::Number {
            text.retain(|c| c.is_ascii_digit() || matches!(c, '.' | '-'));
        }
        (response.changed() && text != value).then_some(Held::Text(text))
    }

    fn choice(ui: &mut Ui, node: &Node) -> Option<Held> {
        let Node::Choice {
            id,
            label,
            options,
            picked,
            many,
            chips,
            search,
            ..
        } = node
        else {
            return None;
        };
        let mut shown: Vec<&(String, String)> = options.iter().collect();
        if *search {
            let needle = Self::filter(ui, id, label).to_lowercase();
            shown.retain(|(_, words)| words.to_lowercase().contains(&needle));
        }
        let mut out = None;
        let draw = |ui: &mut Ui| {
            for (value, words) in shown {
                let on = picked.contains(value);
                let hit = if *chips {
                    let hit = ui.selectable_label(on, words.as_str());
                    crate::widgets::chosen(ui, on, hit).clicked()
                } else if *many {
                    let mut tick = on;
                    controls::checkbox(ui, &mut tick, words).changed()
                } else {
                    ui.scope(|ui| {
                        crate::widgets::radio_ink(ui, on);
                        ui.radio(on, words.as_str()).clicked()
                    })
                    .inner
                };
                if hit {
                    out = Some(Held::Picked(Self::toggled(picked, value, *many)));
                }
            }
        };
        if *chips {
            ui.horizontal_wrapped(draw);
        } else {
            draw(ui);
        }
        out
    }

    fn filter(ui: &mut Ui, id: &str, label: &str) -> String {
        let key = ui.make_persistent_id(("filter", id));
        let mut words = ui.data(|d| d.get_temp::<String>(key)).unwrap_or_default();
        let response = ui.add(crate::controls::field(&mut words).hint_text("Filter"));
        let enabled = ui.is_enabled();
        response.widget_info(|| {
            WidgetInfo::labeled(Role::TextInput, enabled, format!("Filter {label}"))
        });
        ui.data_mut(|d| d.insert_temp(key, words.clone()));
        words
    }

    fn toggled(picked: &[String], value: &str, many: bool) -> Vec<String> {
        if !many {
            return vec![value.to_owned()];
        }
        let mut now: Vec<String> = picked.iter().filter(|p| *p != value).cloned().collect();
        if now.len() == picked.len() {
            now.push(value.to_owned());
        }
        now
    }

    fn modal(
        &self,
        ui: &mut Ui,
        id: &str,
        trigger: &Node,
        content: &Node,
        go: &mut Option<SurfaceGo>,
    ) {
        let key = ui.make_persistent_id(("modal", id));
        let mut from_trigger = None;
        self.node(ui, trigger, &mut from_trigger);
        match from_trigger {
            Some(SurfaceGo::Press(_)) => {
                ui.data_mut(|d| d.insert_temp(key, true));
            }
            Some(other) => *go = Some(other),
            None => {}
        }
        if ui.data(|d| d.get_temp::<bool>(key)).unwrap_or_default() {
            let shown =
                Dialog::modal(ui.ctx(), key).show(ui.ctx(), |ui| self.node(ui, content, go));
            if shown.should_close() {
                ui.data_mut(|d| d.remove::<bool>(key));
            }
        }
    }

    fn tabs(&self, ui: &mut Ui, id: &str, tabs: &[(String, Node)], go: &mut Option<SurfaceGo>) {
        let key = ui.make_persistent_id(("tabs", id));
        let stored = ui.data(|d| d.get_temp::<String>(key));
        let mut picked = stored
            .as_deref()
            .and_then(|name| tabs.iter().position(|(title, _)| title == name))
            .unwrap_or(0);
        ui.horizontal(|ui| {
            for (at, (title, _)) in tabs.iter().enumerate() {
                let tab = ui.selectable_label(at == picked, title.as_str());
                if crate::widgets::chosen(ui, at == picked, tab).clicked() {
                    picked = at;
                }
            }
        });
        if let Some((title, child)) = tabs.get(picked) {
            ui.data_mut(|d| d.insert_temp(key, title.clone()));
            self.node(ui, child, go);
        }
    }
}
