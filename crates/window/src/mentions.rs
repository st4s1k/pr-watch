use std::sync::mpsc::Receiver;

use eframe::egui::{Frame, Margin, RichText, ScrollArea, Sense, Stroke, Ui};
use prw_answers::slack::{MentionsAnswer, SlackMention};
use prw_types::clock;
use prw_ui::controls;
use prw_ui::theme;

use crate::prw::Prw;
use crate::reading::Reading;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MentionsGo {
    MarkRead { channel: String, ts: String },
    Refresh,
}

#[derive(Default)]
pub struct MentionsState {
    pub answer: Option<MentionsAnswer>,
    reading: Option<Receiver<Result<MentionsAnswer, String>>>,
    marking: Option<Receiver<Result<String, String>>>,
}

impl MentionsState {
    pub fn enabled(&self) -> bool {
        self.answer.as_ref().is_some_and(|a| a.enabled)
    }

    pub fn unread(&self) -> usize {
        self.answer.as_ref().map_or(0, |a| a.unread)
    }

    pub fn read(&mut self, prw: &dyn Prw) {
        if self.reading.is_some() {
            return;
        }
        self.reading = Some(prw.mentions());
    }

    pub fn poll(&mut self, prw: &dyn Prw) {
        if let Some(rx) = &self.reading {
            if let Some(result) = Reading::recv(rx, "Reading Slack mentions") {
                if let Ok(answer) = result {
                    self.answer = Some(answer);
                }
                self.reading = None;
            }
        }
        if let Some(rx) = &self.marking {
            if Reading::recv(rx, "Marking Slack message read").is_some() {
                self.marking = None;
                self.read(prw);
            }
        }
    }

    pub fn go(&mut self, action: MentionsGo, prw: &dyn Prw) {
        match action {
            MentionsGo::Refresh => self.read(prw),
            MentionsGo::MarkRead { channel, ts } => {
                if let Some(answer) = &mut self.answer {
                    for item in &mut answer.items {
                        if item.channel == channel && item.ts == ts && item.unread {
                            item.unread = false;
                            answer.unread = answer.unread.saturating_sub(1);
                        }
                    }
                }
                self.marking = Some(prw.mark_slack_read(channel, ts));
            }
        }
    }
}

pub struct MentionsPane<'a> {
    pub state: &'a MentionsState,
}

impl MentionsPane<'_> {
    pub fn ui(&self, ui: &mut Ui) -> Option<MentionsGo> {
        let t = theme::tokens(ui.ctx());
        let mut action = None;
        Frame::new()
            .inner_margin(Margin::symmetric(theme::PANE_PAD, theme::PAD_MARGIN))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Mentions")
                            .font(theme::semibold(theme::TITLE))
                            .color(t.text),
                    );
                    let unread = self.state.unread();
                    if unread > 0 {
                        ui.label(RichText::new(format!("{unread} unread")).color(t.amber));
                    }
                    if controls::box_button(ui, "Refresh").clicked() {
                        action = Some(MentionsGo::Refresh);
                    }
                });
                ui.add_space(theme::ROW_GAP);
                let items = self
                    .state
                    .answer
                    .as_ref()
                    .map_or(&[][..], |a| a.items.as_slice());
                if items.is_empty() {
                    ui.label(
                        RichText::new("No mentions or unread Slack messages yet.").color(t.muted),
                    );
                    return;
                }
                let now = clock::now();
                ScrollArea::vertical()
                    .id_salt("slack_mentions_list")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = theme::ROW_GAP;
                        for item in items {
                            if let Some(go) = Self::row(ui, item, now) {
                                action = Some(go);
                            }
                        }
                    });
            });
        action
    }

    fn row(ui: &mut Ui, item: &SlackMention, now: i64) -> Option<MentionsGo> {
        let t = theme::tokens(ui.ctx());
        let mut action = None;
        let place = if item.channel_kind == "direct" {
            "DM".to_string()
        } else if !item.channel_name.is_empty() {
            format!("#{}", item.channel_name)
        } else {
            item.channel.clone()
        };
        let preview = crate::slackthreads::preview_words(&item.text, 120);
        let when = if item.at > 0 {
            clock::when(item.at, now)
        } else {
            String::new()
        };
        let resp = Frame::new()
            .fill(t.card)
            .stroke(Stroke::new(
                theme::KIT_STROKE,
                if item.unread { t.amber } else { t.edge },
            ))
            .corner_radius(theme::corner())
            .inner_margin(Margin::symmetric(theme::PANE_PAD, theme::PAD_MARGIN))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    if item.unread {
                        controls::dot(ui, t.amber, true);
                    }
                    ui.label(
                        RichText::new(&place)
                            .font(theme::semibold(theme::BODY))
                            .color(t.text),
                    );
                    if !item.user.is_empty() {
                        ui.label(RichText::new(&item.user).color(t.muted));
                    }
                    if !when.is_empty() {
                        ui.label(RichText::new(when).color(t.muted));
                    }
                    if !item.link.is_empty() {
                        let link_text = RichText::new("Open in Slack ↗")
                            .font(theme::regular(theme::BODY))
                            .color(theme::Tone::Blue.colour(t));
                        if ui.link(link_text).clicked() {
                            prw_ui::weburl::WebUrl::open(ui.ctx(), &item.link);
                            if item.unread {
                                action = Some(MentionsGo::MarkRead {
                                    channel: item.channel.clone(),
                                    ts: item.ts.clone(),
                                });
                            }
                        }
                    }
                    if item.unread && controls::box_button(ui, "Mark read").clicked() {
                        action = Some(MentionsGo::MarkRead {
                            channel: item.channel.clone(),
                            ts: item.ts.clone(),
                        });
                    }
                });
                ui.add_space(theme::TIGHT_GAP);
                let text_resp = ui.add(
                    eframe::egui::Label::new(RichText::new(preview).color(t.text))
                        .sense(Sense::click()),
                );
                if text_resp.clicked() && item.unread {
                    action = Some(MentionsGo::MarkRead {
                        channel: item.channel.clone(),
                        ts: item.ts.clone(),
                    });
                }
            })
            .response;
        if resp.clicked() && item.unread && action.is_none() {
            action = Some(MentionsGo::MarkRead {
                channel: item.channel.clone(),
                ts: item.ts.clone(),
            });
        }
        action
    }
}
