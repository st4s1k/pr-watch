use crate::cardouts::Outs;
use crate::foldbody::FoldBody;
use crate::inplace::InPlace;
use crate::minepress::MinePress;
use crate::myprs::{Card, HoldCondition, HoldPr};
use crate::pending::Pending;
use crate::prw::CardAction;
use crate::rowactions::Show;
use eframe::egui::{RichText, Ui};
use prw_types::PrKey;
use prw_ui::codeblock::CodeBlock;
use prw_ui::splitrow::SplitRow;
use prw_ui::{controls, theme, widgets};

const YOU_CHECK: &str = "you check";
const CANNOT_RUN: &str = "PR Watch cannot run this one. Run it, then mark it.";
const GONE: &str = "closed unmerged: it will not come";

pub struct HoldConditions;

impl HoldConditions {
    pub fn show(
        ui: &mut Ui,
        card: &Card,
        list: &[HoldCondition],
        outs: &mut Outs,
    ) -> Option<CardAction> {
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
        condition: &HoldCondition,
        n: usize,
        outs: &mut Outs,
    ) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        let status = condition.status.as_str();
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
            + SplitRow::label_w(ui, condition.text.as_str()))
        .min(theme::KIT_INLINE_WIDTH);
        let ((), pressed) = SplitRow::wrap(right_w, left_min).show(
            ui,
            |ui| {
                ui.label(RichText::new(mark).color(mark_colour));
                ui.label(RichText::new(&condition.text).color(t.text));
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
            if let Some(check) = &condition.check {
                if check.kind.as_deref() == Some("link") {
                    controls::web_link(ui, &format!("{} \u{2197}", check.text), &check.text);
                } else if check.kind.is_some() {
                    CodeBlock::show(ui, &check.text);
                }
            }
            if let Some(pr) = &condition.pr {
                Self::pr(ui, pr, condition.gone, outs.show);
            }
            for named in &condition.names {
                Self::pr(ui, named, false, outs.show);
            }
            if status == YOU_CHECK {
                ui.label(RichText::new(CANNOT_RUN).color(t.muted));
            }
            if let Some(marked) = &condition.marked {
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

    fn pr(ui: &mut Ui, pr: &HoldPr, gone: bool, show: &mut Option<Show>) {
        let t = theme::tokens(ui.ctx());
        let (key, state, seen, url) = (&pr.key, pr.state.as_str(), pr.seen.as_str(), &pr.url);
        let colour = match state {
            _ if !seen.is_empty() => t.faint,
            "review needed" => t.amber,
            "approved" => t.green,
            "merged" => t.violet,
            "closed" => t.red,
            _ => t.muted,
        };
        ui.horizontal_wrapped(|ui| {
            let shown = PrKey::shown_of(key);
            if pr.mine {
                if widgets::link(ui, &shown, false).clicked() {
                    *show = Some(Show::Mine(key.clone()));
                }
            } else if url.is_empty() {
                ui.label(RichText::new(&shown).color(t.text));
            } else {
                controls::web_link(ui, &format!("{shown} \u{2197}"), url);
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
