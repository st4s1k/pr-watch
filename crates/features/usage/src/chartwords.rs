//! The words under the Usage chart, in the page's words.
use crate::words::UsageWords;
use crate::zigzag::{Turn, Zig, HOUR};

/// "about 3 h", "under 1 h".
fn hours(span: f64) -> String {
    if span < 1.0 {
        "under 1 h".into()
    } else {
        format!("about {} h", span.round_ties_even() as i64)
    }
}

/// An hourly pace in %: one decimal below 10 ("0.3", "4"), whole above.
fn per_hour(rate: f64) -> String {
    if rate < 10.0 {
        format!("{rate:.1}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .into()
    } else {
        format!("{}", rate.round_ties_even() as i64)
    }
}

/// The first full turn of the path in words: when passes pause, how long they wait, when they go on, and how long they
/// run after that. `time` says an x as a time.
pub struct Cycle {
    pub pause: Option<String>,
    pub wait: Option<String>,
    pub back: Option<String>,
    /// "passes run about 3 h, then wait about 8 h", or "".
    pub sentence: String,
}

impl Cycle {
    /// The first turn of `zig`, with each x said by `time`.
    pub fn of(zig: &Zig, time: impl Fn(f64) -> String) -> Cycle {
        let first = |kind: Turn, after: Option<f64>| {
            zig.turns
                .iter()
                .find(|(turn, x)| *turn == kind && after.is_none_or(|after| *x > after))
                .map(|(_, x)| *x)
        };
        let pause = first(Turn::Pause, None);
        let back = pause.and_then(|pause| first(Turn::GoOn, Some(pause)));
        let again = back.and_then(|back| first(Turn::Pause, Some(back)));
        let wait = pause.zip(back).map(|(pause, back)| (back - pause) / HOUR);
        let run = back.zip(again).map(|(back, again)| (again - back) / HOUR);
        Cycle {
            pause: pause.map(&time),
            wait: wait.map(hours),
            back: back.map(&time),
            sentence: run.zip(wait).map_or_else(String::new, |(run, wait)| {
                format!("passes run {}, then wait {}", hours(run), hours(wait))
            }),
        }
    }

    /// Where the week runs out: "runs out · Sat 12:40 · at its usual pace, 4 % an hour: passes run under 1 h, then wait about 8 h".
    pub fn out(&self, time: &str, rate: f64) -> String {
        let said = format!(
            "runs out · {time} · at its usual pace, {} % an hour",
            per_hour(rate)
        );
        if self.sentence.is_empty() {
            said
        } else {
            format!("{said}: {}", self.sentence)
        }
    }

    /// The Day view's sentence about the next turns of the path.
    pub fn day(&self, resume: bool) -> String {
        match (&self.pause, &self.wait, &self.back) {
            (Some(pause), Some(wait), Some(back)) => {
                format!(
                    "At its usual pace: passes pause about {pause}, wait {wait}, go on about {back}."
                )
            }
            (Some(pause), _, _) if !resume => {
                format!("At its usual pace: passes keep to the budget line from about {pause}.")
            }
            _ => "At its usual pace: no pause today.".into(),
        }
    }
}

pub fn catch(time: &str) -> String {
    format!("catches up · {time} · if PR Watch uses nothing more")
}

/// Whether one more pass fits, with the resume row off: "next pass fits · about 0.2 % · 12 min · under the budget line".
pub fn room(fits: bool, one: f64, minutes: Option<f64>) -> String {
    let long = minutes
        .filter(|minutes| *minutes > 0.0)
        .map_or_else(String::new, |minutes| {
            format!(" · {} min", minutes.round_ties_even() as i64)
        });
    format!(
        "next pass {} · about {} %{long} · {} the budget line",
        if fits { "fits" } else { "does not fit" },
        UsageWords::percent(one),
        if fits { "under" } else { "over" }
    )
}

#[cfg(test)]
#[path = "tests/chartwords.rs"]
mod tests;
