use crate::ask::Ask;
use crate::autoreview::AutoReviewRow;
use crate::cardouts::Outs;
use crate::chatstate::ChatUse;
use crate::claimask::ClaimTarget;
use crate::did::DidPanel;
use crate::inplace::InPlace;
use crate::minepress::MinePress;
use crate::myprs::{Card, Tell, TellMove, TicketClaim, TicketStop};
use crate::pending::{Control, Intent, Listed, Pending};
use crate::prw::{CardAction, TicketPress};
use crate::reviewask::ReviewAsk;
use crate::rowactions::{RowAction, Show};
use crate::waitform::WaitForm;
use eframe::egui::{self, containers::Sides, Response, RichText, Ui};
use prw_ui::chatbutton::ChatButton;
use prw_ui::theme;
use prw_ui::widgets;

struct OfferOuts<'a> {
    pending: &'a Pending,
    show: &'a mut Option<Show>,
    did_wanted: &'a mut Option<(String, prw_types::PrNumber, DidPanel)>,
    wait: &'a mut Option<WaitForm>,
    asking: &'a mut Option<Ask>,
    review_ask: &'a mut Option<ReviewAsk>,
}

pub struct CardBar;

impl CardBar {
    pub fn show(ui: &mut Ui, card: &Card, outs: &mut Outs) -> Option<CardAction> {
        let switches = Self::switches(ui, card, outs.pending);
        let offers = Self::offers(ui, card, outs);
        switches.or(offers)
    }

