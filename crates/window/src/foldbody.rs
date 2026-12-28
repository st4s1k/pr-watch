use crate::cardouts::Outs;
use crate::chatstate::ChatUse;
use crate::folds::Folds;
use crate::holdconditions::HoldConditions;
use crate::inplace::InPlace;
use crate::minepress::MinePress;
use crate::myprs::{Card, FoldMark, FoldOpens, FoldRow, ReplyThread};
use crate::pending::{Control, Intent, Pending};
use crate::prw::CardAction;
use crate::replies::Replies;
use crate::rowactions::Show;
use crate::sessions::Watch;
use crate::toolparts;
use eframe::egui::{Frame, IdSalt, Margin, Response, RichText, Role, Ui, WidgetInfo};
use prw_answers::foldopens::{
    BehindNow, BehindOpens, ChangeOpens, CheckOpens, CommentOpens, EndedPart, EndedSession,
    FindingOpens, FoldPlace, FoldReplies, FoldStep, WaitOpens,
};
use prw_types::{AskFor, PrKey};
use prw_ui::controls;
use prw_ui::inline::{InlineText, Piece as UiPiece};
use prw_ui::theme;
use prw_ui::wholefacts::WholeFacts;
use prw_ui::widgets;

pub struct FoldBody;

impl FoldBody {
    pub fn show(ui: &mut Ui, card: &Card, row: &FoldRow, outs: &mut Outs) -> Option<CardAction> {
        let opens = row.opens.as_ref()?;
        let mut pressed = None;
        Frame::new()
            .inner_margin(Margin {
                left: theme::HEAD_TEXT_MARGIN,
                right: theme::PAD_MARGIN,
                top: theme::NO_MARGIN,
                bottom: theme::NO_MARGIN,
            })
            .show(ui, |ui| {
                ui.add_space(theme::ROW_GAP);
                pressed = Self::kind(ui, card, opens, outs);
                ui.add_space(theme::ROW_GAP);
            });
        pressed
    }

