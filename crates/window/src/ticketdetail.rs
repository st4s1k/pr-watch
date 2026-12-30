use crate::ask::Ask;
use crate::cardquestion::CardQuestions;
use crate::chatstate::ChatUse;
use crate::claimask::ClaimTarget;
use crate::detail::{criterion, Detail};
use crate::draftfold::DraftFold;
use crate::expand::ExpandView;
use crate::folds::Folds;
use crate::inplace::InPlace;
use crate::openterminal::OpenTerminal;
use crate::pending::{Control, Intent, Pending};
use crate::prw::{CardAction, TicketPress};
use crate::rowactions::{stages_button, Does, RowAction, RowActions, Show};
use crate::sessions::Watch;
use crate::startask::StartAsk;
use crate::ticketasks::TicketAsks;
use crate::ticketbody::TicketBody;
use crate::ticketcard::TicketCardView;
use crate::ticketchats::TicketChats;
use crate::ticketlist::TicketsState;
use crate::tickets::{
    CardDialog, CardQuestion, OtherQuestion, OwnerLine, PrState, TicketRow, Tickets,
};
use crate::ticketsteps::TicketSteps;
use crate::ticketunder::{pr_key_from_href, TicketUnder};
use eframe::egui::{containers::Sides, Frame, Margin, RichText, ScrollArea, Stroke, Ui};
use prw_types::StateVersion;
use prw_ui::controls;
use prw_ui::factdot::FactDot;
use prw_ui::icons::Icon;
use prw_ui::summaryfold::SummaryFold;
use prw_ui::theme;
use prw_ui::weburl::WebUrl;
use prw_ui::widgets;

pub const NONE_PICKED: &str = "Pick a ticket in My tickets";
const REPLY_IN_CHAT: &str = "Reply in Chat \u{203a}";

pub struct TicketDetail<'a> {
    pub tickets: &'a mut TicketsState,
    pub folds: &'a mut Folds,
    pub pending: &'a Pending,
    pub asking: &'a mut Option<Ask>,
    pub starting: &'a mut Option<StartAsk>,
    pub claim_wanted: &'a mut Option<ClaimTarget>,
    pub watch: &'a mut Option<Watch>,
    pub show: &'a mut Option<Show>,
    pub pressed: &'a mut Option<CardAction>,
}

struct DetailOuts<'a> {
    folds: &'a mut Folds,
    pending: &'a Pending,
    asking: &'a mut Option<Ask>,
    starting: &'a mut Option<StartAsk>,
    claim_wanted: &'a mut Option<ClaimTarget>,
    watch: &'a mut Option<Watch>,
    show: &'a mut Option<Show>,
    pressed: &'a mut Option<CardAction>,
}

