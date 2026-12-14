use crate::cardouts::Outs;
use crate::chatstate::ChatUse;
use crate::folds::Folds;
use crate::holdconditions::HoldConditions;
use crate::inplace::InPlace;
use crate::minepress::MinePress;
use crate::myprs::{Card, FoldRow};
use crate::pending::{Control, Intent, Pending};
use crate::prw::CardAction;
use crate::replies::Replies;
use crate::rowactions::Show;
use crate::sessions::Watch;
use crate::toolparts;
use eframe::egui::{IdSalt, Response, RichText, Role, Ui, WidgetInfo};
use prw_ui::controls;
use prw_ui::inline::{InlineText, Piece as UiPiece};
use prw_ui::theme;
use prw_ui::widgets;
use serde_json::Value;
use std::fmt::Write as _;

#[derive(serde::Deserialize)]
struct Choice {
    value: String,
    label: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Step {
    On,
    Running,
    Button,
    #[serde(other)]
    Nothing,
}

impl Step {
    fn of(state: &Value) -> Self {
        serde::Deserialize::deserialize(state).unwrap_or(Self::Nothing)
    }
}

pub struct FoldBody;

impl FoldBody {
    pub fn show(ui: &mut Ui, card: &Card, row: &FoldRow, outs: &mut Outs) -> Option<CardAction> {
        let opens = &row.opens;
        if opens.is_null() {
            return None;
        }
        let mut pressed = None;
        ui.indent(("fold-body", &row.id), |ui| {
            ui.add_space(theme::ROW_GAP);
            pressed = Self::kind(ui, card, opens, outs);
            ui.add_space(theme::ROW_GAP);
        });
        pressed
    }

    fn kind(ui: &mut Ui, card: &Card, opens: &Value, outs: &mut Outs) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        match opens["kind"].as_str().unwrap_or("") {
            "finding" => Self::finding(ui, card, opens, outs),
            "settledfinding" => {
                Self::finding_words(ui, card, opens, outs.folds);
                Self::side(ui, card, opens, false, outs.pending)
            }
            "comment" => Self::comment(ui, card, opens, outs.pending),
            "ended" => {
                let mut pressed = None;
                for part in opens["parts"].as_array().into_iter().flatten() {
                    if part["kind"].as_str() == Some("session") {
                        Self::ended_session(ui, part, outs);
                    } else {
                        pressed = Self::comment(ui, card, part, outs.pending).or(pressed);
                    }
                }
                pressed
            }
            "check" => Self::check(ui, card, opens, outs.pending),
            "conflict" | "behind" => Self::behind(ui, card, opens, outs),
            "wait" => Self::wait(ui, card, opens, outs),
            "change" => Self::change(ui, card, opens, outs.pending),
            "merge" => {
                if let Some(text) = opens["line"]["text"].as_str().filter(|s| !s.is_empty()) {
                    ui.label(RichText::new(text).color(t.muted));
                }
                None
            }
            _ => {
                if let Some(text) = opens["text"].as_str().filter(|s| !s.is_empty()) {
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
            response.on_hover_text(tip)
        }
    }

    fn now_button(ui: &mut Ui, card: &Card, opens: &Value, outs: &mut Outs) {
        let t = theme::tokens(ui.ctx());
        let keys = vec![card.key.clone()];
        let rebase = Self::press(card, MinePress::Rebase { keys });
        let place = InPlace::of(outs.pending, &rebase);
        if place.draw(ui) {
            return;
        }
        match Step::of(&opens["now"]["state"]) {
            Step::Running => {
                ui.label(RichText::new("Rebasing\u{2026}").color(t.blue));
            }
            Step::Button => {
                let tip = opens["now"]["title"].as_str().unwrap_or("");
                let reading = outs.rebase_reading.is_reading();
                let own = outs.rebase_reading.is_reading_for(&card.key);
                let off = reading || opens["now"]["disabled"].as_bool().unwrap_or(false);
                let words = if own {
                    "Reading GitHub\u{2026}"
                } else {
                    "Rebase now"
                };
                let go = ui
                    .add_enabled_ui(!off, |ui| Self::button(ui, words, "Rebase now", tip))
                    .inner;
                if go.clicked() {
                    *outs.rebase = Some(vec![card.key.clone()]);
                }
                place.reason(ui);
            }
            Step::On | Step::Nothing => {}
        }
    }

    fn mark_box(
        ui: &mut Ui,
        name: &str,
        mark: &Value,
        id: &str,
        place: &InPlace,
    ) -> Option<String> {
        let choices: Vec<Choice> =
            serde_json::from_str(mark["choices"].as_str().unwrap_or("[]")).unwrap_or_default();
        let held = place.picked();
        let shown = choices
            .iter()
            .find(|one| held.as_ref() == Some(&one.value))
            .map_or_else(|| mark["label"].as_str().unwrap_or(""), |one| &one.label);
        let labels: Vec<&str> = choices.iter().map(|one| one.label.as_str()).collect();
        let mut picked = None;
        widgets::pending(ui, place.waits(), |ui| {
            let (choice, response) =
                toolparts::pick_response(ui, IdSalt::new(("mark", id)), name, shown, &labels);
            picked = choice;
            response
        });
        place.reason(ui);
        let picked = picked?;
        choices
            .into_iter()
            .find(|one| one.label == picked)
            .map(|one| one.value)
    }

    fn finding(ui: &mut Ui, card: &Card, opens: &Value, outs: &mut Outs) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        Self::finding_words(ui, card, opens, outs.folds);
        let pressed = Self::side(ui, card, opens, true, outs.pending);
        if let Some(fix) = opens["fix"]["text"].as_str().filter(|s| !s.is_empty()) {
            ui.add_space(theme::TIGHT_GAP);
            ui.label(RichText::new(fix).color(t.muted));
        }
        pressed
    }

