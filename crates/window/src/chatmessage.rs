use crate::chat::{Attached, AttachedUi, Form, Message, Source};
use crate::chatactivity::{ActivityView, TraceGo};
use crate::chatcopy::ChatCopy;
use crate::chatround::{RoundCardShow, RoundState};
use crate::chatsurface::ChatSurface;
use crate::chattext::{ChatText, ChatView};
use eframe::egui::text_selection::LabelSelectionState;
use eframe::egui::{
    Align, Color32, Context, CornerRadius, Frame, Image, Layout, Margin, OpenUrl, OutputCommand,
    Plugin, Rect, Response, RichText, Sense, Stroke, Ui, UiBuilder, Vec2,
};
use prw_ui::controls;
use prw_ui::splitrow::SplitRow;
use prw_ui::surface::Held;
use prw_ui::surfaceview::{SurfaceGo, SurfaceView};
use prw_ui::theme::{self, Palette};
use prw_ui::widgets;
use serde_json::Value;
use std::cell::Cell;
use std::path::PathBuf;

pub(crate) const BUBBLE_SHARE: f32 = 0.88;

#[derive(Clone, Debug, Default)]
struct ChatSelection {
    text: String,
}

impl Plugin for ChatSelection {
    fn debug_name(&self) -> &'static str {
        "ChatSelection"
    }

    fn on_end_pass(&mut self, ui: &mut Ui) {
        if !ui
            .ctx()
            .plugin::<LabelSelectionState>()
            .lock()
            .has_selection()
        {
            self.text.clear();
            return;
        }
        ui.ctx().output(|out| {
            for cmd in &out.commands {
                if let OutputCommand::TextSelectionSettled(words) = cmd {
                    self.text.clone_from(words);
                }
            }
        });
    }
}

impl ChatSelection {
    fn text(ctx: &Context) -> String {
        ChatCopy::register(ctx);
        let has = ctx
            .plugin_or_default::<LabelSelectionState>()
            .lock()
            .has_selection();
        let plugin = ctx.plugin_or_default::<Self>();
        let mut lock = plugin.lock();
        if !has {
            lock.text.clear();
            return String::new();
        }
        lock.text.clone()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum MessageGo {
    Undo(i64),
    Quote(String),
    Card(String),
    Again,
    Widget(String),
    WidgetWrite(String, Held),
    CloseWidget,
    Picture(usize),
    Round(Value),
    Reply,
    ToggleTrace,
    File(PathBuf),
}

pub struct MessageView<'a> {
    pub message: &'a Message,
    pub last: bool,
    pub run: bool,
    pub widget: Option<&'a ChatSurface>,
    pub trace_open: bool,
    pub round: RoundState,
}

impl MessageView<'_> {
    pub fn show(&self, ui: &mut Ui) -> Option<MessageGo> {
        crate::profile_fn!();
        let widget = self.widget.filter(|_| !self.message.fields.closed);
        if self.message.form() == Form::Surface && widget.is_none() {
            return None;
        }
        let gap = if self.run {
            theme::TIGHT_GAP
        } else {
            theme::SMALL_GAP
        };
        ui.add_space(gap);
        match self.message.form() {
            Form::Status => self.status(ui),
            Form::Changed => self.changed(ui),
            Form::Compacted => self.compacted(ui),
            Form::Working => None,
            Form::Surface => widget.and_then(|shown| self.surface(ui, shown)),
            Form::Asks => match self.message.fields.round.as_ref().filter(|one| one.drawn()) {
                Some(round) => round.show(ui, &self.message.fields.key, self.round),
                None => self.traced_bubble(ui),
            },
            Form::Says | Form::Card => self.traced_bubble(ui),
        }
    }

    fn traced_bubble(&self, ui: &mut Ui) -> Option<MessageGo> {
        let traced = self
            .message
            .is_the_sessions()
            .then_some(self.message.fields.activity.as_ref())
            .flatten()
            .filter(|activity| !activity.summary(activity.duration_secs).is_empty())
            .and_then(|activity| {
                let traced = ActivityView { activity }.done_fold(ui, self.trace_open);
                ui.add_space(theme::TIGHT_GAP);
                traced
            });
        let bubble = self.bubble(ui);
        match traced {
            Some(TraceGo::Fold) => Some(MessageGo::ToggleTrace),
            Some(TraceGo::File(file)) => Some(MessageGo::File(file)),
            Some(TraceGo::Stop) | None => bubble,
        }
    }

