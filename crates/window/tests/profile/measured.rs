use prw_window::profilecost::Cost;
use std::collections::BTreeSet;
use std::time::Duration;

pub struct Measured {
    pub name: &'static str,
    pub times: Vec<Duration>,
    pub costs: Vec<Cost>,
}

impl Measured {
    pub fn new(name: &'static str, times: Vec<Duration>, frames: &[Vec<Cost>]) -> Self {
        Measured {
            name,
            times,
            costs: Self::middle(frames),
        }
    }

    pub fn median(&self) -> Duration {
        let mut times = self.times.clone();
        times.sort();
        times[times.len() / 2]
    }

    pub fn median_ms(&self) -> f64 {
        self.median().as_secs_f64() * 1000.0
    }

    pub fn calls(&self, scope: &str) -> usize {
        self.costs
            .iter()
            .filter(|cost| cost.name == scope)
            .map(|cost| cost.calls)
            .sum()
    }

    pub fn top(&self, count: usize) -> &[Cost] {
        &self.costs[..count.min(self.costs.len())]
    }

    pub fn line(&self) -> String {
        let costs: Vec<String> = self
            .top(3)
            .iter()
            .map(|cost| {
                format!(
                    "{} ({}) {:.3} ms, {} calls",
                    cost.name,
                    cost.place,
                    cost.ms(),
                    cost.calls
                )
            })
            .collect();
        format!(
            "{} | {:.2} ms | {}",
            self.name,
            self.median_ms(),
            costs.join("; ")
        )
    }

    fn middle(frames: &[Vec<Cost>]) -> Vec<Cost> {
        let places: BTreeSet<&str> = frames
            .iter()
            .flatten()
            .map(|cost| cost.place.as_str())
            .collect();
        let mut costs: Vec<Cost> = places
            .into_iter()
            .map(|place| {
                let mut seen = frames
                    .iter()
                    .map(|frame| frame.iter().find(|cost| cost.place == place));
                let name = seen.find_map(|cost| cost.map(|cost| cost.name.clone()));
                let mut calls: Vec<usize> = Self::of_place(frames, place, |cost| cost.calls);
                let mut times: Vec<i64> = Self::of_place(frames, place, |cost| cost.self_ns);
                calls.sort_unstable();
                times.sort_unstable();
                Cost {
                    name: name.unwrap_or_default(),
                    place: place.to_string(),
                    calls: calls[calls.len() / 2],
                    self_ns: times[times.len() / 2],
                }
            })
            .collect();
        costs.sort_by(|a, b| {
            b.self_ns
                .cmp(&a.self_ns)
                .then_with(|| a.place.cmp(&b.place))
        });
        costs
    }

    fn of_place<T: Default>(frames: &[Vec<Cost>], place: &str, read: fn(&Cost) -> T) -> Vec<T> {
        frames
            .iter()
            .map(|frame| {
                frame
                    .iter()
                    .find(|cost| cost.place == place)
                    .map(read)
                    .unwrap_or_default()
            })
            .collect()
    }
}