    fn finding_words(ui: &mut Ui, card: &Card, opens: &Value, folds: &mut Folds) {
        let t = theme::tokens(ui.ctx());
        for (field, ink) in [("problem", t.text), ("how", t.muted)] {
            if let Some(words) = opens[field].as_str().filter(|s| !s.is_empty()) {
                ui.label(RichText::new(words).color(ink));
            }
        }
        Replies::thread(ui, &opens["thread"]);
        Self::settled_replies(ui, card, &opens["replies"], folds);
    }

    fn side(
        ui: &mut Ui,
        card: &Card,
        opens: &Value,
        send: bool,
        pending: &Pending,
    ) -> Option<CardAction> {
        let id = opens["id"].as_str().unwrap_or("");
        let claimed = card.ticket_claim.is_some();
        let mut pressed = None;
        ui.horizontal_wrapped(|ui| {
            Self::place_line(ui, &opens["place"]);
            if claimed {
                return;
            }
            if send && opens["send"].as_bool().unwrap_or(false) {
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
            if let Some(mark) = Self::mark_box(ui, name, &opens["mark"], id, &place) {
                pressed = Some(marked(mark));
            }
        });
        pressed
    }

    fn settled_replies(ui: &mut Ui, card: &Card, replies: &Value, folds: &mut Folds) {
        let Some(part) = replies["part"].as_str().filter(|part| !part.is_empty()) else {
            return;
        };
        let key = Folds::part(&card.key, part);
        let open = folds.open(&key, false);
        let words = replies["summary"].as_str().unwrap_or("");
        let pressed = widgets::link(ui, words, false).clicked();
        if open {
            Replies::thread(ui, &replies["thread"]);
        }
        if pressed {
            folds.keep(&key, !open);
        }
    }

    fn comment(ui: &mut Ui, card: &Card, opens: &Value, pending: &Pending) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        Replies::line(ui, &opens["first"]);
        Replies::thread(ui, &opens["thread"]);
        if let Some(said) = opens["state"]["said"]["text"]
            .as_str()
            .filter(|s| !s.is_empty())
        {
            let colour = if opens["state"]["said"]["look"].as_str() == Some("call") {
                t.amber
            } else {
                t.muted
            };
            ui.label(RichText::new(said).color(colour));
        }
        let id = opens["id"].as_str().unwrap_or("");
        let claimed = card.ticket_claim.is_some();
        let mut pressed = None;
        ui.horizontal_wrapped(|ui| {
            Self::place_line(ui, &opens["place"]);
            if claimed {
                return;
            }
            let marked = |mark: String| {
                let one = MinePress::TeamMark {
                    id: id.to_string(),
                    mark,
                };
                Self::press(card, one)
            };
            let place = InPlace::of(pending, &marked(String::new()));
            let name = "Mark this comment";
            if let Some(mark) = Self::mark_box(ui, name, &opens["mark"], id, &place) {
                pressed = Some(marked(mark));
            }
        });
        let draft = &opens["draft"];
        if draft.is_object() {
            ui.add_space(theme::TIGHT_GAP);
            ui.horizontal_wrapped(|ui| {
                let head = draft["head"].as_str().unwrap_or("");
                ui.label(
                    RichText::new(head)
                        .font(theme::semibold(theme::BODY))
                        .color(t.muted),
                );
                if !claimed {
                    if let Some(thread) = draft["post"]["thread"].as_str() {
                        let tip = draft["post"]["title"].as_str().unwrap_or("");
                        let one = MinePress::TeamPost {
                            id: thread.to_string(),
                        };
                        let go = Self::press(card, one);
                        let place = InPlace::of(pending, &go);
                        if !place.draw(ui)
                            && Self::button(ui, "Post", "Post the answer", tip).clicked()
                        {
                            pressed = Some(go);
                        }
                        place.reason(ui);
                    }
                }
            });
            if let Some(reply) = draft["text"].as_str().filter(|s| !s.is_empty()) {
                ui.label(RichText::new(reply).color(t.text));
            }
        }
        pressed
    }

