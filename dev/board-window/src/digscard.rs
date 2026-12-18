use crate::cards::{section, Head};
use crate::controls::Controls;
use crate::loops::digs::{Dig, Real};
use crate::parts::{fact, Fact};
use crate::reader::gateheld::GatePause;
use crate::sessionview::{Target, View};
use crate::side::Side;
use crate::Board;
use eframe::egui::{Label, RichText, TextWrapMode, Ui};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, regular, semibold, Tone, BAR_GAP, BODY, CONTROL_HIGH, PAD, SMALL_GAP};

pub struct DigsCard;

pub const RUNNING: &str = "running";
pub const GATED: &str = "waits for the gate";

impl DigsCard {
    const KEY: &str = "DIGS";

    pub fn words(
        d: &Dig,
        ahead: Option<&str>,
        running: Option<u64>,
        gate: Option<&GatePause>,
    ) -> Vec<(String, Tone)> {
        if d.state == Dig::PARKED {
            return vec![("Parked".into(), Tone::Amber)];
        }
        if let Some(minutes) = running.filter(|_| d.state == Dig::RUNNING) {
            return vec![(format!("Running · {minutes} min"), Tone::Green)];
        }
        match (ahead, gate) {
            (None, Some(g)) => {
                let back = if g.until.is_empty() {
                    &g.next_look
                } else {
                    &g.until
                };
                vec![
                    ("Waits for the usage gate".into(), Tone::Amber),
                    (format!("back {back}"), Tone::Plain),
                ]
            }
            (Some(topic), _) => vec![
                ("Queued".into(), Tone::Plain),
                (format!("next after {topic}"), Tone::Plain),
            ],
            (None, None) => vec![("Queued".into(), Tone::Plain)],
        }
    }

    fn word_of(
        all: &[Dig],
        at: usize,
        running: Option<u64>,
        gate: Option<&GatePause>,
    ) -> Vec<(String, Tone)> {
        let ahead = all[..at]
            .iter()
            .rev()
            .find(|d| d.state != Dig::PARKED)
            .map(|d| d.topic.as_str());
        Self::words(&all[at], ahead, running, gate)
    }

    pub fn running_count(board: &Board) -> usize {
        let all = board
            .digs
            .as_deref()
            .or(board.snap.digs.as_deref())
            .unwrap_or(&[]);
        let minutes = board.snap.job_session("dig").map(|s| s.minutes);
        let gate = &board.snap.usage.held;
        (0..all.len())
            .filter(|&at| {
                Self::word_of(all, at, minutes, gate.as_ref())
                    .first()
                    .is_some_and(|(word, _)| word.starts_with("Running"))
            })
            .count()
    }

    pub(crate) fn heading_facts(
        all: &[Dig],
        running: Option<u64>,
        gate: Option<&GatePause>,
    ) -> Vec<Fact> {
        let mut counts: Vec<(&str, usize, Tone)> = vec![
            (RUNNING, 0, Tone::Plain),
            (GATED, 0, Tone::Amber),
            ("queued", 0, Tone::Plain),
            ("parked", 0, Tone::Amber),
        ];
        for at in 0..all.len() {
            let first = Self::word_of(all, at, running, gate)
                .into_iter()
                .next()
                .map(|(word, _)| word)
                .unwrap_or_default();
            let slot = match first.as_str() {
                "Parked" => 3,
                "Queued" => 2,
                "Waits for the usage gate" => 1,
                _ => 0,
            };
            counts[slot].1 += 1;
        }
        counts
            .into_iter()
            .filter(|(_, count, _)| *count > 0)
            .map(|(word, count, tone)| fact(count, word, tone))
            .collect()
    }

