use crate::cards::{part, section, Column, Head};
use crate::cmds::devhome::DevHome;
use crate::controls::web_link;
use crate::links::Links;
use crate::parts::{fact, Fact};
use crate::prioritypill::PriorityPill;
use crate::reader::items::Priority;
use crate::topics::{grouped, open, state_label, state_order, state_word, Topic};
use crate::Board;
use eframe::egui::{
    self, vec2, Align, Frame, Label, Layout, Margin, RichText, Sense, TextWrapMode, Ui, UiBuilder,
};
use prw_ui::theme::{self, regular, semibold, Tone, BODY, CONTROL_CORNER, CONTROL_HIGH};
use std::path::PathBuf;

struct StateStyle {
    title: Option<Tone>,
    tone: Tone,
}

fn state_style(word: &str) -> StateStyle {
    match word {
        "asking" => StateStyle {
            title: Some(Tone::Amber),
            tone: Tone::Amber,
        },
        "waiting" => StateStyle {
            title: Some(Tone::Muted),
            tone: Tone::Plain,
        },
        _ => StateStyle {
            title: None,
            tone: Tone::Plain,
        },
    }
}

struct StateGroup {
    word: String,
    topics: Vec<Topic>,
}

impl StateGroup {
    fn key(&self) -> String {
        format!("{} {}", TopicsCard::KEY, self.word)
    }

    fn head<'a>(&'a self, key: &'a str) -> Head<'a> {
        Head::new(key, state_label(&self.word)).facts(vec![fact(
            self.topics.len(),
            "",
            Tone::Plain,
        )])
    }
}

pub struct TopicsCard;

impl TopicsCard {
    const KEY: &str = "TOPICS";

    fn fold_first(b: &mut Board, key: &str) {
        if b.later_seen.insert(key.into()) && !b.touched.contains_key(key) {
            b.folded.insert(key.into());
        }
    }

    fn heading_facts(all: &[Topic]) -> Vec<Fact> {
        let mut counts: Vec<(&str, usize)> = Vec::new();
        for word in all.iter().map(|t| state_word(&t.state)) {
            match counts.iter_mut().find(|(w, _)| *w == word) {
                Some((_, n)) => *n += 1,
                None => counts.push((word, 1)),
            }
        }
        counts.sort_by_key(|(w, _)| state_order(w));
        let levels = [Priority::Urgent, Priority::High]
            .into_iter()
            .filter_map(|level| {
                let count = all
                    .iter()
                    .filter(|t| t.level() == Some(level) && !t.closed())
                    .count();
                (count > 0).then(|| Fact {
                    lit: true,
                    ..fact(count, level.word(), PriorityPill(level).tone())
                })
            });
        levels
            .chain(counts.into_iter().map(|(w, n)| {
                let style = state_style(w);
                Fact {
                    lit: style.tone == Tone::Amber,
                    ..fact(n, state_label(w), style.tone)
                }
            }))
            .collect()
    }

    fn groups(all: Vec<Topic>) -> Vec<StateGroup> {
        let (live, closed) = grouped(all);
        let mut groups: Vec<StateGroup> = Vec::new();
        for t in live.into_iter().chain(closed) {
            let word = state_word(&t.state);
            match groups.iter_mut().find(|g| g.word == word) {
                Some(group) => group.topics.push(t),
                None => groups.push(StateGroup {
                    word: word.to_string(),
                    topics: vec![t],
                }),
            }
        }
        groups.sort_by(|a, b| state_order(&a.word).cmp(&state_order(&b.word)));
        groups
    }

    pub fn body(ui: &mut Ui, b: &mut Board) {
        let t = theme::tokens(ui.ctx());
        let Some(tools) = b.tools.clone() else {
            ui.add(Label::new(
                RichText::new("No open topics.")
                    .font(regular(BODY))
                    .color(t.faint),
            ));
            return;
        };
        let all = b.topics.get_or_insert_with(|| open(&tools)).clone();
        let groups = Self::groups(all);
        ui.add_space(6.0);
        if groups.is_empty() {
            ui.add(Label::new(
                RichText::new("No open topics.")
                    .font(regular(BODY))
                    .color(t.faint),
            ));
            return;
        }
        for group in &groups {
            let key = group.key();
            if group.word != "asking" {
                Self::fold_first(b, &key);
            }
            let mut head = group.head(&key);
            if let Some(tone) = state_style(&group.word).title {
                head = head.title_colour(tone.colour(t));
            }
            part(
                ui,
                b,
                true,
                &head,
                |_, _| {},
                |ui, b| {
                    for t in &group.topics {
                        Self::row(ui, b, t);
                    }
                },
            );
        }
    }

    pub fn show(ui: &mut Ui, b: &mut Board) {
        let Some(tools) = b.tools.clone() else { return };
        let all = b.topics.get_or_insert_with(|| open(&tools)).clone();
        Self::fold_first(b, Self::KEY);
        let head = Head::new(Self::KEY, "Topics")
            .column(Column::Half)
            .facts(Self::heading_facts(&all));
        section(ui, b, false, &head, |_, _| {}, Self::body);
    }

    fn row(ui: &mut Ui, b: &mut Board, t: &Topic) {
        let tok = theme::tokens(ui.ctx());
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
            ui.painter().rect_filled(rect, CONTROL_CORNER, tok.stripe);
        }
        let mut inner = ui.new_child(
            UiBuilder::new()
                .max_rect(rect.shrink2(vec2(6.0, 0.0)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        inner.spacing_mut().item_spacing.x = 10.0;
        if let Some(level) = t.level().filter(|_| !t.closed()) {
            PriorityPill(level).show(&mut inner);
        }
        inner.add(
            Label::new(RichText::new(&t.name).font(semibold(BODY)).color(tok.text))
                .wrap_mode(TextWrapMode::Extend),
        );
        inner.add(
            Label::new(RichText::new(&t.line).font(regular(BODY)).color(tok.muted)).truncate(),
        );
        if res.clicked() {
            b.opened = (!open).then(|| (Self::KEY.to_string(), t.stem.clone()));
        }
        if open {
            Frame::new()
                .inner_margin(Margin::symmetric(6, 3))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.add(
                        Label::new(RichText::new(&t.line).font(regular(BODY)).color(tok.text))
                            .wrap(),
                    );
                    let label = format!("~/.pr-watch-dev/topics/{}.md", t.stem);
                    let path = Self::topic_path(b, &t.stem);
                    match Links::file(&path.to_string_lossy()) {
                        Some(url) => web_link(ui, &label, &url),
                        None => {
                            ui.add(Label::new(
                                RichText::new(label).font(regular(BODY)).color(tok.faint),
                            ));
                        }
                    }
                });
        }
    }

    fn topic_path(b: &Board, stem: &str) -> PathBuf {
        let home = b.tools.as_deref().map_or_else(DevHome::mac, DevHome::of);
        home.join("topics").join(format!("{stem}.md"))
    }
}

#[cfg(test)]
#[path = "tests/topicscard.rs"]
mod tests;
