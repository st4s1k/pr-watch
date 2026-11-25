// The Topics section, right under Lanes: one 22 pt row per topic of ~/.pr-watch-dev/topics (its name, its state and its one line, cut
// to fit), waiting ones first as `prw-dev topics list` orders them; a click opens a row to its whole line and its file.
// The closed ones (/settle ran) sit in a fold at the bottom, folded at first. The folder is read again at each regular read of the
// board (Board::reading drops the copy), never on every frame.
use crate::cards::{part, section, Head};
use crate::parts::{fact, Fact};
use crate::theme::{
    regular, semibold, Tone, BODY, CONTROL_CORNER, CONTROL_HIGH, STRIPE, TEXT, TEXT2, TEXT3,
};
use crate::topics::{grouped, open, state_word, Topic};
use crate::Board;
use eframe::egui::{
    self, vec2, Align, Frame, Label, Layout, Margin, RichText, Sense, TextWrapMode, Ui, UiBuilder,
};

/// The Topics section, as one type
pub struct TopicsCard;

impl TopicsCard {
    /// The open row's table key in `Board::opened`: one row open across the board
    const KEY: &str = "TOPICS";
    const CLOSED: &str = "TOPICS CLOSED";

    /// One fact per state word, in a fixed order; a state with no topics is left out
    fn heading_facts(all: &[Topic]) -> Vec<Fact> {
        const ORDER: [&str; 5] = ["open", "digging", "waiting", "settled", "closed"];
        let mut counts: Vec<(&str, usize)> = Vec::new();
        for word in all.iter().map(|t| state_word(&t.state)) {
            match counts.iter_mut().find(|(w, _)| *w == word) {
                Some((_, n)) => *n += 1,
                None => counts.push((word, 1)),
            }
        }
        // stable: the other words keep the order they first show in
        counts.sort_by_key(|(w, _)| ORDER.iter().position(|o| o == w).unwrap_or(ORDER.len()));
        let vips = all.iter().filter(|t| t.vip() && !t.closed()).count();
        let vip = (vips > 0).then(|| Fact {
            lit: true,
            ..fact(vips, "VIP", Tone::Vip)
        });
        vip.into_iter()
            .chain(counts.into_iter().map(|(w, n)| {
                fact(
                    n,
                    w,
                    if w == "waiting" {
                        Tone::Warn
                    } else {
                        Tone::Plain
                    },
                )
            }))
            .collect()
    }

    pub fn show(ui: &mut Ui, b: &mut Board) {
        let Some(tools) = b.tools.clone() else { return };
        let all = b.topics.get_or_insert_with(|| open(&tools)).clone();
        let head = Head::new(Self::KEY, "Topics").facts(Self::heading_facts(&all));
        let (live, closed) = grouped(all);
        section(
            ui,
            b,
            false,
            head,
            |_, _| {},
            |ui, b| {
                ui.add_space(6.0);
                if live.is_empty() && closed.is_empty() {
                    ui.add(Label::new(
                        RichText::new("No open topics.")
                            .font(regular(BODY))
                            .color(TEXT3),
                    ));
                }
                for t in &live {
                    Self::row(ui, b, t);
                }
                if !closed.is_empty() {
                    if b.later_seen.insert(Self::CLOSED.into())
                        && !b.touched.contains_key(Self::CLOSED)
                    {
                        b.folded.insert(Self::CLOSED.into()); // folded at first
                    }
                    let head = Head::new(Self::CLOSED, "Closed").facts(vec![fact(
                        closed.len(),
                        "closed",
                        Tone::Plain,
                    )]);
                    part(
                        ui,
                        b,
                        live.is_empty(),
                        head,
                        |_, _| {},
                        |ui, b| {
                            for t in &closed {
                                Self::row(ui, b, t);
                            }
                        },
                    );
                }
            },
        );
    }

    /// One topic: a 22 pt row; open, its whole line and its file under it
    fn row(ui: &mut Ui, b: &mut Board, t: &Topic) {
        let open = b
            .opened
            .as_ref()
            .is_some_and(|(k, n)| k == Self::KEY && *n == t.stem);
        let (rect, res) =
            ui.allocate_exact_size(vec2(ui.available_width(), CONTROL_HIGH), Sense::click());
        res.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::accesskit::Role::Button,
                true,
                format!("topic {}", t.stem),
            )
        });
        if res.hovered() || open {
            ui.painter().rect_filled(rect, CONTROL_CORNER, STRIPE);
        }
        let mut inner = ui.new_child(
            UiBuilder::new()
                .max_rect(rect.shrink2(vec2(6.0, 0.0)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        inner.spacing_mut().item_spacing.x = 10.0;
        if t.vip() && !t.closed() {
            crate::parts::pill(&mut inner, "VIP", Tone::Vip, false);
        }
        inner.add(
            Label::new(RichText::new(&t.name).font(semibold(BODY)).color(TEXT))
                .wrap_mode(TextWrapMode::Extend),
        );
        let word = state_word(&t.state); // the whole state is long ("follow-up (dug; next a picture ...)"): its word, as /topics shows
        let waiting = word == "waiting";
        let state = RichText::new(word).font(regular(BODY)).color(if waiting {
            Tone::Warn.colour()
        } else {
            TEXT3
        });
        inner.add(Label::new(state).wrap_mode(TextWrapMode::Extend));
        inner.add(Label::new(RichText::new(&t.line).font(regular(BODY)).color(TEXT2)).truncate());
        if res.clicked() {
            b.opened = (!open).then(|| (Self::KEY.to_string(), t.stem.clone()));
        }
        if open {
            Frame::new()
                .inner_margin(Margin::symmetric(6, 3))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.add(
                        Label::new(RichText::new(&t.line).font(regular(BODY)).color(TEXT)).wrap(),
                    );
                    ui.add(Label::new(
                        RichText::new(format!("~/.pr-watch-dev/topics/{}.md", t.stem))
                            .font(regular(BODY))
                            .color(TEXT3),
                    ));
                });
        }
    }
}

#[cfg(test)]
#[path = "tests/topicscard.rs"]
mod tests;