    pub fn body(ui: &mut Ui, b: &mut Board) {
        let t = theme::tokens(ui.ctx());
        let all = match (&b.digs, &b.tools) {
            (Some(cached), _) => cached.clone(),
            (None, Some(tools)) => b
                .digs
                .get_or_insert_with(|| Real::at(tools).in_order())
                .clone(),
            (None, None) => vec![],
        };
        let live = b.snap.job_session("dig").cloned();
        let minutes = live.as_ref().map(|s| s.minutes);
        let gate = b.snap.usage.held.clone();
        ui.add_space(SMALL_GAP);
        if all.is_empty() {
            ui.add(Label::new(
                RichText::new("No digs waiting.")
                    .font(regular(BODY))
                    .color(t.faint),
            ));
        }
        for at in 0..all.len() {
            let words = Self::word_of(&all, at, minutes, gate.as_ref());
            let shown = live.as_ref().filter(|_| all[at].state == Dig::RUNNING);
            Self::row(ui, b, &all[at], &words, shown);
        }
        if b.log {
            Side::log_fold(ui, b);
        }
        View::under(ui, b, "digs");
    }

    pub fn show(ui: &mut Ui, b: &mut Board) {
        let Some(tools) = b.tools.clone() else { return };
        let all = b
            .digs
            .get_or_insert_with(|| Real::at(&tools).in_order())
            .clone();
        let live = b.snap.job_session("dig").cloned();
        let minutes = live.as_ref().map(|s| s.minutes);
        let gate = b.snap.usage.held.clone();
        let head = Head::new(Self::KEY, "Digs")
            .facts(Self::heading_facts(&all, minutes, gate.as_ref()))
            .icon(Some(Icon::Logs));
        section(ui, b, false, &head, |_, _| {}, Self::body);
    }

    fn row(
        ui: &mut Ui,
        b: &mut Board,
        d: &Dig,
        words: &[(String, Tone)],
        live: Option<&crate::reader::sessions::RunnerSession>,
    ) {
        let t = theme::tokens(ui.ctx());
        let draw_text = |ui: &mut Ui| {
            ui.spacing_mut().item_spacing.x = BAR_GAP;
            ui.add(
                Label::new(RichText::new(&d.topic).font(semibold(BODY)).color(t.text))
                    .wrap_mode(TextWrapMode::Extend),
            );
            for (word, tone) in words {
                let colour = if *tone == Tone::Plain {
                    t.faint
                } else {
                    tone.colour(t)
                };
                ui.add(
                    Label::new(RichText::new(word).font(regular(BODY)).color(colour))
                        .wrap_mode(TextWrapMode::Extend),
                );
            }
        };
        let mut draw_actions = |ui: &mut Ui, s: &crate::reader::sessions::RunnerSession| {
            ui.spacing_mut().item_spacing.x = BAR_GAP;
            if Controls::session(ui, b, &d.topic, None, true) {
                b.open_session("digs", Target::of_runner(s));
            }
            if Controls::log(ui, b, &d.topic, false) {
                b.log = true;
            }
        };
        let Some(s) = live else {
            ui.horizontal(draw_text);
            return;
        };
        let topic_w = ui
            .painter()
            .layout_no_wrap(d.topic.clone(), semibold(BODY), t.text)
            .size()
            .x;
        let words_w: f32 = words
            .iter()
            .map(|(w, _)| {
                ui.painter()
                    .layout_no_wrap(w.clone(), regular(BODY), t.text)
                    .size()
                    .x
                    + BAR_GAP
            })
            .sum();
        let actions_w = prw_ui::parts::text_width(ui.ctx(), "Session", regular(BODY))
            + prw_ui::parts::text_width(ui.ctx(), "Log", regular(BODY))
            + CONTROL_HIGH
            + CONTROL_HIGH
            + PAD * 4.0
            + BAR_GAP * 2.0;
        if topic_w + words_w + actions_w <= ui.available_width() {
            ui.horizontal(|ui| {
                draw_text(ui);
                draw_actions(ui, s);
            });
        } else {
            ui.horizontal(draw_text);
            ui.horizontal(|ui| {
                draw_actions(ui, s);
            });
        }
    }
}