    fn kind(ui: &mut Ui, card: &Card, opens: &FoldOpens, outs: &mut Outs) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        match opens {
            FoldOpens::Finding(finding) => Self::finding(ui, card, finding, outs),
            FoldOpens::SettledFinding(finding) => {
                Self::finding_words(
                    ui,
                    card,
                    &finding.problem,
                    &finding.how,
                    None,
                    finding.replies.as_ref(),
                    outs.folds,
                );
                Self::side(
                    ui,
                    card,
                    &finding.id,
                    &finding.place,
                    finding.mark.as_ref(),
                    false,
                    outs.pending,
                )
            }
            FoldOpens::Comment(comment) => Self::comment(ui, card, comment, outs.pending),
            FoldOpens::Ended { parts } => {
                let mut pressed = None;
                for part in parts {
                    match part {
                        EndedPart::Session(session) => Self::ended_session(ui, session, outs),
                        EndedPart::Comment(comment) => {
                            pressed = Self::comment(ui, card, comment, outs.pending).or(pressed);
                        }
                    }
                }
                pressed
            }
            FoldOpens::Check(check) => Self::check(ui, card, check, outs.pending),
            FoldOpens::Conflict(behind) | FoldOpens::Behind(behind) => {
                Self::behind(ui, card, behind, outs)
            }
            FoldOpens::Wait(wait) => Self::wait(ui, card, wait, outs),
            FoldOpens::Change(change) => Self::change(ui, card, change, outs.pending),
            FoldOpens::Merge { line } => {
                if let Some(text) = line
                    .as_ref()
                    .map(|l| l.text.as_str())
                    .filter(|s| !s.is_empty())
                {
                    ui.label(RichText::new(text).color(t.muted));
                }
                None
            }
            FoldOpens::SessionCall { text } => {
                if !text.is_empty() {
                    ui.label(RichText::new(text).color(t.muted));
                }
                None
            }
        }
    }

    pub(crate) fn press(card: &Card, press: MinePress) -> CardAction {
        CardAction::Mine {
            key: card.key.clone(),
            repo: card.repo.clone(),
            number: card.number,
            press,
        }
    }

    pub(crate) fn button(ui: &mut Ui, words: &str, name: &str, tip: &str) -> Response {
        let response = widgets::link(ui, words, false);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
        if tip.is_empty() {
            response
        } else {
            widgets::tooltip(response, tip)
        }
    }

    fn now_button(ui: &mut Ui, card: &Card, now: Option<&BehindNow>, outs: &mut Outs) {
        let Some(now) = now else {
            return;
        };
        let t = theme::tokens(ui.ctx());
        let keys = vec![card.key.clone()];
        let rebase = Self::press(card, MinePress::Rebase { keys });
        let place = InPlace::of(outs.pending, &rebase);
        if place.draw(ui) {
            return;
        }
        match now.state {
            FoldStep::Running => {
                ui.label(RichText::new("Rebasing\u{2026}").color(t.blue));
            }
            FoldStep::Button => {
                let reading = outs.rebase_reading.is_reading();
                let own = outs.rebase_reading.is_reading_for(&card.key);
                let off = reading || now.disabled;
                let words = if own {
                    "Reading GitHub\u{2026}"
                } else {
                    "Rebase now"
                };
                let go = ui
                    .add_enabled_ui(!off, |ui| Self::button(ui, words, "Rebase now", &now.title))
                    .inner;
                let go = if off && !now.title.is_empty() {
                    widgets::disabled_tooltip(go, &now.title)
                } else {
                    go
                };
                if go.clicked() {
                    *outs.rebase = Some(vec![card.key.clone()]);
                }
                place.reason(ui);
            }
            FoldStep::On | FoldStep::Nothing => {}
        }
    }

    fn mark_box(
        ui: &mut Ui,
        name: &str,
        mark: Option<&FoldMark>,
        id: &str,
        place: &InPlace,
    ) -> Option<String> {
        let mark = mark?;
        let held = place.picked();
        let shown = mark
            .choices
            .iter()
            .find(|one| held.as_ref() == Some(&one.value))
            .map_or(mark.label.as_str(), |one| one.label.as_str());
        let labels: Vec<&str> = mark.choices.iter().map(|one| one.label.as_str()).collect();
        let mut picked = None;
        widgets::pending(ui, place.waits(), |ui| {
            let (choice, response) =
                toolparts::pick_response(ui, IdSalt::new(("mark", id)), name, shown, &labels);
            picked = choice;
            response
        });
        place.reason(ui);
        let picked = picked?;
        mark.choices
            .iter()
            .find(|one| one.label == picked)
            .map(|one| one.value.clone())
    }

    fn finding(
        ui: &mut Ui,
        card: &Card,
        opens: &FindingOpens,
        outs: &mut Outs,
    ) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        Self::finding_words(
            ui,
            card,
            &opens.problem,
            "",
            opens.thread.as_ref(),
            None,
            outs.folds,
        );
        let pressed = Self::side(
            ui,
            card,
            &opens.id,
            &opens.place,
            opens.mark.as_ref(),
            opens.send,
            outs.pending,
        );
        if let Some(fix) = &opens.fix {
            if !fix.text.is_empty() {
                ui.add_space(theme::TIGHT_GAP);
                ui.label(RichText::new(&fix.text).color(t.muted));
            }
            if !fix.fallback.is_empty() {
                ui.label(
                    RichText::new(format!(
                        "fallback, which leaves open {}: {}",
                        fix.stays, fix.fallback
                    ))
                    .color(t.muted),
                );
            }
        }
        pressed
    }

    fn finding_words(
        ui: &mut Ui,
        card: &Card,
        problem: &str,
        how: &str,
        thread: Option<&ReplyThread>,
        replies: Option<&FoldReplies>,
        folds: &mut Folds,
    ) {
        let t = theme::tokens(ui.ctx());
        for (words, ink) in [(problem, t.text), (how, t.muted)] {
            if !words.is_empty() {
                ui.label(RichText::new(words).color(ink));
            }
        }
        Replies::thread(ui, thread);
        Self::settled_replies(ui, card, replies, folds);
    }

    fn side(
        ui: &mut Ui,
        card: &Card,
        id: &str,
        place_info: &FoldPlace,
        mark: Option<&FoldMark>,
        send: bool,
        pending: &Pending,
    ) -> Option<CardAction> {
        let claimed = card.ticket_claim.is_some();
        let mut pressed = None;
        ui.horizontal_wrapped(|ui| {
            Self::place_line(ui, place_info);
            if claimed {
                return;
            }
            if send {
                let tip = "Tells the PR's ticket's session this finding; it answers with one pr-watch command, shown here";
                let one = MinePress::Send {
                    id: Some(id.to_string()),
                };
                let go = Self::press(card, one);
                let place = InPlace::of(pending, &go);
                if !place.draw(ui)
                    && Self::button(ui, "Send to my session", "Send to my session", tip).clicked()
                {
                    pressed = Some(go);
                }
                place.reason(ui);
            }
            let marked = |mark: String| {
                let one = MinePress::Mark {
                    id: id.to_string(),
                    mark,
                };
                Self::press(card, one)
            };
            let place = InPlace::of(pending, &marked(String::new()));
            let name = "Mark this finding";
            if let Some(mark) = Self::mark_box(ui, name, mark, id, &place) {
                pressed = Some(marked(mark));
            }
        });
        pressed
    }

    fn settled_replies(ui: &mut Ui, card: &Card, replies: Option<&FoldReplies>, folds: &mut Folds) {
        let Some(replies) = replies.filter(|r| !r.part.is_empty()) else {
            return;
        };
        let key = Folds::part(&card.key, &replies.part);
        let open = folds.open(&key, false);
        let pressed = widgets::link(ui, &replies.summary, false).clicked();
        if open {
            Replies::thread(ui, replies.thread.as_ref());
        }
        if pressed {
            folds.keep(&key, !open);
        }
    }

    fn comment(
        ui: &mut Ui,
        card: &Card,
        opens: &CommentOpens,
        pending: &Pending,
    ) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        Replies::line(ui, opens.first.as_ref());
        Replies::thread(ui, opens.thread.as_ref());
        if let Some(said) = opens.state.said.as_ref().filter(|s| !s.text.is_empty()) {
            let colour = if said.look == "call" {
                t.amber
            } else {
                t.muted
            };
            ui.label(RichText::new(&said.text).color(colour));
        }
        let claimed = card.ticket_claim.is_some();
        let mut pressed = None;
        ui.horizontal_wrapped(|ui| {
            Self::place_line(ui, &opens.place);
            if claimed {
                return;
            }
            let marked = |mark: String| {
                let one = MinePress::TeamMark {
                    id: opens.id.clone(),
                    mark,
                };
                Self::press(card, one)
            };
            let place = InPlace::of(pending, &marked(String::new()));
            let name = "Mark this comment";
            if let Some(mark) = Self::mark_box(ui, name, opens.mark.as_ref(), &opens.id, &place) {
                pressed = Some(marked(mark));
            }
        });
        if let Some(draft) = &opens.draft {
            ui.add_space(theme::TIGHT_GAP);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(&draft.head)
                        .font(theme::semibold(theme::BODY))
                        .color(t.muted),
                );
                if !claimed {
                    if let Some(post) = &draft.post {
                        let one = MinePress::TeamPost {
                            id: post.thread.clone(),
                        };
                        let go = Self::press(card, one);
                        let place = InPlace::of(pending, &go);
                        if !place.draw(ui)
                            && Self::button(ui, "Post", "Post the answer", &post.title).clicked()
                        {
                            pressed = Some(go);
                        }
                        place.reason(ui);
                    }
                }
            });
            if !draft.text.is_empty() {
                ui.label(RichText::new(&draft.text).color(t.text));
            }
        }
        pressed
    }

    fn check(
        ui: &mut Ui,
        card: &Card,
        opens: &CheckOpens,
        pending: &Pending,
    ) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        let accent = if opens.required { t.red } else { t.amber };
        let mut suffix = String::from("failed");
        if opens.required {
            suffix.push_str(" · required");
        }
        if !opens.at.is_empty() {
            suffix.push_str(" · ");
            suffix.push_str(&opens.at);
        }
        if opens.rerun.state == FoldStep::Running {
            suffix.push_str(" · re-running · started ");
            suffix.push_str(&opens.rerun.started);
        }
        let mut pressed = None;
        if !opens.name.is_empty() {
            ui.horizontal_wrapped(|ui| {
                if opens.url.is_empty() {
                    ui.label(
                        RichText::new(&opens.name)
                            .font(theme::semibold(theme::BODY))
                            .color(accent),
                    );
                } else {
                    controls::web_link(ui, &opens.name, &opens.url);
                }
                ui.label(RichText::new(suffix).color(accent));
                if card.ticket_claim.is_none() && opens.rerun.state == FoldStep::Button {
                    let tip = "Run this check's failed jobs again on GitHub";
                    let one = MinePress::Rerun {
                        check: opens.name.clone(),
                    };
                    let go = Self::press(card, one);
                    let place = InPlace::of(pending, &go);
                    if !place.draw(ui) && Self::button(ui, "Re-run", "Re-run", tip).clicked() {
                        pressed = Some(go);
                    }
                    place.reason(ui);
                }
            });
        }
        if let Some(ran) = opens.ran.as_ref().filter(|r| !r.text.is_empty()) {
            let colour = match ran.tone.as_str() {
                "red" => t.red,
                "amber" => t.amber,
                _ => t.muted,
            };
            ui.label(RichText::new(&ran.text).color(colour));
        }
        if let Some(told) = opens.told.as_ref().filter(|told| !told.name.is_empty()) {
            ui.label(
                RichText::new(format!(
                    "Check session {} looked at {} and told you",
                    told.name, told.at
                ))
                .color(t.muted),
            );
        }
        pressed
    }

    fn behind(
        ui: &mut Ui,
        card: &Card,
        opens: &BehindOpens,
        outs: &mut Outs,
    ) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        let line_colour = if opens.quiet { t.muted } else { t.red };
        let stale_url = opens.stale.as_ref().map_or("", |s| s.url.as_str());
        let rebasing = matches!(
            outs.pending.intent(&Control::Rebase, &card.key),
            Some(Intent::Words(_))
        );
        if !rebasing && (!opens.what.is_empty() || !opens.tail.is_empty()) {
            if stale_url.is_empty() {
                ui.label(RichText::new(format!("{}{}", opens.what, opens.tail)).color(line_colour));
            } else {
                ui.horizontal_wrapped(|ui| {
                    controls::web_link(ui, &opens.what, stale_url);
                    if !opens.tail.is_empty() {
                        ui.label(RichText::new(&opens.tail).color(line_colour));
                    }
                });
            }
        }
        let mut pressed = None;
        if card.ticket_claim.is_none() {
            ui.horizontal_wrapped(|ui| {
                if let Some(solve) = &opens.solve {
                    match solve.state {
                        FoldStep::On => {
                            ui.label(
                                RichText::new(format!("{} is on it · {}", solve.who, solve.at))
                                    .color(t.blue),
                            );
                        }
                        FoldStep::Button => {
                            let tip = "A conflict session rebases on main, solves the conflicts and runs the tests; PR Watch pushes with a lease";
                            let go = CardAction::Press {
                                key: card.key.clone(),
                                repo: card.repo.clone(),
                                number: card.number,
                                word: "conflict-solve".into(),
                                auto: false,
                                ask: AskFor::Full,
                            };
                            let place = InPlace::of(outs.pending, &go);
                            if !place.draw(ui) && Self::button(ui, "Solve", "Solve", tip).clicked()
                            {
                                pressed = Some(go);
                            }
                            place.reason(ui);
                        }
                        FoldStep::Running | FoldStep::Nothing => {}
                    }
                }
                Self::now_button(ui, card, opens.now.as_ref(), outs);
            });
        }
        if !rebasing {
            if let Some(note) = &opens.note {
                if note.kind == "skipped" {
                    ui.label(
                        RichText::new(format!("Not rebased: {} ({})", note.text, note.at))
                            .color(t.muted),
                    );
                    if !note.detail.is_empty() {
                        ui.label(RichText::new(&note.detail).color(t.faint));
                    }
                } else if !note.text.is_empty() {
                    ui.label(RichText::new(&note.text).color(t.muted));
                }
            }
        }
        if let Some(commits) = opens.commits.as_deref().filter(|s| !s.is_empty()) {
            ui.label(RichText::new(commits).color(t.muted));
        }
        pressed
    }

    fn wait(ui: &mut Ui, card: &Card, opens: &WaitOpens, outs: &mut Outs) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        let claimed = card.ticket_claim.is_some();
        let pending = outs.pending;
        let mut pressed = None;
        if let Some(after) = opens.after.as_ref().filter(|a| !a.pr.is_empty()) {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!("{} closed unmerged", PrKey::shown_of(&after.pr)))
                        .color(t.text),
                );
                if !claimed {
                    let tip = "It waits for no other PR: Merge may merge it";
                    let go = Self::press(card, MinePress::AfterClear);
                    let place = InPlace::of(pending, &go);
                    if !place.draw(ui)
                        && Self::button(ui, "Clear", "Clear the after-wait", tip).clicked()
                    {
                        pressed = Some(go);
                    }
                    place.reason(ui);
                }
            });
        }
        if let Some(mark) = &opens.mark {
            let link_url = mark.link.as_ref().map_or("", |l| l.url.as_str());
            let link_name =
                mark.link
                    .as_ref()
                    .map_or("link", |l| if l.name.is_empty() { "link" } else { &l.name });
            let conditions = (!mark.conditions.is_empty()).then_some(mark.conditions.as_slice());
            let first = mark.what.lines().next().unwrap_or_default();
            let text = conditions.map_or(mark.what.as_str(), |_| first);
            let head = if mark.yours {
                (!text.is_empty()).then(|| text.to_string())
            } else {
                (!mark.who.is_empty() || !mark.what.is_empty())
                    .then(|| format!("{}: {text}", mark.who))
            };
            if let Some(head) = head {
                ui.label(RichText::new(head).color(t.text));
            }
            if let Some(list) = conditions {
                pressed = HoldConditions::show(ui, card, list, outs).or(pressed);
                ui.add_space(theme::WIDE_GAP);
            }
            if !mark.by.is_empty() {
                let words = WholeFacts::of(
                    ui,
                    &mark.by,
                    ui.available_width(),
                    &theme::regular(theme::BODY),
                );
                ui.label(RichText::new(words).color(t.muted));
            }
            ui.horizontal_wrapped(|ui| {
                if !link_url.is_empty() {
                    controls::web_link(ui, &format!("{link_name} \u{2197}"), link_url);
                }
                if !claimed {
                    if mark.yours && !mark.what.trim().is_empty() {
                        let tip = "Open this PR's chat with this instruction";
                        if Self::button(ui, "Run in Chat", "Run in Chat", tip).clicked() {
                            let using = ChatUse::pr(&card.key, card.ticket.as_deref());
                            *outs.show = Some(Show::Ask(using, mark.what.trim().to_string()));
                        }
                    }
                    let tip = "Its PRs wait for nobody: Merge may merge them again";
                    let go = Self::press(
                        card,
                        MinePress::WaitClear {
                            ticket: mark.ticket.clone(),
                        },
                    );
                    let place = InPlace::of(pending, &go);
                    if !place.draw(ui) && Self::button(ui, "Clear", "Clear the wait", tip).clicked()
                    {
                        pressed = Some(go);
                    }
                    place.reason(ui);
                }
            });
        }
        pressed
    }

    fn change(
        ui: &mut Ui,
        card: &Card,
        opens: &ChangeOpens,
        pending: &Pending,
    ) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        if !opens.said.is_empty() {
            ui.label(RichText::new(&opens.said).color(t.text));
        }
        let files: Vec<&str> = opens
            .files
            .iter()
            .map(|f| f.name.as_str())
            .filter(|s| !s.is_empty())
            .collect();
        if !files.is_empty() {
            let noun = if files.len() == 1 { "file" } else { "files" };
            ui.label(
                RichText::new(format!(
                    "conflicts in {} {noun}: {}",
                    files.len(),
                    files.join(", ")
                ))
                .color(t.muted),
            );
        }
        if let Some(cmd) = opens.command.as_ref().filter(|c| !c.text.is_empty()) {
            InlineText::draw(ui, &[UiPiece::Code(cmd.text.clone())], t.text);
        }
        if !opens.by.is_empty() || !opens.at.is_empty() {
            let mut meta = format!("handed by {}, {}", opens.by, opens.at);
            if let Some(why) = opens.why.as_ref().filter(|w| !w.text.is_empty()) {
                meta.push_str(" · ");
                meta.push_str(&why.text);
            }
            if let Some(done) = opens.done.as_ref().filter(|d| !d.did.is_empty()) {
                meta.push_str(" · done: ");
                meta.push_str(&done.did);
                if done.pushed {
                    meta.push_str(" · pushed");
                }
            }
            ui.label(RichText::new(meta).color(t.faint));
        }
        if card.ticket_claim.is_none() {
            Self::mark_done(ui, card, opens, pending)
        } else {
            None
        }
    }

    fn mark_done(
        ui: &mut Ui,
        card: &Card,
        opens: &ChangeOpens,
        pending: &Pending,
    ) -> Option<CardAction> {
        if !opens.mark_done || opens.id.is_empty() {
            return None;
        }
        let press = Self::press(
            card,
            MinePress::ChangeDone {
                id: opens.id.clone(),
            },
        );
        let place = InPlace::of(pending, &press);
        let tip = "The change is done: the session is asked for it no more";
        let pressed = !place.draw(ui) && Self::button(ui, "Mark done", "Mark done", tip).clicked();
        place.reason(ui);
        pressed.then_some(press)
    }

    fn place_line(ui: &mut Ui, place: &FoldPlace) {
        let t = theme::tokens(ui.ctx());
        if place.text.is_empty() {
            return;
        }
        if place.url.is_empty() {
            ui.label(RichText::new(&place.text).color(t.muted));
        } else {
            controls::web_link(ui, &place.text, &place.url);
        }
    }

    fn ended_session(ui: &mut Ui, part: &EndedSession, outs: &mut Outs) {
        let t = theme::tokens(ui.ctx());
        if part.id.is_empty() {
            return;
        }
        let name = if part.name.is_empty() {
            &part.id
        } else {
            &part.name
        };
        ui.horizontal_wrapped(|ui| {
            if widgets::link(ui, name, false).clicked() {
                *outs.watch = Some(Watch {
                    id: part.id.clone(),
                    name: format!("{name}: fix session"),
                });
            }
            let words = if part.ended_at.is_empty() {
                "ended".to_string()
            } else {
                format!("ended {}", part.ended_at)
            };
            ui.label(RichText::new(words).color(t.muted));
        });
    }
}
