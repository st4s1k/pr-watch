// Questions for others, the band at the top of My tickets: what a ticket's session needs someone else to decide. A head line
// with the count of the ones still open and its note, then a row for each question: a caret, the key, what it blocks, the
// question, who decides and how long ago it was asked. Opened, its parts (Why, Case, each Rule with its link, Today, the
// Choices one per line, the Pick, what it Blocks and what was searched first), Copy and Copy for Jira, and "Their answer": the
// box and the link to where it was decided, which Send to the session needs. Once sent it says so, with Answer again.
// The words are `prw`'s; the window draws them and sends the press.
use crate::answerbox::{AnswerBox, HINT};
use crate::folds::Folds;
use crate::linkfield::{LinkField, MISSING};
use crate::ticketasks::{AskPress, TicketAsks};
use crate::tickets::OtherQuestion;
use eframe::egui::{
    self, text::LayoutJob, Frame, Margin, Pos2, RichText, Role, Sense, Stroke, TextFormat, Ui,
    WidgetInfo,
};
use prw_core::clock;
use prw_ui::controls;
use prw_ui::theme;
use prw_ui::widgets;

const NOTE: &str =
    "Copy each to who decides. Only one that blocks stops its ticket; the rest go on as the ticket says.";

const SEND: &str = "Send to the session";
const KIND: [(&str, &str); 2] = [
    ("blocks", "Blocks the build"),
    ("built", "Built as the ticket says"),
];

/// The band over the questions `prw` listed.
pub struct OthersBand<'a> {
    pub questions: &'a [OtherQuestion],
}

