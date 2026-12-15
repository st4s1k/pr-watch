use crate::cards::{part, section, Column, Head};
use crate::cmds::devhome::DevHome;
use crate::controls::web_link;
use crate::discuss::Discuss;
use crate::links::Links;
use crate::parts::{fact, Fact};
use crate::prioritypill::PriorityPill;
use crate::reader::items::Priority;
use crate::topics::{grouped, open, Topic, TopicBucket};
use crate::Board;
use eframe::egui::{
    self, vec2, Align, Frame, Label, Layout, Margin, RichText, Sense, TextWrapMode, Ui, UiBuilder,
};
use prw_ui::theme::{self, regular, semibold, Tone, BODY, CONTROL_CORNER, CONTROL_HIGH};
use std::path::{Path, PathBuf};

struct StateStyle {
    title: Option<Tone>,
    tone: Tone,
}

fn state_style(bucket: TopicBucket) -> StateStyle {
    match bucket {
        TopicBucket::NeedsYou => StateStyle {
            title: Some(Tone::Amber),
            tone: Tone::Amber,
        },
        TopicBucket::Open => StateStyle {
            title: None,
            tone: Tone::Plain,
        },
    }
}

struct BucketGroup {
    bucket: TopicBucket,
    topics: Vec<Topic>,
}

impl BucketGroup {
    fn key(&self) -> String {
        format!("{} {}", TopicsCard::KEY, self.bucket.key_word())
    }

    fn head<'a>(&'a self, key: &'a str) -> Head<'a> {
        Head::new(key, self.bucket.label()).facts(vec![fact(self.topics.len(), "", Tone::Plain)])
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
        let levels = [Priority::Urgent, Priority::High]
            .into_iter()
            .filter_map(|level| {
                let count = all
                    .iter()
                    .filter(|t| t.bucket().is_some() && t.level() == Some(level))
                    .count();
                (count > 0).then(|| Fact {
                    lit: true,
                    ..fact(count, level.word(), PriorityPill(level).tone())
                })
            });
        let buckets = TopicBucket::ALL.into_iter().filter_map(|bucket| {
            let count = all.iter().filter(|t| t.bucket() == Some(bucket)).count();
            if count == 0 {
                return None;
            }
            let style = state_style(bucket);
            Some(Fact {
                lit: style.tone == Tone::Amber,
                ..fact(count, bucket.label(), style.tone)
            })
        });
        levels.chain(buckets).collect()
    }

    fn groups(all: Vec<Topic>) -> Vec<BucketGroup> {
        grouped(all)
            .into_iter()
            .map(|(bucket, topics)| BucketGroup { bucket, topics })
            .collect()
    }

    pub fn body(ui: &mut Ui, b: &mut Board) {
        let t = theme::tokens(ui.ctx());
        let all = match (&b.topics, &b.tools) {
            (Some(cached), _) => cached.clone(),
            (None, Some(tools)) => b.topics.get_or_insert_with(|| open(tools)).clone(),
            (None, None) => vec![],
        };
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
            if group.bucket != TopicBucket::NeedsYou {
                Self::fold_first(b, &key);
            }
            let mut head = group.head(&key);
            if let Some(tone) = state_style(group.bucket).title {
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

    pub fn pane_body(ui: &mut Ui, b: &mut Board) {
        let topics = match (&b.topics, &b.tools) {
            (Some(cached), _) => cached.clone(),
            (None, Some(tools)) => b.topics.get_or_insert_with(|| open(tools)).clone(),
            (None, None) => vec![],
        };
        let digs = match (&b.digs, &b.tools) {
            (Some(cached), _) => cached.clone(),
            (None, Some(tools)) => b
                .digs
                .get_or_insert_with(|| crate::loops::digs::Real::at(tools).in_order())
                .clone(),
            (None, None) => vec![],
        };
        let minutes = crate::read::job_session(&b.read, "dig").map(|s| s.minutes);
        let gate = crate::read::usage(&b.read).held;
        let topics_head = Head::new("PANE TOPICS", "Topics").facts(Self::heading_facts(&topics));
        section(ui, b, true, &topics_head, |_, _| {}, Self::body);
        let digs_head = Head::new("PANE DIGS", "Digs")
            .facts(crate::digscard::DigsCard::heading_facts(
                &digs,
                minutes,
                gate.as_ref(),
            ))
            .icon(Some(prw_ui::icons::Icon::Logs));
        section(
            ui,
            b,
            false,
            &digs_head,
            |_, _| {},
            crate::digscard::DigsCard::body,
        );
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

    fn waits_on_you(t: &Topic) -> bool {
        t.bucket() == Some(TopicBucket::NeedsYou)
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
        if Self::waits_on_you(t) {
            let home = std::env::var("HOME").unwrap_or_default();
            let picture_url = t
                .picture
                .as_deref()
                .and_then(|p| Discuss::picture_url(p, Path::new(&home)));
            let discuss = Discuss::new(&t.stem, &t.name, t.picture.clone());
            inner.with_layout(Layout::right_to_left(Align::Center), |ui| {
                Discuss::buttons_rtl(ui, b, &discuss, picture_url.as_deref());
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(
                        Label::new(RichText::new(&t.line).font(regular(BODY)).color(tok.muted))
                            .truncate(),
                    );
                });
            });
        } else {
            inner.add(
                Label::new(RichText::new(&t.line).font(regular(BODY)).color(tok.muted)).truncate(),
            );
        }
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
