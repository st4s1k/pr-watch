use super::queueadd;
use super::refactorfind::{ask, worst_first, Kind, Measure, MOST_ITEMS};
use super::tracetally::{Tally, TraceDay};
use crate::cmds::devhome::DevHome;
use crate::control::holds::Holds;
use crate::control::logs::DaySpans;
use crate::queue::text::slug;
use crate::reader::holds::pause_id;
use crate::ship::release::ShipRelease as _;
use crate::ship::world::Real as Ship;
use prw_core::trace::Line;
use std::cmp::Reverse;
use std::path::Path;

const LANE: &str = "tools";
const TOP: usize = 3;
const FAILS: u64 = 2;
const REFUSALS: u64 = 5;
const DECISION: &str = "PR Watch measures itself with tracing spans, kept a week; slow parts become bugs through Errors triage (2026-11-27).";

pub trait ToolsPassWorld {
    fn queued(&mut self) -> Vec<String>;
    fn paused(&mut self) -> bool;
    fn add(&mut self, text: &str) -> (bool, String);
    fn say(&mut self, line: &str);
}

fn top(kind: Kind, found: impl Iterator<Item = (String, u64)>) -> Vec<Measure> {
    let mut found: Vec<Measure> = found
        .map(|(what, number)| Measure { kind, what, number })
        .collect();
    found.sort_by_key(|m| Reverse(m.number));
    found.truncate(TOP);
    found
}

pub fn measures(lines: &[Line]) -> Vec<Measure> {
    let day = TraceDay(lines);
    let steps = day.tally(|line| (line.name != "stream").then(|| TraceDay::step_of(line)));
    let fails = day.tally(|line| {
        TraceDay::failed(line).then(|| match TraceDay::text_of(line, "item") {
            "" => TraceDay::step_of(line),
            item => format!(
                "{} of {}",
                TraceDay::step_of(line),
                item.trim_end_matches('.')
            ),
        })
    });
    let refusals = day.tally(|line| {
        (line.name == "hook" && TraceDay::text_of(line, "verdict") == "deny").then(|| {
            format!(
                "{} {}",
                TraceDay::text_of(line, "hook"),
                TraceDay::text_of(line, "rule")
            )
            .trim_end()
            .to_string()
        })
    });
    let often = |found: Vec<(String, Tally)>, least: u64| {
        found
            .into_iter()
            .filter(move |(_, tally)| tally.count >= least)
            .map(|(what, tally)| (what, tally.count))
    };
    worst_first(vec![
        top(
            Kind::Step,
            steps
                .into_iter()
                .map(|(step, tally)| (step, (tally.ms + 30_000) / 60_000)),
        ),
        top(
            Kind::Tokens,
            day.by_kind()
                .into_iter()
                .map(|(kind, tally)| (kind, (tally.tokens + 500) / 1000)),
        ),
        top(Kind::Fails, often(fails, FAILS)),
        top(Kind::Refusals, often(refusals, REFUSALS)),
    ])
}

pub fn tools_item(m: &Measure, day: &str) -> Option<(String, String, String)> {
    if m.number == 0 {
        return None;
    }
    let (kind, title, gain) = ask(m);
    let text = format!(
        "**{title}** *(S · bug)* Found by the finder's tools pass over the trace of {day}: {kind} {}, {}. `prw-dev run trace --day {day}` shows its spans.\n\
         Gain: {gain}; say the new number in the commit.\n\
         Follows: DECISIONS \"{DECISION}\"\n",
        m.what, m.number
    );
    Some((slug(&title), title, text))
}

pub fn pass(w: &mut dyn ToolsPassWorld, text: &str, day: &str) {
    if w.paused() {
        return w.say("finder: paused, no tools items from the trace");
    }
    let lines: Vec<Line> = text.lines().filter_map(Line::parse).collect();
    let queued = w.queued();
    let found = measures(&lines);
    let mut items = found
        .iter()
        .filter_map(|m| tools_item(m, day))
        .filter(|(id, ..)| !queued.contains(id))
        .peekable();
    if items.peek().is_none() {
        return w.say(&format!(
            "finder: the trace of {day} shows nothing new to queue"
        ));
    }
    let mut went = 0;
    for (_, title, text) in items {
        let (ok, said) = w.add(&text);
        w.say(&format!("finder: {title} {said}"));
        went += usize::from(ok);
        if went == MOST_ITEMS {
            break;
        }
    }
}

struct Real(Ship);

impl ToolsPassWorld for Real {
    fn queued(&mut self) -> Vec<String> {
        let queued = self.0.q.pairs.in_dir(LANE);
        queued.into_iter().map(|item| item.id).collect()
    }

    fn paused(&mut self) -> bool {
        Holds::read(&DevHome::of(&self.0.q.tools).join("state"))
            .paused
            .contains_key(pause_id("finder"))
    }

    fn add(&mut self, text: &str) -> (bool, String) {
        queueadd::add_job(&self.0.q, text, LANE, false)
    }

    fn say(&mut self, line: &str) {
        self.0.say(line);
    }
}

pub fn run(tools: &Path, spans: &DaySpans) {
    pass(&mut Real(Ship::at(tools, "")), &spans.text, &spans.day);
}