impl OthersBand<'_> {
    /// Draws the band; nothing when there is no question.
    pub fn show(&self, ui: &mut Ui, folds: &mut Folds, asks: &mut TicketAsks) {
        if self.questions.is_empty() {
            return;
        }
        self.head(ui);
        for question in self.questions {
            let fold = Folds::question(&question.key, &question.id);
            let open = folds.open(&fold, false);
            if Self::row(ui, question, open) {
                folds.keep(&fold, !open);
            }
            if open {
                Self::opened(ui, question, folds, asks);
            }
        }
    }

    /// "Questions for others 2" and its note.
    fn head(&self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let waiting = self.questions.iter().filter(|q| q.answer.is_none()).count();
        Frame::new()
            .fill(t.head)
            .inner_margin(Margin::symmetric(
                theme::COVER_PAD_X,
                theme::TIGHT_GAP as i8,
            ))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let mut job = LayoutJob::default();
                let font = |face| TextFormat::simple(face, t.text);
                job.append(
                    "Questions for others",
                    0.0,
                    font(theme::semibold(theme::BODY)),
                );
                if waiting > 0 {
                    job.append(
                        &format!(" {waiting}"),
                        0.0,
                        TextFormat::simple(theme::regular(theme::BODY), t.muted),
                    );
                }
                job.append(
                    &format!(" \u{b7} {NOTE}"),
                    0.0,
                    TextFormat::simple(theme::regular(theme::BODY), t.faint),
                );
                ui.add(egui::Label::new(job).wrap());
            });
    }

    /// One question's row. True when it was pressed.
    fn row(ui: &mut Ui, q: &OtherQuestion, open: bool) -> bool {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::ROW), Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, open, q.title.as_str()));
        if response.hovered() {
            ui.painter().rect_filled(rect, 0.0, t.hover);
        }
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
        let first = rect.center().y;
        widgets::caret(
            ui,
            Pos2::new(rect.left() + theme::PAD + theme::CARET / 2.0, first),
            open,
        );
        let mut left = rect.left() + theme::PAD + theme::CARET + theme::TIGHT_GAP;
        let mut right = rect.right() - theme::PAD;
        let age = Self::age(&q.at);
        let kind = KIND
            .iter()
            .find(|(kind, _)| *kind == q.kind)
            .map_or("", |(_, words)| *words);
        let kind_ink = if q.kind == "blocks" { t.amber } else { t.faint };
        let paint = |ui: &Ui, words: &str, ink, at: Pos2, anchor: egui::Align2| {
            let galley =
                ui.painter()
                    .layout_no_wrap(words.to_owned(), theme::regular(theme::BODY), ink);
            let size = galley.size();
            let rect = anchor.anchor_size(at, size);
            ui.painter().galley(rect.min, galley, ink);
            size.x
        };
        let at = Pos2::new(right, first);
        right -= paint(ui, &age, t.faint, at, egui::Align2::RIGHT_CENTER) + theme::WIDE_GAP;
        let at = Pos2::new(right, first);
        right -= paint(ui, &q.role, t.muted, at, egui::Align2::RIGHT_CENTER) + theme::WIDE_GAP;
        left += paint(
            ui,
            &q.key,
            t.muted,
            Pos2::new(left, first),
            egui::Align2::LEFT_CENTER,
        ) + theme::WIDE_GAP;
        left += paint(
            ui,
            kind,
            kind_ink,
            Pos2::new(left, first),
            egui::Align2::LEFT_CENTER,
        ) + theme::WIDE_GAP;
        let title = widgets::truncated(
            ui,
            &q.title,
            theme::regular(theme::BODY),
            t.text,
            (right - left).max(0.0),
        );
        ui.painter()
            .galley(Pos2::new(left, first - title.size().y / 2.0), title, t.text);
        response.clicked()
    }

    /// How long ago it was asked: "4 min", "2 h", "3 d".
    fn age(at: &str) -> String {
        clock::parse(at).map_or_else(String::new, |asked| clock::span(clock::now() - asked))
    }

    /// An opened question: its parts, the two copies and the answer.
    fn opened(ui: &mut Ui, q: &OtherQuestion, folds: &mut Folds, asks: &mut TicketAsks) {
        Frame::new()
            .inner_margin(Margin::symmetric(
                theme::COVER_PAD_X,
                theme::SECTION_GAP as i8,
            ))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                Self::parts(ui, q);
                ui.add_space(theme::ROW_GAP);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::WIDE_GAP;
                    if widgets::link(ui, "Copy", false).clicked() {
                        ui.ctx().copy_text(q.copies.text.plain.clone());
                    }
                    if widgets::link(ui, "Copy for Jira", false).clicked() {
                        ui.ctx().copy_text(q.copies.jira.plain.clone());
                    }
                });
                ui.add_space(theme::ROW_GAP);
                Self::answer(ui, q, folds, asks);
            });
    }

    /// A part: its name in bold, its words beside it.
    fn part(ui: &mut Ui, name: &str, words: &str) {
        let t = theme::tokens(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(name).color(t.muted).strong());
            ui.label(RichText::new(words).color(t.text));
        });
    }

    fn parts(ui: &mut Ui, q: &OtherQuestion) {
        let t = theme::tokens(ui.ctx());
        let p = &q.parts;
        Self::part(ui, "Why", &p.why);
        Self::part(ui, "Case", &p.case);
        for (n, rule) in p.rules.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!("Rule {}", n + 1))
                        .color(t.muted)
                        .strong(),
                );
                controls::web_link(ui, &rule.name, &rule.link);
                ui.label(RichText::new(format!(": {}", rule.says)).color(t.text));
            });
        }
        Self::part(ui, "Today", &p.today);
        ui.label(RichText::new("Choices").color(t.muted).strong());
        let choices = p
            .choices
            .iter()
            .map(String::as_str)
            .chain(std::iter::once("Something else"));
        for (n, choice) in choices.enumerate() {
            let letter = char::from(b'a' + (n % 26) as u8);
            ui.label(RichText::new(format!("{letter}) {choice}")).color(t.text));
        }
        Self::part(ui, "Pick", &format!("{}, {}", p.pick, p.pick_why));
        let blocks = if q.blocks.is_empty() {
            "Nothing: built as the ticket says."
        } else {
            &q.blocks
        };
        Self::part(ui, "Blocks", blocks);
        ui.label(RichText::new(format!("Searched first: {}", p.checked)).color(t.faint));
    }

    /// "Their answer": the box and the link, or, once it went, what the session reads and Answer again.
    fn answer(ui: &mut Ui, q: &OtherQuestion, folds: &mut Folds, asks: &mut TicketAsks) {
        let t = theme::tokens(ui.ctx());
        let press = AskPress::Question {
            key: q.key.clone(),
            id: q.id.clone(),
            text: String::new(),
            link: String::new(),
        }
        .id();
        let again = format!("again {press}");
        if let Some(sent) = &q.answer {
            if !folds.open(&again, false) {
                ui.label(
                    RichText::new("What the session read")
                        .color(t.muted)
                        .strong(),
                );
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Decided:").strong().color(t.text));
                    ui.label(RichText::new("sent; the session reads it").color(t.text));
                    controls::web_link(ui, &LinkField::host(&sent.link), &sent.link);
                    if widgets::link(ui, "Not right? Answer again", false).clicked() {
                        folds.keep(&again, true);
                    }
                });
                return;
            }
        }
        LinkField::show(ui, asks.text(&format!("{press} link")));
        let why = asks
            .said(&press)
            .filter(|said| !said.ok)
            .map(|said| said.words.clone())
            .or_else(|| asks.refused_for(&press).map(str::to_string));
        let busy = asks.is_pressing(&press);
        let text_id = format!("{press} text");
        let sent = AnswerBox {
            field: "Their answer",
            send: SEND,
            hint: HINT,
            why: why.as_deref(),
            busy,
        }
        .show(ui, asks.text(&text_id));
        if sent {
            let link = asks.text(&format!("{press} link")).trim().to_string();
            if LinkField::is_link(&link) {
                let text = asks.text(&text_id).trim().to_string();
                asks.clear_refusal(&press);
                asks.press(AskPress::Question {
                    key: q.key.clone(),
                    id: q.id.clone(),
                    text,
                    link,
                });
                folds.keep(&again, false);
            } else {
                asks.refuse(&press, MISSING.to_string());
            }
        }
    }
}
