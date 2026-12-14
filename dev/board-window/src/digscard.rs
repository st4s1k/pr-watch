use crate::cards::{section, Head};
use crate::controls::{Controls, Kind};
use crate::loops::digs::{Dig, Real};
use crate::parts::{fact, Fact};
use crate::read::{job_session, usage};
use crate::reader::gateheld::GatePause;
use crate::sessionview::{Target, View};
use crate::side::Side;
use crate::Board;
use eframe::egui::{vec2, Align, Label, Layout, RichText, Sense, TextWrapMode, Ui, UiBuilder};
use prw_ui::icons::Icon;
use prw_ui::theme::{
    self, regular, semibold, Tone, BAR_GAP, BODY, CONTROL_HIGH, NO_GAP, SMALL_GAP,
};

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
        let all = board.digs.as_deref().unwrap_or(&[]);
        let minutes = job_session(&board.read, "dig").map(|s| s.minutes);
        let gate = usage(&board.read).held;
        (0..all.len())
            .filter(|&at| {
                Self::word_of(all, at, minutes, gate.as_ref())
                    .first()
                    .is_some_and(|(word, _)| word.starts_with("Running"))
            })
            .count()
    }

    fn heading_facts(all: &[Dig], running: Option<u64>, gate: Option<&GatePause>) -> Vec<Fact> {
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
        let Some(tools) = b.tools.clone() else {
            ui.add(Label::new(
                RichText::new("No digs waiting.")
                    .font(regular(BODY))
                    .color(t.faint),
            ));
            return;
        };
        let all = b
            .digs
            .get_or_insert_with(|| Real::at(&tools).in_order())
            .clone();
        let live = job_session(&b.read, "dig");
        let minutes = live.as_ref().map(|s| s.minutes);
        let gate = usage(&b.read).held;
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
        let live = job_session(&b.read, "dig");
        let minutes = live.as_ref().map(|s| s.minutes);
        let gate = usage(&b.read).held;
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
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), CONTROL_HIGH), Sense::hover());
        let mut inner = ui.new_child(
            UiBuilder::new()
                .max_rect(rect.shrink2(vec2(SMALL_GAP, NO_GAP)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        inner.spacing_mut().item_spacing.x = BAR_GAP;
        inner.add(
            Label::new(RichText::new(&d.topic).font(semibold(BODY)).color(t.text))
                .wrap_mode(TextWrapMode::Extend),
        );
        for (word, tone) in words {
            let colour = if *tone == Tone::Plain {
                t.faint
            } else {
                tone.colour(t)
            };
            inner.add(
                Label::new(RichText::new(word).font(regular(BODY)).color(colour))
                    .wrap_mode(TextWrapMode::Extend),
            );
        }
        if let Some(s) = live {
            if Controls::action(
                &mut inner,
                b,
                Icon::Sessions,
                "Session",
                &d.topic,
                Kind::Plain,
                vec![],
            ) {
                b.open_session("digs", Target::of_runner(s));
            }
            if Controls::action(
                &mut inner,
                b,
                Icon::Logs,
                "Log",
                &d.topic,
                Kind::Plain,
                vec![],
            ) {
                b.log = true;
            }
        }
    }
}
