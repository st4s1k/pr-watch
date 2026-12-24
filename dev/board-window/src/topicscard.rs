use crate::cards::{part, section, Column, Head};
use crate::cmds::devhome::DevHome;
use crate::controls::web_link;
use crate::discuss::Discuss;
use crate::links::Links;
use crate::parts::{fact, quiet, Fact};
use crate::prioritypill::PriorityPill;
use crate::reader::items::Priority;
use crate::rowslot::Faces;
use crate::topics::{grouped, Topic, TopicBucket};
use crate::Board;
use eframe::egui::{
    self, vec2, Align, Frame, Label, Layout, Margin, RichText, Sense, Ui, UiBuilder,
};
use prw_ui::splitrow::SplitRow;
use prw_ui::theme::{
    self, regular, semibold, Tone, BAR_GAP, BODY, CONTROL_CORNER, CONTROL_HIGH, NO_GAP, SMALL_GAP,
};
use std::path::{Path, PathBuf};

const MIN_LINE: f32 = 40.0;
const PANE_EXPLAINER: &str = "Topics hold open discussions and unfinished decisions between dev chats. Nothing builds or deletes them on its own; they wait for you in Dev chat, or settle in Away mode. Digs run read-only research in the background before you decide.";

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

pub struct BucketGroup {
    bucket: TopicBucket,
    topics: Vec<Topic>,
}

impl BucketGroup {
    pub fn key(&self) -> String {
        format!("{} {}", TopicsCard::KEY, self.bucket.key_word())
    }

    pub fn head<'a>(&'a self, key: &'a str) -> Head<'a> {
        Head::new(key, self.bucket.label()).facts(vec![fact(self.topics.len(), "", Tone::Plain)])
    }
}

pub struct TopicsCard;

impl TopicsCard {
    pub const KEY: &str = "TOPICS";

    fn fold_first(b: &mut Board, key: &str) {
        if b.later_seen.insert(key.into()) && !b.touched.contains_key(key) {
            b.folded.insert(key.into());
        }
    }

    pub fn heading_facts(all: &[Topic]) -> Vec<Fact> {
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

    pub fn groups(all: Vec<Topic>) -> Vec<BucketGroup> {
        grouped(all)
            .into_iter()
            .map(|(bucket, topics)| BucketGroup { bucket, topics })
            .collect()
    }

    pub fn body(ui: &mut Ui, b: &mut Board) {
        let t = theme::tokens(ui.ctx());
        ui.add_space(SMALL_GAP);
        let Some(all) = b.topics.clone().or_else(|| (*b.snap.topics).clone()) else {
            quiet(ui, "Topics not read yet.", t.faint);
            return;
        };
        let groups = Self::groups(all);
        if groups.is_empty() {
            quiet(ui, "No open topics.", t.faint);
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
        let t = theme::tokens(ui.ctx());
        ui.add(
            Label::new(
                RichText::new(PANE_EXPLAINER)
                    .font(regular(BODY))
                    .color(t.muted),
            )
            .wrap(),
        );
        let topics = b
            .topics
            .clone()
            .or_else(|| (*b.snap.topics).clone())
            .unwrap_or_default();
        let digs = b
            .digs
            .clone()
            .or_else(|| (*b.snap.digs).clone())
            .unwrap_or_default();
        let minutes = b.snap.job_session("dig").map(|s| s.minutes);
        let gate = b.snap.usage.held.clone();
        let facts = Self::heading_facts(&topics);
        if !facts.is_empty() {
            ui.horizontal_wrapped(|ui| crate::parts::facts(ui, &facts));
        }
        Self::body(ui, b);
        let digs_head = Head::new("PANE DIGS", "Digs").facts(
            crate::digscard::DigsCard::heading_facts(&digs, minutes, gate.as_ref()),
        );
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
        if b.tools.is_none() {
            return;
        }
        let all = b
            .topics
            .clone()
            .or_else(|| (*b.snap.topics).clone())
            .unwrap_or_default();
        Self::fold_first(b, Self::KEY);
        let head = Head::new(Self::KEY, "Topics")
            .column(Column::Half)
            .facts(Self::heading_facts(&all));
        section(ui, b, false, &head, |_, _| {}, Self::body);
    }

    fn waits_on_you(t: &Topic) -> bool {
        t.bucket() == Some(TopicBucket::NeedsYou)
    }

    fn discuss_for(t: &Topic) -> (Discuss, Option<String>) {
        let home = std::env::var("HOME").unwrap_or_default();
        let picture_url = t
            .picture
            .as_deref()
            .and_then(|p| Discuss::picture_url(p, Path::new(&home)));
        (
            Discuss::new(&t.stem, &t.name, t.picture.clone()),
            picture_url,
        )
    }

    pub fn row(ui: &mut Ui, b: &mut Board, t: &Topic) {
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
                .max_rect(rect.shrink2(vec2(SMALL_GAP, NO_GAP)))
                .layout(Layout::top_down(Align::Min)),
        );
        let waits = Self::waits_on_you(t);
        let (discuss, picture_url, right_w) = if waits {
            let (discuss, picture_url) = Self::discuss_for(t);
            let right_w = Discuss::buttons_w(&inner, picture_url.is_some(), Faces::Worded);
            (Some(discuss), picture_url, right_w)
        } else {
            (None, None, 0.0)
        };
        SplitRow::single(right_w)
            .min_height(CONTROL_HIGH)
            .gap(BAR_GAP)
            .show(
                &mut inner,
                |ui| {
                    ui.spacing_mut().item_spacing.x = BAR_GAP;
                    if let Some(level) = t.level().filter(|_| t.bucket().is_some()) {
                        PriorityPill(level).show(ui);
                    }
                    let title_w = prw_ui::parts::text_width(ui.ctx(), &t.name, semibold(BODY));
                    let show_line =
                        !t.line.is_empty() && ui.available_width() - title_w - BAR_GAP >= MIN_LINE;
                    ui.add(
                        Label::new(RichText::new(&t.name).font(semibold(BODY)).color(tok.text))
                            .truncate(),
                    );
                    if show_line {
                        ui.add(
                            Label::new(RichText::new(&t.line).font(regular(BODY)).color(tok.muted))
                                .truncate(),
                        );
                    }
                },
                |ui| {
                    if let Some(discuss) = discuss.as_ref() {
                        Discuss::buttons(ui, b, discuss, picture_url.as_deref(), Faces::Worded);
                    }
                },
            );
        if res.clicked() {
            b.opened = (!open).then(|| (Self::KEY.to_string(), t.stem.clone()));
        }
        if open {
            Frame::new()
                .inner_margin(Margin::symmetric(theme::SMALL_MARGIN, theme::ROW_MARGIN))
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
                    if t.bucket().is_some() && !waits {
                        let (discuss, picture_url) = Self::discuss_for(t);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = BAR_GAP;
                            Discuss::buttons(
                                ui,
                                b,
                                &discuss,
                                picture_url.as_deref(),
                                Faces::Worded,
                            );
                        });
                    }
                });
        }
    }

    fn topic_path(b: &Board, stem: &str) -> PathBuf {
        let home = b.tools.as_deref().map_or_else(DevHome::mac, DevHome::of);
        home.join("topics").join(format!("{stem}.md"))
    }
}