    fn switches(ui: &mut Ui, card: &Card, pending: &Pending) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        let shown = |control: &Control, now: bool| match pending.intent(control, &card.key) {
            Some(Intent::On(on)) => on,
            _ => now,
        };
        let claimed = card.ticket_claim.as_ref();
        let fix_enabled = claimed.is_none();
        let fix_on = shown(&Control::AutoFix, card.auto.auto_fix);
        let push_enabled = fix_enabled && fix_on;
        let mut action = None;
        ui.vertical(|ui| {
            egui::Grid::new(("cardbar_switches", &card.key))
                .num_columns(2)
                .spacing(egui::vec2(theme::BAR_GAP, theme::ROW_GAP))
                .show(ui, |ui| {
                    let fix_colour = if fix_enabled { t.text } else { t.dim };
                    let mut auto_fix = fix_on;
                    let fix_waits = pending.waits(&Control::AutoFix, &card.key);
                    let fix_label = ui
                        .add_enabled_ui(fix_enabled, |ui| {
                            ui.label(RichText::new("Auto-fix").color(fix_colour))
                        })
                        .inner;
                    let fix_switch = ui
                        .add_enabled_ui(fix_enabled, |ui| {
                            widgets::pending(ui, fix_waits, |ui| {
                                widgets::switch(ui, &mut auto_fix, "Auto-fix")
                                    .labelled_by(fix_label.id)
                            })
                        })
                        .inner;
                    if let Some(claim) = claimed {
                        fix_label.on_disabled_hover_text(&claim.hover);
                        fix_switch.clone().on_disabled_hover_text(&claim.hover);
                    }
                    if fix_switch.changed() {
                        action = Some(CardAction::AutoFix {
                            key: card.key.clone(),
                            repo: card.repo.clone(),
                            number: card.number,
                            on: auto_fix,
                        });
                    }
                    ui.end_row();

                    let push_colour = if push_enabled { t.text } else { t.dim };
                    let mut auto_push = shown(&Control::AutoPush, card.auto.auto_push);
                    let push_waits = pending.waits(&Control::AutoPush, &card.key);
                    let push_label = ui
                        .add_enabled_ui(push_enabled, |ui| {
                            ui.label(RichText::new("Auto-push").color(push_colour))
                        })
                        .inner;
                    let push_switch = ui
                        .add_enabled_ui(push_enabled, |ui| {
                            widgets::pending(ui, push_waits, |ui| {
                                widgets::switch(ui, &mut auto_push, "Auto-push")
                                    .labelled_by(push_label.id)
                            })
                        })
                        .inner;
                    if let Some(claim) = claimed {
                        push_label.on_disabled_hover_text(&claim.hover);
                        push_switch.clone().on_disabled_hover_text(&claim.hover);
                    }
                    if push_switch.changed() {
                        action = Some(CardAction::AutoPush {
                            key: card.key.clone(),
                            repo: card.repo.clone(),
                            number: card.number,
                            on: auto_push,
                        });
                    }
                    ui.end_row();

                    if let Some(line) = card.auto_review.as_ref() {
                        let pressed = AutoReviewRow {
                            key: &card.key,
                            repo: &card.repo,
                            number: card.number,
                            line,
                            pending,
                            list: Listed::MyPrs,
                        }
                        .show_in_grid(ui);
                        if pressed.is_some() {
                            action = pressed;
                        }
                    }
                });
            if card.stopped.is_some() {
                ui.label(
                    RichText::new("Nothing starts by itself, with Auto-fix on too.").color(t.muted),
                );
            }
            for control in [
                Control::AutoFix,
                Control::AutoPush,
                Control::PrAutoReview(Listed::MyPrs),
            ] {
                if let Some(why) = pending.reason(&control, &card.key) {
                    widgets::refused(ui, why);
                }
            }
        });
        action
    }

    fn offers(ui: &mut Ui, card: &Card, outs: &mut Outs) -> Option<CardAction> {
        ui.add_space(theme::ROW_GAP);
        let mut action = None;
        let pending = outs.pending;
        let mut offer_outs = OfferOuts {
            pending,
            show: outs.show,
            did_wanted: outs.did_wanted,
            wait: outs.wait,
            asking: outs.asking,
            review_ask: outs.review_ask,
        };
        match &card.ticket_claim {
            Some(claim) => {
                let mut want_claim = false;
                Sides::new().shrink_left().show(
                    ui,
                    |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing =
                                egui::vec2(theme::WIDE_GAP, theme::ROW_GAP);
                            action = Self::read_offers(ui, card, &mut offer_outs, true);
                        });
                    },
                    |ui| {
                        want_claim = Self::claim(ui, claim, pending);
                    },
                );
                if want_claim {
                    *outs.claim_wanted = Some(ClaimTarget {
                        key: claim.key.clone(),
                        version: String::new(),
                    });
                }
            }
            None => {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(theme::WIDE_GAP, theme::ROW_GAP);
                    action = Self::read_offers(ui, card, &mut offer_outs, false);
                });
            }
        }
        action
    }

    fn read_offers(
        ui: &mut Ui,
        card: &Card,
        outs: &mut OfferOuts,
        claimed: bool,
    ) -> Option<CardAction> {
        let did = card.did.as_ref();
        let mut action = None;
        if !claimed {
            if let Some(pressed) = Self::resume(ui, card, outs.pending) {
                action = Some(pressed);
            }
        }
        let chat = ChatButton {
            about: &card.key,
            words: true,
            unread: false,
        };
        if chat.show(ui).clicked() {
            *outs.show = Some(Show::Chat(ChatUse::pr(&card.key, card.ticket.as_deref())));
        }
        if claimed || card.stopped.is_none() {
            action = Self::go(ui, card, outs).or(action.take());
        }
        if !claimed && card.send_all {
            let tip = "The open findings not told yet, to the PR's ticket's session in one message";
            let all = Self::press(card, MinePress::Send { id: None });
            let place = InPlace::of(outs.pending, &all);
            if !place.draw(ui) && Self::words(ui, "Send all to my session", tip).clicked() {
                action = Some(all);
            }
            place.reason(ui);
        }
        if !claimed {
            if let Some(tell) = &card.tell {
                action = Self::tell(ui, card, tell, outs).or(action.take());
            }
            if !card.wait_ticket.is_empty() {
                let tip = format!(
                    "This PR and the ones on it, or every PR of {}, turn amber; Merge holds them until you clear it",
                    card.wait_ticket
                );
                let control = MinePress::wait_set(&card.wait_ticket);
                let place = InPlace::at(outs.pending, control, card.key.clone());
                if !place.draw(ui) && Self::words(ui, "Wait for someone", &tip).clicked() {
                    *outs.wait = Some(WaitForm::new(card));
                }
                place.reason(ui);
            }
            if let Some(stop) = &card.ticket_stop {
                Self::stop(ui, stop, outs);
            }
        }
        if let Some(panel) = did {
            let tip = "Every step and what it did, in a panel";
            if Self::words(ui, "What it did", tip).clicked() {
                *outs.did_wanted = Some((card.repo.clone(), card.number, panel.clone()));
            }
        }
        let stages = prw_ui::widgets::tooltip(
            RowAction::chip(ui, "Stages"),
            "Where this PR is: its steps, Review to Merged",
        );
        if stages.clicked() {
            *outs.show = Some(Show::Pr(card.key.clone()));
        }
        action
    }

    fn claim(ui: &mut Ui, claim: &TicketClaim, pending: &Pending) -> bool {
        let control = Control::Word("ticket-unclaim".into());
        let place = InPlace::at(pending, control, claim.key.clone());
        let clicked = !place.draw(ui) && widgets::stop_link(ui, "Claim").clicked();
        place.reason(ui);
        clicked
    }

    fn words(ui: &mut Ui, words: &str, tip: &str) -> Response {
        widgets::link(ui, words, false).on_hover_text(tip)
    }

    fn press(card: &Card, press: MinePress) -> CardAction {
        CardAction::Mine {
            key: card.key.clone(),
            repo: card.repo.clone(),
            number: card.number,
            press,
        }
    }

    fn go(ui: &mut Ui, card: &Card, outs: &mut OfferOuts) -> Option<CardAction> {
        let go = card.go.as_ref()?;
        let action = CardAction::Press {
            key: card.key.clone(),
            repo: card.repo.clone(),
            number: card.number,
            word: go.word.clone(),
        };
        let place = InPlace::of(outs.pending, &action);
        let pressed = if place.draw(ui) {
            false
        } else {
            let response = ui
                .add_enabled_ui(!go.off, |ui| Self::words(ui, &go.words, &go.tip))
                .inner;
            let response = if go.off && !go.tip.is_empty() {
                response.on_disabled_hover_text(&go.tip)
            } else {
                response
            };
            response.clicked()
        };
        place.reason(ui);
        if pressed && go.asks {
            let ask = ReviewAsk::new(&card.key, &card.repo, card.number, &card.title, action);
            *outs.review_ask = Some(ask);
            return None;
        }
        pressed.then_some(action)
    }

    fn resume(ui: &mut Ui, card: &Card, pending: &Pending) -> Option<CardAction> {
        let stopped = card.stopped.as_ref()?;
        let action = CardAction::Press {
            key: card.key.clone(),
            repo: card.repo.clone(),
            number: card.number,
            word: "pr-resume".into(),
        };
        let place = InPlace::of(pending, &action);
        let tip = format!("Resumes from {} and starts its session again", stopped.left);
        let pressed = !place.draw(ui) && Self::words(ui, "Resume", &tip).clicked();
        pressed.then_some(action)
    }

    fn tell(ui: &mut Ui, card: &Card, tell: &Tell, outs: &mut OfferOuts) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        if !tell.name.is_empty() {
            ui.label(RichText::new(format!("Session {}", tell.name)).color(t.muted));
        }
        let mut action = None;
        for one in &tell.moves {
            let go = Self::press(
                card,
                MinePress::Tell {
                    how: one.word.clone(),
                    session: tell.session.clone(),
                    name: tell.name.clone(),
                },
            );
            let place = InPlace::of(outs.pending, &go);
            let clicked = !place.draw(ui) && Self::words(ui, &one.words, &one.tip).clicked();
            place.reason(ui);
            if !clicked {
                continue;
            }
            match Self::ask_of(card, tell, one, &go) {
                Some(ask) => *outs.asking = Some(ask),
                None => action = Some(go),
            }
        }
        action
    }

    fn ask_of(card: &Card, tell: &Tell, one: &TellMove, go: &CardAction) -> Option<Ask> {
        if one.word != "throw" {
            return None;
        }
        let n = tell.leftovers.len();
        let title = format!(
            "Set aside {n} leftover file{} of {}#{} and start the fix on a clean copy?",
            if n == 1 { "" } else { "s" },
            card.repo,
            card.number
        );
        let mut sub = vec!["They are kept in a git stash until the PR merges.".to_string()];
        sub.extend(tell.leftovers.iter().cloned());
        Some(Ask::new(&title, &sub.join("\n"), "Set aside", go.clone()))
    }

    fn stop(ui: &mut Ui, stop: &TicketStop, outs: &mut OfferOuts) {
        let tip = "Ends the ticket's session; its branch and plan stay";
        let control = Control::Word("ticket-stop".into());
        let place = InPlace::at(outs.pending, control, stop.key.clone());
        if !place.draw(ui)
            && widgets::stop_link(ui, "Stop the ticket's session")
                .on_hover_text(tip)
                .clicked()
        {
            let go = CardAction::Ticket {
                key: stop.key.clone(),
                version: stop.version.clone(),
                press: TicketPress::Stop,
            };
            let title = format!("Stop the session on {}?", stop.key);
            let sub = "Its session ends. Its PRs stay open.";
            *outs.asking = Some(Ask::new(&title, sub, "Stop", go));
        }
        place.reason(ui);
    }
}
