use crate::cardouts::Outs;
use crate::foldbody::FoldBody;
use crate::inplace::InPlace;
use crate::minepress::MinePress;
use crate::myprs::Card;
use crate::pending::Pending;
use crate::prw::CardAction;
use crate::rowactions::Show;
use eframe::egui::{RichText, Ui};
use prw_ui::codeblock::CodeBlock;
use prw_ui::splitrow::SplitRow;
use prw_ui::{controls, theme, widgets};
use serde_json::Value;

const YOU_CHECK: &str = "you check";
const CANNOT_RUN: &str = "PR Watch cannot run this one. Run it, then mark it.";
const GONE: &str = "closed unmerged: it will not come";

pub struct HoldConditions;

impl HoldConditions {
    pub fn show(ui: &mut Ui, card: &Card, list: &[Value], outs: &mut Outs) -> Option<CardAction> {
        let mut pressed = None;
        for (at, condition) in list.iter().enumerate() {
            if at > 0 {
                ui.add_space(theme::SMALL_GAP);
            }
            pressed = Self::one(ui, card, condition, at + 1, outs).or(pressed);
        }
        pressed
    }

    fn one(
        ui: &mut Ui,
        card: &Card,
        condition: &Value,
        n: usize,
        outs: &mut Outs,
    ) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        let said = |key: &str| condition[key].as_str().unwrap_or("");
        let status = said("status");
        let (mark, word, colour, mark_colour) = match status {
            "met" => ("\u{2713}", "Met", t.green, t.green),
            "not met" => ("\u{2715}", "Not met", t.red, t.red),
            _ => ("\u{25cb}", "You check", t.amber, t.muted),
        };
        let mark_met_w = if status == YOU_CHECK {
            let go = FoldBody::press(card, MinePress::ConditionMet { n });
            let place = InPlace::of(outs.pending, &go);
            let control_w = place.words().map_or_else(
                || SplitRow::link_w(ui, "Mark met", false),
                |words| SplitRow::label_w(ui, words),
            );
            let reason_w = place.why().map_or(0.0, |why| SplitRow::small_w(ui, why));
            control_w.max(reason_w)
        } else {
            0.0
        };
        let right_w = SplitRow::sum_w(ui, &[SplitRow::label_w(ui, word), mark_met_w]);
        let left_min = (SplitRow::label_w(ui, mark)
            + ui.spacing().item_spacing.x
            + SplitRow::label_w(ui, said("text")))
        .min(theme::KIT_INLINE_WIDTH);
        let ((), pressed) = SplitRow::wrap(right_w, left_min).show(
            ui,
            |ui| {
                ui.label(RichText::new(mark).color(mark_colour));
                ui.label(RichText::new(said("text")).color(t.text));
            },
            |ui| {
                ui.label(RichText::new(word).color(colour));
                if status == YOU_CHECK {
                    ui.vertical(|ui| Self::mark_met(ui, card, n, outs.pending))
                        .inner
                } else {
                    None
                }
            },
        );
        ui.indent(("hold-condition", n), |ui| {
            let check = condition["check"]["text"].as_str().unwrap_or("");
            let kind = &condition["check"]["kind"];
            if kind == "link" {
                controls::web_link(ui, &format!("{check} \u{2197}"), check);
            } else if kind.is_string() {
                CodeBlock::show(ui, check);
            }
            if condition["pr"].is_object() {
                let gone = condition["gone"].as_bool().unwrap_or(false);
                Self::pr(ui, &condition["pr"], gone, outs.show);
            }
            for named in condition["names"].as_array().into_iter().flatten() {
                Self::pr(ui, named, false, outs.show);
            }
            if status == YOU_CHECK {
                ui.label(RichText::new(CANNOT_RUN).color(t.muted));
            }
            if let Some(marked) = condition["marked"].as_str() {
                ui.label(RichText::new(marked).color(t.muted));
            }
        });
        pressed
    }

    fn mark_met(ui: &mut Ui, card: &Card, n: usize, pending: &Pending) -> Option<CardAction> {
        let go = FoldBody::press(card, MinePress::ConditionMet { n });
        let place = InPlace::of(pending, &go);
        let tip = "PR Watch notes who marked it and when";
        let clicked =
            !place.draw(ui) && FoldBody::button(ui, "Mark met", "Mark met", tip).clicked();
        place.reason(ui);
        clicked.then_some(go)
    }

    fn pr(ui: &mut Ui, pr: &Value, gone: bool, show: &mut Option<Show>) {
        let t = theme::tokens(ui.ctx());
        let said = |key: &str| pr[key].as_str().unwrap_or("");
        let (key, state, seen, url) = (said("key"), said("state"), said("seen"), said("url"));
        let colour = match state {
            _ if !seen.is_empty() => t.faint,
            "review needed" => t.amber,
            "approved" => t.green,
            "merged" => t.violet,
            "closed" => t.red,
            _ => t.muted,
        };
        ui.horizontal_wrapped(|ui| {
            if pr["mine"].as_bool().unwrap_or(false) {
                if widgets::link(ui, key, false).clicked() {
                    *show = Some(Show::Mine(key.to_string()));
                }
            } else if url.is_empty() {
                ui.label(RichText::new(key).color(t.text));
            } else {
                controls::web_link(ui, &format!("{key} \u{2197}"), url);
            }
            for (words, colour) in [(state, colour), (seen, t.faint)] {
                if !words.is_empty() {
                    ui.label(RichText::new(words).color(colour));
                }
            }
            if gone {
                ui.label(RichText::new(GONE).color(t.muted));
            }
        });
    }
}