    fn check(ui: &mut Ui, card: &Card, opens: &Value, pending: &Pending) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        let required = opens["required"].as_bool().unwrap_or(false);
        let accent = if required { t.red } else { t.amber };
        let name = opens["name"].as_str().unwrap_or("");
        let url = opens["url"].as_str().unwrap_or("");
        let mut suffix = String::from("failed");
        if required {
            suffix.push_str(" · required");
        }
        if let Some(at) = opens["at"].as_str().filter(|s| !s.is_empty()) {
            let _ = write!(suffix, " · {at}");
        }
        if opens["rerun"]["state"].as_str() == Some("running") {
            let started = opens["rerun"]["started"].as_str().unwrap_or("");
            let _ = write!(suffix, " · re-running · started {started}");
        }
        let mut pressed = None;
        if !name.is_empty() {
            ui.horizontal_wrapped(|ui| {
                if url.is_empty() {
                    ui.label(
                        RichText::new(name)
                            .font(theme::semibold(theme::BODY))
                            .color(accent),
                    );
                } else {
                    controls::web_link(ui, name, url);
                }
                ui.label(RichText::new(suffix).color(accent));
                if card.ticket_claim.is_none() && opens["rerun"]["state"].as_str() == Some("button")
                {
                    let tip = "Run this check's failed jobs again on GitHub";
                    let one = MinePress::Rerun {
                        check: name.to_string(),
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
        if let Some(ran_text) = opens["ran"]["text"].as_str().filter(|s| !s.is_empty()) {
            let colour = match opens["ran"]["tone"].as_str().unwrap_or("") {
                "red" => t.red,
                "amber" => t.amber,
                _ => t.muted,
            };
            ui.label(RichText::new(ran_text).color(colour));
        }
        if let Some(told_name) = opens["told"]["name"].as_str().filter(|s| !s.is_empty()) {
            let at = opens["told"]["at"].as_str().unwrap_or("");
            ui.label(
                RichText::new(format!(
                    "Check session {told_name} looked at {at} and told you"
                ))
                .color(t.muted),
            );
        }
        let found = &opens["found"];
        if found.is_object() {
            if let Some(verdict) = found["verdict"].as_str().filter(|s| !s.is_empty()) {
                ui.add_space(theme::TIGHT_GAP);
                ui.label(
                    RichText::new(verdict)
                        .font(theme::semibold(theme::BODY))
                        .color(t.text),
                );
            }
            if let Some(details) = found["details"].as_str().filter(|s| !s.is_empty()) {
                ui.label(RichText::new(details).color(t.muted));
            }
            if let Some(at) = found["at"].as_str().filter(|s| !s.is_empty()) {
                ui.label(RichText::new(format!("Investigated · {at}")).color(t.faint));
            }
        }
        pressed
    }

    fn behind(ui: &mut Ui, card: &Card, opens: &Value, outs: &mut Outs) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        let quiet = opens["quiet"].as_bool().unwrap_or(false);
        let what = opens["what"].as_str().unwrap_or("");
        let tail = opens["tail"].as_str().unwrap_or("");
        let line_colour = if quiet { t.muted } else { t.red };
        let stale_url = opens["stale"]["url"].as_str().unwrap_or("");
        let rebasing = matches!(
            outs.pending.intent(&Control::Rebase, &card.key),
            Some(Intent::Words(_))
        );
        if !rebasing && (!what.is_empty() || !tail.is_empty()) {
            if stale_url.is_empty() {
                ui.label(RichText::new(format!("{what}{tail}")).color(line_colour));
            } else {
                ui.horizontal_wrapped(|ui| {
                    controls::web_link(ui, what, stale_url);
                    if !tail.is_empty() {
                        ui.label(RichText::new(tail).color(line_colour));
                    }
                });
            }
        }
        let mut pressed = None;
        if card.ticket_claim.is_none() {
            ui.horizontal_wrapped(|ui| {
                match Step::of(&opens["solve"]["state"]) {
                    Step::On => {
                        let who = opens["solve"]["who"].as_str().unwrap_or("");
                        let at = opens["solve"]["at"].as_str().unwrap_or("");
                        ui.label(RichText::new(format!("{who} is on it · {at}")).color(t.blue));
                    }
                    Step::Button => {
                        let tip = "A conflict session rebases on main, solves the conflicts and runs the tests; PR Watch pushes with a lease";
                        let go = CardAction::Press {
                            key: card.key.clone(),
                            repo: card.repo.clone(),
                            number: card.number,
                            word: "conflict-solve".into(),
                        };
                        let place = InPlace::of(outs.pending, &go);
                        if !place.draw(ui) && Self::button(ui, "Solve", "Solve", tip).clicked() {
                            pressed = Some(go);
                        }
                        place.reason(ui);
                    }
                    Step::Running | Step::Nothing => {}
                }
                Self::now_button(ui, card, opens, outs);
            });
        }
        let note = &opens["note"];
        if !rebasing && note.is_object() {
            let text = note["text"].as_str().unwrap_or("");
            if note["kind"].as_str() == Some("skipped") {
                let at = note["at"].as_str().unwrap_or("");
                ui.label(RichText::new(format!("Not rebased: {text} ({at})")).color(t.muted));
                if let Some(detail) = note["detail"].as_str().filter(|s| !s.is_empty()) {
                    ui.label(RichText::new(detail).color(t.faint));
                }
            } else if !text.is_empty() {
                ui.label(RichText::new(text).color(t.muted));
            }
        }
        if let Some(text) = opens["suggested"]["text"]
            .as_str()
            .filter(|s| !s.is_empty())
        {
            let at = opens["suggested"]["at"].as_str().unwrap_or("");
            ui.add_space(theme::TIGHT_GAP);
            ui.label(
                RichText::new(format!("Suggested resolution · {at} · the choice is yours"))
                    .color(t.muted),
            );
            ui.label(RichText::new(text).color(t.text));
        }
        if let Some(commits) = opens["commits"].as_str().filter(|s| !s.is_empty()) {
            ui.label(RichText::new(commits).color(t.muted));
        }
        pressed
    }

    fn wait(ui: &mut Ui, card: &Card, opens: &Value, outs: &mut Outs) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        let claimed = card.ticket_claim.is_some();
        let pending = outs.pending;
        let mut pressed = None;
        if let Some(pr) = opens["after"]["pr"].as_str().filter(|s| !s.is_empty()) {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("{pr} closed unmerged")).color(t.text));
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
        let mark = &opens["mark"];
        if mark.is_object() {
            let yours = mark["yours"].as_bool().unwrap_or(false);
            let who = mark["who"].as_str().unwrap_or("");
            let what = mark["what"].as_str().unwrap_or("");
            let by = mark["by"].as_str().unwrap_or("");
            let link_url = mark["link"]["url"].as_str().unwrap_or("");
            let link_name = mark["link"]["name"].as_str().unwrap_or("link");
            let conditions = mark["conditions"]
                .as_array()
                .filter(|list| !list.is_empty());
            let first = what.lines().next().unwrap_or_default();
            let text = conditions.map_or(what, |_| first);
            let head = if yours {
                (!text.is_empty()).then(|| text.to_string())
            } else {
                (!who.is_empty() || !what.is_empty()).then(|| format!("{who}: {text}"))
            };
            if let (Some(list), head) = (conditions, &head) {
                if let Some(head) = head {
                    ui.label(RichText::new(head).color(t.text));
                }
                pressed = HoldConditions::show(ui, card, list, outs).or(pressed);
            }
            ui.horizontal_wrapped(|ui| {
                if let (None, Some(head)) = (conditions, &head) {
                    ui.label(RichText::new(head).color(t.text));
                }
                if !link_url.is_empty() {
                    controls::web_link(ui, &format!("{link_name} \u{2197}"), link_url);
                }
                if !by.is_empty() {
                    ui.label(RichText::new(by).color(t.muted));
                }
                if !claimed {
                    if yours && !what.trim().is_empty() {
                        let tip = "Open this PR's chat with this instruction";
                        if Self::button(ui, "Run in Chat", "Run in Chat", tip).clicked() {
                            let using = ChatUse::pr(&card.key, card.ticket.as_deref());
                            *outs.show = Some(Show::Ask(using, what.trim().to_string()));
                        }
                    }
                    let tip = "Its PRs wait for nobody: Merge may merge them again";
                    let ticket = mark["ticket"].as_str().unwrap_or("").to_string();
                    let go = Self::press(card, MinePress::WaitClear { ticket });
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

    fn change(ui: &mut Ui, card: &Card, opens: &Value, pending: &Pending) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        if let Some(said) = opens["said"].as_str().filter(|s| !s.is_empty()) {
            ui.label(RichText::new(said).color(t.text));
        }
        let files: Vec<&str> = opens["files"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| f["name"].as_str())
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
        if let Some(cmd) = opens["command"]["text"].as_str().filter(|s| !s.is_empty()) {
            InlineText::draw(ui, &[UiPiece::Code(cmd.to_owned())], t.text);
        }
        let by = opens["by"].as_str().unwrap_or("");
        let at = opens["at"].as_str().unwrap_or("");
        if !by.is_empty() || !at.is_empty() {
            let mut meta = format!("handed by {by}, {at}");
            if let Some(why) = opens["why"]["text"].as_str().filter(|s| !s.is_empty()) {
                let _ = write!(meta, " · {why}");
            }
            if let Some(did) = opens["done"]["did"].as_str().filter(|s| !s.is_empty()) {
                let _ = write!(meta, " · done: {did}");
                if opens["done"]["pushed"].as_bool().unwrap_or(false) {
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

    fn mark_done(ui: &mut Ui, card: &Card, opens: &Value, pending: &Pending) -> Option<CardAction> {
        let id = opens["id"].as_str().filter(|_| opens["markDone"] == true)?;
        let press = Self::press(card, MinePress::ChangeDone { id: id.to_string() });
        let place = InPlace::of(pending, &press);
        let tip = "The change is done: the session is asked for it no more";
        let pressed = !place.draw(ui) && Self::button(ui, "Mark done", "Mark done", tip).clicked();
        place.reason(ui);
        pressed.then_some(press)
    }

    fn place_line(ui: &mut Ui, place: &Value) {
        let t = theme::tokens(ui.ctx());
        let text = place["text"].as_str().unwrap_or("");
        if text.is_empty() {
            return;
        }
        let url = place["url"].as_str().unwrap_or("");
        if url.is_empty() {
            ui.label(RichText::new(text).color(t.muted));
        } else {
            controls::web_link(ui, text, url);
        }
    }

    fn ended_session(ui: &mut Ui, part: &Value, outs: &mut Outs) {
        let t = theme::tokens(ui.ctx());
        let id = part["id"].as_str().unwrap_or("");
        let name = part["name"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(id);
        if id.is_empty() {
            return;
        }
        let ended_at = part["endedAt"].as_str().unwrap_or("");
        ui.horizontal_wrapped(|ui| {
            if widgets::link(ui, name, false).clicked() {
                *outs.watch = Some(Watch {
                    id: id.to_string(),
                    name: format!("{name}: fix session"),
                });
            }
            let words = if ended_at.is_empty() {
                "ended".to_string()
            } else {
                format!("ended {ended_at}")
            };
            ui.label(RichText::new(words).color(t.muted));
        });
    }
}
