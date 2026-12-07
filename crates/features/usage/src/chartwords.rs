use crate::words::UsageWords;
use crate::zigzag::{Turn, Zig, HOUR};
use prw_types::whole::Whole;

fn hours(span: f64) -> String {
    if span < 1.0 {
        "under 1 h".into()
    } else {
        format!("about {} h", Whole::of(span.round_ties_even()))
    }
}

fn per_hour(rate: f64) -> String {
    if rate < 10.0 {
        format!("{rate:.1}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .into()
    } else {
        format!("{}", Whole::of(rate.round_ties_even()))
    }
}

pub struct Cycle {
    pub pause: Option<String>,
    pub wait: Option<String>,
    pub back: Option<String>,
    pub sentence: String,
}

impl Cycle {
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

pub fn room(fits: bool, one: f64, minutes: Option<f64>) -> String {
    let long = minutes
        .filter(|minutes| *minutes > 0.0)
        .map_or_else(String::new, |minutes| {
            format!(" · {} min", Whole::of(minutes.round_ties_even()))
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
