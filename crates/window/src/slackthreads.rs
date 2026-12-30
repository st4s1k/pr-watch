use eframe::egui::{RichText, Ui};
use prw_answers::slack::SlackThread;
use prw_ui::controls;
use prw_ui::summaryfold::SummaryFold;
use prw_ui::theme;

use crate::detail::Detail;
use crate::folds::Folds;

pub struct SlackThreadsView;

impl SlackThreadsView {
    pub fn show(ui: &mut Ui, folds: &mut Folds, card_key: &str, threads: &[SlackThread]) {
        if threads.is_empty() {
            return;
        }
        let fold_key = Folds::part(card_key, "slack_threads");
        let count = threads.len().to_string();
        let hint = if threads.len() == 1 {
            "1 linked thread".to_string()
        } else {
            format!("{} linked threads", threads.len())
        };
        if !Detail::summary_fold(ui, folds, &fold_key, true, "Slack threads", &count, &hint) {
            return;
        }
        let t = theme::tokens(ui.ctx());
        SummaryFold::body(ui, |ui| {
            for thread in threads {
                let place = if thread.channel_name.is_empty() {
                    thread.channel.clone()
                } else {
                    format!("#{}", thread.channel_name)
                };
                let replies = match thread.replies {
                    0 => String::new(),
                    1 => "1 reply".to_string(),
                    n => format!("{n} replies"),
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(&place)
                            .font(theme::semibold(theme::BODY))
                            .color(t.text),
                    );
                    if !thread.user.is_empty() {
                        ui.label(RichText::new(&thread.user).color(t.muted));
                    }
                    if !replies.is_empty() {
                        ui.label(RichText::new(replies).color(t.muted));
                    }
                    if !thread.link.is_empty() {
                        controls::web_link(ui, "Open in Slack ↗", &thread.link);
                    }
                });
                let preview = preview_words(&thread.text, 120);
                if !preview.is_empty() {
                    ui.label(RichText::new(preview).color(t.muted));
                }
                ui.add_space(theme::ROW_GAP);
            }
        });
    }
}

pub(crate) fn preview_words(text: &str, max_chars: usize) -> String {
    let single: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if single.chars().count() <= max_chars {
        return single;
    }
    let cut: String = single.chars().take(max_chars).collect();
    format!("{cut}…")
}