    fn surface(&self, ui: &mut Ui, shown: &ChatSurface) -> Option<MessageGo> {
        let t = theme::tokens(ui.ctx());
        let (fill, stroke) = self.paint(t);
        let wide = (ui.available_width() - theme::SMALL_GAP * 2.0).max(0.0) * BUBBLE_SHARE;
        let root = shown.node();
        let file = Cell::new(None);
        let text = |ui: &mut Ui, words: &str| {
            let blocks = ChatText::blocks(words);
            let shown = ChatView { blocks: &blocks }.show(ui);
            if let Some(path) = shown.file {
                file.set(Some(path));
            }
        };
        let view = SurfaceView {
            root: &root,
            pressed: &self.message.fields.acted,
            busy: shown.sending.as_deref(),
            fault: "",
            text: Some(&text),
        };
        ui.push_id(self.message.n, |ui| {
            Frame::new()
                .fill(fill)
                .stroke(stroke)
                .corner_radius(CornerRadius::same(theme::CARD_CORNER))
                .inner_margin(Margin::symmetric(
                    theme::SMALL_MARGIN,
                    theme::TIGHT_MARGIN * 2,
                ))
                .show(ui, |ui| {
                    ui.set_max_width(wide);
                    view.show(ui)
                })
                .inner
        })
        .inner
        .map(|go| match go {
            SurfaceGo::Press(id) => MessageGo::Widget(id),
            SurfaceGo::Write(id, held) => MessageGo::WidgetWrite(id, held),
            SurfaceGo::Close => MessageGo::CloseWidget,
        })
        .or_else(|| file.take().map(MessageGo::File))
    }

