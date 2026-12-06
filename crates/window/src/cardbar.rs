use crate::ask::Ask;
use crate::cardouts::Outs;
use crate::chatstate::ChatUse;
use crate::inplace::InPlace;
use crate::minepress::MinePress;
use crate::myprs::{Card, Tell, TellMove, TicketStop};
use crate::pending::{Control, Intent, Pending};
use crate::prw::{CardAction, TicketPress};
use crate::rowactions::{RowAction, Show};
use crate::waitform::WaitForm;
use eframe::egui::{self, Response, RichText, Ui};
use prw_ui::chatbutton::ChatButton;
use prw_ui::theme;
use prw_ui::widgets;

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
        let fix_on = shown(&Control::AutoFix, card.auto.auto_fix);
        let mut action = None;
        ui.vertical(|ui| {
            ui.horizontal_wrapped(|ui| {
                let mut auto_fix = fix_on;
                let waits = pending.waits(&Control::AutoFix, &card.key);
                let fix_label = ui.label(RichText::new("Auto-fix").color(t.muted));
                let fix_switch = widgets::pending(ui, waits, |ui| {
                    widgets::switch(ui, &mut auto_fix, "Auto-fix").labelled_by(fix_label.id)
                });
                if fix_switch.changed() {
                    action = Some(CardAction::AutoFix {
                        key: card.key.clone(),
                        repo: card.repo.clone(),
                        number: card.number,
                        on: auto_fix,
                    });
                }

                ui.add_space(theme::BAR_GAP);
                let push_colour = if fix_on { t.muted } else { t.dim };
                ui.add_enabled_ui(fix_on, |ui| {
                    let mut auto_push = shown(&Control::AutoPush, card.auto.auto_push);
                    let waits = pending.waits(&Control::AutoPush, &card.key);
                    let push_label = ui.label(RichText::new("Auto-push").color(push_colour));
                    let push_switch = widgets::pending(ui, waits, |ui| {
                        widgets::switch(ui, &mut auto_push, "Auto-push").labelled_by(push_label.id)
                    });
                    if push_switch.changed() {
                        action = Some(CardAction::AutoPush {
                            key: card.key.clone(),
                            repo: card.repo.clone(),
                            number: card.number,
                            on: auto_push,
                        });
                    }
                });
                if card.stopped.is_some() {
                    ui.add_space(theme::BAR_GAP);
                    ui.label(
                        RichText::new("Nothing starts by itself, with Auto-fix on too.")
                            .color(t.muted),
                    );
                }
            });
            for control in [Control::AutoFix, Control::AutoPush] {
                if let Some(why) = pending.reason(&control, &card.key) {
                    widgets::refused(ui, why);
                }
            }
        });
        action
    }

    fn offers(ui: &mut Ui, card: &Card, outs: &mut Outs) -> Option<CardAction> {
        let did = card.did.as_ref();
        ui.add_space(theme::ROW_GAP);
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(theme::WIDE_GAP, theme::ROW_GAP);
            if let Some(pressed) = Self::resume(ui, card, outs.pending) {
                action = Some(pressed);
            }
            let chat = ChatButton {
                about: &card.key,
                words: true,
                unread: false,
            };
            if chat.show(ui).clicked() {
                *outs.show = Some(Show::Chat(ChatUse::pr(&card.key, card.ticket.as_deref())));
            }
            if card.stopped.is_none() {
                action = Self::go(ui, card, outs.pending).or(action.take());
            }
            if card.send_all {
                let tip = "The open findings not told yet, to the PR's ticket's session in one message";
                let all = Self::press(card, MinePress::Send { id: None });
                let place = InPlace::of(outs.pending, &all);
                if !place.draw(ui) && Self::words(ui, "Send all to my session", tip).clicked() {
                    action = Some(all);
                }
                place.reason(ui);
            }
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
        });
        action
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

    fn go(ui: &mut Ui, card: &Card, pending: &Pending) -> Option<CardAction> {
        let go = card.go.as_ref()?;
        let action = CardAction::Press {
            key: card.key.clone(),
            repo: card.repo.clone(),
            number: card.number,
            word: go.word.clone(),
        };
        let place = InPlace::of(pending, &action);
        let pressed = !place.draw(ui)
            && ui
                .add_enabled_ui(!go.off, |ui| Self::words(ui, &go.words, &go.tip))
                .inner
                .clicked();
        place.reason(ui);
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

    fn tell(ui: &mut Ui, card: &Card, tell: &Tell, outs: &mut Outs) -> Option<CardAction> {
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

    fn stop(ui: &mut Ui, stop: &TicketStop, outs: &mut Outs) {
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