impl TicketDetail<'_> {
    pub fn ui(&mut self, ui: &mut Ui) {
        let TicketsState {
            answer,
            picked,
            chats,
            shown,
            asks,
            ..
        } = &mut *self.tickets;
        let row = answer
            .as_ref()
            .zip(picked.as_deref())
            .and_then(|(answer, key)| answer.row(key));
        let Some(row) = row else {
            let t = theme::tokens(ui.ctx());
            ui.add_space(theme::WIDE_GAP);
            ui.vertical_centered(|ui| ui.label(RichText::new(NONE_PICKED).color(t.muted)));
            return;
        };
        let start_full = answer.as_ref().is_some_and(|a| a.start_full);
        let version = answer
            .as_ref()
            .map(|answer| row.version_in(&answer.versions))
            .unwrap_or_default();
        let questions = answer.as_ref();
        let mut outs = DetailOuts {
            folds: self.folds,
            pending: self.pending,
            asking: self.asking,
            starting: self.starting,
            claim_wanted: self.claim_wanted,
            watch: self.watch,
            show: self.show,
            pressed: self.pressed,
        };
        ScrollArea::vertical()
            .id_salt(("ticket_detail_scroll", &row.key))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                Frame::new()
                    .inner_margin(Margin::symmetric(theme::PANE_PAD, theme::PAD_MARGIN))
                    .show(ui, |ui| {
                        ui.set_max_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = theme::ROW_GAP;
                        Self::head(ui, row, questions, &mut outs);
                        Self::actions(ui, row, version, start_full, chats, &mut outs);
                        Self::needs_answer(ui, row, version, questions, asks, &mut outs);
                        Self::pipeline(ui, row, version, &mut outs);
                        Self::secondary_folds(ui, row, version, shown, &mut outs);
                    });
            });
        if let Some(view) = shown {
            view.pictures.dialog(ui.ctx());
        }
    }

    fn head(ui: &mut Ui, row: &TicketRow, tickets: Option<&Tickets>, outs: &mut DetailOuts<'_>) {
        let t = theme::tokens(ui.ctx());
        Sides::new().shrink_left().truncate().show(
            ui,
            |ui| {
                TicketBody::key_link(ui, row);
                if let Some(side) = &row.side {
                    if !side.kind.is_empty() {
                        FactDot::show(ui);
                        ui.label(RichText::new(&side.kind).color(t.muted));
                    }
                }
                if !row.points.is_empty() {
                    FactDot::show(ui);
                    ui.label(RichText::new(&row.points).color(t.muted));
                }
                if let Some(pr) = row.steps.as_ref().and_then(|steps| steps.pr.as_ref()) {
                    FactDot::show(ui);
                    controls::web_link(ui, &format!("{} \u{2197}", pr.text), &pr.url);
                }
            },
            |ui| {
                if widgets::icon_button(ui, Icon::Expand, "Expand ticket", false).clicked() {
                    *outs.show = Some(Show::Expand(row.key.clone()));
                }
            },
        );
        Detail::title(ui, &row.title);
        let more = row.side.as_ref().map_or([""; 2], |side| {
            [&side.assignee, &side.sprint].map(String::as_str)
        });
        TicketBody::status(ui, row, &more);
        let amber_shown = Self::has_needs_answer(row, tickets);
        for line in TicketUnder::for_detail(row, amber_shown, t) {
            if let Some(key) = line.show(ui) {
                *outs.show = Some(Show::OpenPr(key));
            }
        }
    }

    fn has_needs_answer(row: &TicketRow, tickets: Option<&Tickets>) -> bool {
        let has_dialog = row
            .card
            .as_ref()
            .and_then(|card| card.dialog.as_ref())
            .is_some();
        let has_card_q = row
            .card
            .as_ref()
            .is_some_and(|card| card.questions.iter().any(|q| q.answer.is_none()));
        let has_other_q = tickets.is_some_and(|t| {
            t.questions
                .iter()
                .any(|q| q.key == row.key && q.answer.is_none())
        });
        has_dialog || has_card_q || has_other_q
    }

    fn actions(
        ui: &mut Ui,
        row: &TicketRow,
        version: StateVersion,
        start_full: bool,
        chats: &TicketChats,
        outs: &mut DetailOuts<'_>,
    ) {
        let mut actions = RowActions::of(row, version);
        chats.mark(&mut actions, &row.key);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::WIDE_GAP;
            if row.button.is_none() {
                if let Some(reason) = row
                    .start_held
                    .as_deref()
                    .filter(|reason| !reason.is_empty())
                {
                    let drawn = ui.add_enabled_ui(false, |ui| widgets::main_button(ui, "Start"));
                    widgets::disabled_tooltip(drawn.inner, reason);
                }
            }
            for action in &actions {
                if action.worded().show(ui, outs.pending) {
                    Self::run(ui, row, version, start_full, action, outs);
                }
            }
            if row.map
                && stages_button(ui, "Where this ticket is: its steps, Reading to Done").clicked()
            {
                *outs.show = Some(Show::Stages(row.key.clone()));
            }
            if row.stop && !actions.iter().any(RowAction::is_stop) {
                if let Some(ask) = &row.stop_ask {
                    let action = CardAction::Ticket {
                        key: row.key.clone(),
                        version: Some(version),
                        press: TicketPress::Stop,
                    };
                    let place = InPlace::of(outs.pending, &action);
                    if !place.draw(ui) && widgets::stop_link(ui, "Stop").clicked() {
                        *outs.asking = Some(Ask::new(&ask.title, &ask.sub, "Stop", action));
                    }
                    place.reason(ui);
                }
            }
            if let Some(session) = row.card.as_ref().and_then(|card| card.term.as_ref()) {
                if let Some(shown) = (OpenTerminal { session }).show(ui) {
                    *outs.watch = Some(shown);
                }
            }
        });
    }

    fn run(
        ui: &Ui,
        row: &TicketRow,
        version: StateVersion,
        start_full: bool,
        action: &RowAction,
        outs: &mut DetailOuts<'_>,
    ) {
        match action.does() {
            Does::Send(press) => *outs.pressed = Some(press),
            Does::AskStart => {
                *outs.starting = Some(StartAsk::new(
                    &row.key,
                    &row.title,
                    Some(version),
                    start_full,
                ));
            }
            Does::AskClaim => {
                *outs.claim_wanted = Some(ClaimTarget {
                    key: row.key.clone(),
                    version: Some(version),
                });
            }
            Does::AskStop => {
                if let Some(ask) = crate::rowactions::stop_confirm(row, version) {
                    *outs.asking = Some(ask);
                }
            }
            Does::Open(url) => {
                WebUrl::open(ui.ctx(), &url);
            }
            Does::Watch(session) => *outs.watch = Some(session),
            Does::Show(show) => *outs.show = Some(show),
        }
    }

    fn needs_answer(
        ui: &mut Ui,
        row: &TicketRow,
        version: StateVersion,
        tickets: Option<&Tickets>,
        asks: &mut TicketAsks,
        outs: &mut DetailOuts<'_>,
    ) {
        let dialog = row.card.as_ref().and_then(|card| card.dialog.as_ref());
        let card_qs: Vec<&CardQuestion> = row
            .card
            .as_ref()
            .map(|card| {
                card.questions
                    .iter()
                    .filter(|q| q.answer.is_none())
                    .collect()
            })
            .unwrap_or_default();
        let other_qs: Vec<&OtherQuestion> = tickets
            .map(|t| {
                t.questions
                    .iter()
                    .filter(|q| q.key == row.key && q.answer.is_none())
                    .collect()
            })
            .unwrap_or_default();
        if dialog.is_none() && card_qs.is_empty() && other_qs.is_empty() {
            return;
        }
        let t = theme::tokens(ui.ctx());
        ui.add_space(theme::ROW_GAP);
        Frame::new()
            .fill(t.amber.gamma_multiply(theme::PILL_WASH))
            .stroke(Stroke::new(theme::KIT_STROKE, t.amber))
            .corner_radius(theme::CARD_CORNER)
            .inner_margin(Margin::symmetric(theme::PANE_PAD, theme::PAD_MARGIN))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = theme::ROW_GAP;
                ui.horizontal(|ui| {
                    controls::dot(ui, t.amber, true);
                    ui.label(
                        RichText::new("Needs your answer")
                            .font(theme::semibold(theme::BODY))
                            .color(t.amber),
                    );
                });
                if let Some(dialog) = dialog {
                    Self::dialog_body(ui, row, version, dialog, outs);
                }
                let keyed = card_qs.len() > 1 || card_qs.iter().any(|q| q.key != row.key);
                for q in &card_qs {
                    Self::card_question_body(ui, q, version, keyed, asks, outs);
                }
                if dialog.is_none() && card_qs.is_empty() {
                    for q in &other_qs {
                        ui.label(RichText::new(&q.title).color(t.text));
                        if widgets::link(ui, REPLY_IN_CHAT, false).clicked() {
                            *outs.show = Some(Show::Chat(ChatUse::ticket(&row.key)));
                        }
                    }
                }
            });
    }

    fn dialog_body(
        ui: &mut Ui,
        row: &TicketRow,
        version: StateVersion,
        dialog: &CardDialog,
        outs: &mut DetailOuts<'_>,
    ) {
        let t = theme::tokens(ui.ctx());
        CardQuestions::dialog_question(ui, dialog);
        if dialog.multi {
            ui.label(RichText::new(dialog.choices.join(" \u{b7} ")).color(t.muted));
            if widgets::link(ui, REPLY_IN_CHAT, false).clicked() {
                *outs.show = Some(Show::Chat(ChatUse::ticket(&row.key)));
            }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::WIDE_GAP;
            for (n, choice) in dialog.choices.iter().enumerate() {
                let action = CardAction::Ticket {
                    key: row.key.clone(),
                    version: Some(version),
                    press: TicketPress::Choose {
                        id: dialog.id.clone(),
                        question: dialog.n,
                        choice: n,
                    },
                };
                let place = InPlace::of(outs.pending, &action);
                if !place.draw(ui) && widgets::link(ui, choice, false).clicked() {
                    *outs.pressed = Some(action);
                }
                place.reason(ui);
            }
            if widgets::link(ui, REPLY_IN_CHAT, false).clicked() {
                *outs.show = Some(Show::Chat(ChatUse::ticket(&row.key)));
            }
        });
    }

    fn card_question_body(
        ui: &mut Ui,
        q: &CardQuestion,
        version: StateVersion,
        keyed: bool,
        asks: &mut TicketAsks,
        outs: &mut DetailOuts<'_>,
    ) {
        let t = theme::tokens(ui.ctx());
        if keyed {
            ui.label(RichText::new(&q.key).color(t.muted));
        }
        if let Some(reply) = &q.reply {
            ui.label(RichText::new(reply).color(t.muted));
        }
        ui.label(RichText::new(&q.text).color(t.text));
        for draft in &q.drafts {
            DraftFold { draft }.show(ui, outs.folds, asks);
        }
        for one in &q.round {
            CardQuestions::round(ui, one, &q.text);
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::WIDE_GAP;
            if let Some(action) = CardQuestions::accept_recommended(ui, q, version, outs.pending) {
                *outs.pressed = Some(action);
            }
            if widgets::link(ui, REPLY_IN_CHAT, false).clicked() {
                *outs.show = Some(Show::Chat(ChatUse::ticket(q.chat_key())));
            }
        });
    }

    fn pipeline(ui: &mut Ui, row: &TicketRow, version: StateVersion, outs: &mut DetailOuts<'_>) {
        if let Some(work) = &row.work {
            ui.add_space(theme::ROW_GAP);
            TicketCardView::steps(ui, work);
        }
        if let Some(steps) = &row.steps {
            ui.add_space(theme::ROW_GAP);
            let view = TicketSteps {
                key: &row.key,
                steps,
                pending: outs.pending,
            };
            if let Some(press) = view.ui(ui) {
                *outs.pressed = Some(CardAction::Ticket {
                    key: row.key.clone(),
                    version: Some(version),
                    press,
                });
            }
        }
    }

    fn secondary_folds(
        ui: &mut Ui,
        row: &TicketRow,
        version: StateVersion,
        shown: &mut Option<ExpandView>,
        outs: &mut DetailOuts<'_>,
    ) {
        ui.add_space(theme::ROW_GAP);
        let mut body = shown.as_mut().filter(|view| view.key == row.key);
        if let Some(view) = body.as_mut() {
            TicketBody { row, view }.description_fold(ui, outs.folds);
        }
        Self::plan_fold(ui, row, outs.folds);
        Self::prs_fold(ui, row, outs);
        if let Some(view) = body {
            TicketBody { row, view }.decisions_fold(ui, outs.folds);
            TicketBody { row, view }.comments_fold(ui, outs.folds);
        }
        Self::automation_fold(ui, row, version, outs);
    }

    fn plan_fold(ui: &mut Ui, row: &TicketRow, folds: &mut Folds) {
        let Some(card) = &row.card else {
            return;
        };
        if card.criteria.is_empty() && card.empty.is_empty() {
            return;
        }
        let fold_key = Folds::ticket_part(&row.key, "detail_plan");
        let count = match card.criteria.len() {
            0 => String::new(),
            1 => "1 item".to_string(),
            n => format!("{n} items"),
        };
        let hint = if card.criteria.is_empty() {
            card.empty.clone()
        } else {
            TicketCardView::progress_summary(&card.criteria, row.work.as_ref())
        };
        let open = Detail::summary_fold(ui, folds, &fold_key, false, "Plan", &count, &hint);
        if !open {
            return;
        }
        let t = theme::tokens(ui.ctx());
        SummaryFold::body(ui, |ui| {
            for item in &card.criteria {
                criterion(ui, item);
            }
            if card.criteria.is_empty() && !card.empty.is_empty() {
                ui.label(RichText::new(&card.empty).color(t.muted));
            }
        });
    }

    fn prs_fold(ui: &mut Ui, row: &TicketRow, outs: &mut DetailOuts<'_>) {
        let prs: Vec<&OwnerLine> = row
            .prs
            .iter()
            .chain(row.subtasks.iter().flat_map(|sub| sub.prs.iter()))
            .collect();
        if prs.is_empty() {
            return;
        }
        let fold_key = Folds::ticket_part(&row.key, "prs");
        let count = prs.len().to_string();
        let merged = prs
            .iter()
            .filter(|pr| pr.state == Some(PrState::Merged))
            .count();
        let hint = if merged > 0 {
            format!("{merged} merged")
        } else {
            String::new()
        };
        let open = Detail::summary_fold(
            ui,
            outs.folds,
            &fold_key,
            false,
            "Linked PRs",
            &count,
            &hint,
        );
        if !open {
            return;
        }
        let t = theme::tokens(ui.ctx());
        SummaryFold::body(ui, |ui| {
            for pr in prs {
                if pr.href.is_empty() {
                    ui.label(RichText::new(&pr.text).color(t.text));
                } else if let Some(key) = pr_key_from_href(&pr.href) {
                    if widgets::link(ui, &pr.text, false).clicked() {
                        *outs.show = Some(Show::OpenPr(key));
                    }
                } else {
                    controls::web_link(ui, &format!("{} \u{2197}", pr.text), &pr.href);
                }
            }
        });
    }

    fn automation_fold(
        ui: &mut Ui,
        row: &TicketRow,
        version: StateVersion,
        outs: &mut DetailOuts<'_>,
    ) {
        let Some(card) = &row.card else {
            return;
        };
        let fold_key = Folds::ticket_part(&row.key, "automation");
        let on = match outs.pending.intent(&Control::TicketAuto, &row.key) {
            Some(Intent::On(on)) => on,
            _ => card.prs.full,
        };
        let hint = if on {
            "Fully automatic: On"
        } else {
            "Fully automatic: Off"
        };
        let open = Detail::summary_fold(ui, outs.folds, &fold_key, false, "Automation", "", hint);
        if !open {
            return;
        }
        let switched = SummaryFold::body(ui, |ui| {
            TicketCardView::auto_switch(ui, &row.key, card.prs.full, outs.pending)
        });
        if let Some(on) = switched {
            *outs.pressed = Some(CardAction::Ticket {
                key: row.key.clone(),
                version: Some(version),
                press: TicketPress::Auto { on },
            });
        }
    }
}