    fn status(&self, ui: &mut Ui) -> Option<MessageGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        let action = match self.message.fields.action.as_str() {
            "send-again" => Some("Send again"),
            "" => None,
            _ => Some("Start the session and send"),
        };
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(&self.message.text).color(t.muted));
            if let Some(words) = action {
                if widgets::link(ui, words, false).clicked() {
                    go = Some(MessageGo::Again);
                }
            }
        });
        go
    }

    fn changed(&self, ui: &mut Ui) -> Option<MessageGo> {
        let t = theme::tokens(ui.ctx());
        let (message, fields) = (self.message, &self.message.fields);
        let mut go = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
            controls::dot(ui, t.green, true);
            ui.label(RichText::new(&message.text).color(t.muted));
            if let (Some(old), Some(new)) = (&fields.old, &fields.new) {
                ui.label(RichText::new(old).color(t.red).strikethrough());
                ui.label(RichText::new("\u{2192}").color(t.faint));
                ui.label(RichText::new(new).color(t.green));
            }
            if fields.undone {
                ui.label(RichText::new("Undone").color(t.faint));
            } else if message.can_undo() && widgets::link(ui, "Undo", false).clicked() {
                go = Some(MessageGo::Undo(message.n));
            }
            ui.label(RichText::new(&message.time).color(t.faint));
        });
        go
    }

    fn compacted(&self, ui: &mut Ui) -> Option<MessageGo> {
        let t = theme::tokens(ui.ctx());
        let words = if self.message.time.is_empty() {
            self.message.text.clone()
        } else {
            format!("{} · {}", self.message.text, self.message.time)
        };
        divider(ui, &words, t.edge, t.muted);
        None
    }

    fn paint(&self, t: &Palette) -> (Color32, Stroke) {
        let edge = |colour: Color32| Stroke::new(theme::KIT_STROKE, colour);
        match self.message.form() {
            Form::Asks => (t.raised, edge(t.amber)),
            Form::Card | Form::Surface => (t.bg, edge(t.edge)),
            Form::Says if self.message.is_yours() => (t.blue_wash, edge(t.blue_edge)),
            Form::Says | Form::Status | Form::Changed | Form::Compacted | Form::Working => {
                (t.raised, Stroke::NONE)
            }
        }
    }

    fn bubble(&self, ui: &mut Ui) -> Option<MessageGo> {
        let t = theme::tokens(ui.ctx());
        let message = self.message;
        let (fill, stroke) = self.paint(t);
        let room = (ui.available_width() - theme::SMALL_GAP * 2.0).max(0.0);
        let wide = room * BUBBLE_SHARE;
        let layout = if message.is_yours() {
            Layout::right_to_left(Align::TOP)
        } else {
            Layout::left_to_right(Align::TOP)
        };
        let mut go = None;
        ui.with_layout(layout, |ui| {
            let shown = ui.scope_builder(UiBuilder::new().sense(Sense::click()), |ui| {
                Frame::new()
                    .fill(fill)
                    .stroke(stroke)
                    .corner_radius(CornerRadius::same(theme::CARD_CORNER))
                    .inner_margin(Margin::symmetric(
                        theme::SMALL_MARGIN,
                        theme::TIGHT_MARGIN * 2,
                    ))
                    .show(ui, |ui| {
                        ui.set_max_width(wide);
                        ui.with_layout(Layout::top_down(Align::Min), |ui| self.inside(ui, &mut go))
                            .inner
                    })
                    .inner
            });
            let target = match shown.inner {
                Some(inner) => shown.response.union(inner),
                None => shown.response,
            };
            let says = matches!(message.form(), Form::Says | Form::Asks);
            if says {
                let menu_id = target.id.with("selection_menu");
                let live = ChatSelection::text(ui.ctx());
                let mut menu_open = false;
                target.context_menu(|ui| {
                    menu_open = true;
                    let picked = ui.ctx().data_mut(|data| {
                        if let Some(kept) = data.get_temp::<String>(menu_id) {
                            kept
                        } else {
                            data.insert_temp(menu_id, live.clone());
                            live.clone()
                        }
                    });
                    if !picked.is_empty() {
                        if controls::menu_item(ui, "Copy").clicked() {
                            ui.ctx().copy_text(picked.clone());
                            ui.close();
                        }
                        if message.is_the_sessions() && controls::menu_item(ui, "Quote").clicked() {
                            go = Some(MessageGo::Quote(picked.clone()));
                            ui.close();
                        }
                    }
                    if controls::menu_item(ui, "Copy message").clicked() {
                        ui.ctx().copy_text(message.text.clone());
                        ui.close();
                    }
                    if message.is_the_sessions()
                        && controls::menu_item(ui, "Quote message").clicked()
                    {
                        go = Some(MessageGo::Quote(message.text.clone()));
                        ui.close();
                    }
                });
                if !menu_open {
                    ui.ctx().data_mut(|data| data.remove::<String>(menu_id));
                }
            }
        });
        go
    }

    fn inside(&self, ui: &mut Ui, go: &mut Option<MessageGo>) -> Option<Response> {
        let t = theme::tokens(ui.ctx());
        let message = self.message;
        let form = message.form();
        if !message.fields.attachments.is_empty() {
            Self::attached(ui, &message.fields.attachments, go);
        }
        if form == Form::Card {
            let label = if message.fields.label.is_empty() {
                &message.kind
            } else {
                &message.fields.label
            };
            ui.label(RichText::new(label).color(t.muted).small());
            if !message.fields.title.is_empty() {
                ui.label(
                    RichText::new(&message.fields.title)
                        .font(theme::semibold(theme::BODY))
                        .color(t.text),
                );
            }
        }
        let body = (!message.text.is_empty())
            .then(|| {
                let shown = ChatView {
                    blocks: &message.blocks,
                }
                .show(ui);
                if let Some(file) = shown.file {
                    *go = Some(MessageGo::File(file));
                }
                shown.response
            })
            .flatten();
        if form == Form::Card && !message.buttons.is_empty() {
            ui.horizontal(|ui| {
                for (at, label) in message.buttons.iter().enumerate() {
                    let pressed = if at == 0 {
                        widgets::main_button(ui, label).clicked()
                    } else {
                        widgets::link(ui, label, false).clicked()
                    };
                    if pressed {
                        *go = Some(MessageGo::Card(label.clone()));
                    }
                }
            });
        }
        if form == Form::Says && message.is_the_sessions() && !message.fields.sources.is_empty() {
            Self::sources(ui, &message.fields.sources);
        }
        self.foot(ui, go);
        body
    }

    fn sources(ui: &mut Ui, sources: &[Source]) {
        let t = theme::tokens(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
            ui.label(RichText::new("Read in").color(t.muted));
            for (at, source) in sources.iter().enumerate() {
                if at > 0 {
                    let word = if at == sources.len() - 1 { " and" } else { "," };
                    ui.label(RichText::new(word).color(t.muted));
                }
                let web = source.link.starts_with("http://") || source.link.starts_with("https://");
                if web {
                    if widgets::link(ui, &source.label, true).clicked() {
                        ui.ctx().open_url(OpenUrl::new_tab(&source.link));
                    }
                } else {
                    ui.label(RichText::new(&source.label).color(t.muted));
                }
            }
        });
    }

    fn attached(ui: &mut Ui, list: &[Attached], go: &mut Option<MessageGo>) {
        let t = theme::tokens(ui.ctx());
        for (at, one) in list.iter().enumerate() {
            if let Some(source) = one.thumb() {
                let opened = ui
                    .add(
                        Image::new(source)
                            .max_size(Vec2::new(ui.available_width(), theme::THUMB_SENT))
                            .sense(Sense::click())
                            .alt_text(format!("Open {}", one.name)),
                    )
                    .clicked();
                if opened {
                    *go = Some(MessageGo::Picture(at));
                }
            }
            let mark = if one.is_text() { "Text" } else { "File" };
            ui.label(RichText::new(format!("{mark}: {}", one.name)).color(t.muted));
        }
    }

    fn foot(&self, ui: &mut Ui, go: &mut Option<MessageGo>) {
        let t = theme::tokens(ui.ctx());
        let message = self.message;
        let says = matches!(message.form(), Form::Says | Form::Asks) && message.is_the_sessions();
        let waits = message.form() == Form::Asks && self.last;
        let hover_rect = Rect::from_min_size(
            ui.cursor().min,
            Vec2::new(ui.available_width().max(0.0), theme::ROW),
        )
        .expand(theme::SMALL_GAP);
        let show_actions = says && ui.rect_contains_pointer(hover_rect);
        let waits_w = if waits {
            SplitRow::small_w(ui, "Waits for you")
        } else {
            0.0
        };
        let time_w = SplitRow::small_w(ui, &message.time);
        let right_w = SplitRow::sum_w(ui, &[waits_w, time_w]);
        let left_min = if show_actions {
            SplitRow::sum_w(
                ui,
                &[
                    SplitRow::link_w(ui, "Copy", false),
                    SplitRow::link_w(ui, "Quote", false),
                ],
            )
        } else {
            0.0
        };
        SplitRow::wrap(right_w, left_min).show(
            ui,
            |ui| {
                ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
                if show_actions {
                    if widgets::link(ui, "Copy", false).clicked() {
                        ui.ctx().copy_text(message.text.clone());
                    }
                    if widgets::link(ui, "Quote", false).clicked() {
                        *go = Some(MessageGo::Quote(message.text.clone()));
                    }
                }
            },
            |ui| {
                ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
                if waits {
                    ui.label(
                        RichText::new("Waits for you")
                            .color(t.amber)
                            .small()
                            .italics(),
                    );
                }
                ui.label(RichText::new(&message.time).color(t.faint).small());
            },
        );
    }
}

fn divider(ui: &mut Ui, text: &str, line: Color32, ink: Color32) {
    let t = theme::tokens(ui.ctx());
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), theme::ROW), Sense::hover());
    response
        .widget_info(|| eframe::egui::WidgetInfo::labeled(eframe::egui::Role::Label, true, text));
    ui.painter()
        .hline(rect.x_range(), rect.center().y, Stroke::new(1.0, line));
    let galley = ui
        .painter()
        .layout_no_wrap(text.into(), theme::semibold(theme::SMALL), ink);
    let label = eframe::egui::Rect::from_center_size(
        rect.center(),
        galley.size() + Vec2::new(theme::WIDE_GAP, 0.0),
    );
    ui.painter().rect_filled(label, 0.0, t.bg);
    ui.painter()
        .galley(label.center() - galley.size() / 2.0, galley, ink);
}

pub struct NewDivider;

impl NewDivider {
    pub fn show(ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        ui.add_space(theme::SMALL_GAP);
        divider(ui, "New", t.blue_edge, t.blue);
    }
}
