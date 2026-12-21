use prw_core::trace::Line;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub count: u64,
    pub ms: u64,
    pub fails: u64,
    pub tokens: u64,
    pub usd: f64,
}

pub struct TraceDay<'a>(pub &'a [Line]);

impl TraceDay<'_> {
    pub fn text_of<'l>(line: &'l Line, key: &str) -> &'l str {
        line.fields.get(key).and_then(Value::as_str).unwrap_or("")
    }

    pub fn step_of(line: &Line) -> String {
        let part = match line.name.as_str() {
            "session" => "stage",
            "wait" => "for",
            "start" => "step",
            "hook" => "hook",
            _ => return line.name.clone(),
        };
        match Self::text_of(line, part) {
            "" => format!("{}:-", line.name),
            word => format!("{}:{word}", line.name),
        }
    }

    pub fn failed(line: &Line) -> bool {
        let result = Self::text_of(line, "result");
        match line.name.as_str() {
            "session" => result.starts_with("FAILED") || result == "no result",
            "ship" => result != "shipped",
            "cargo" => result == "fail" || result == "missing",
            _ => false,
        }
    }

    fn child_ms(&self) -> HashMap<&str, u64> {
        let mut kids: HashMap<&str, u64> = HashMap::new();
        for line in self.0 {
            if line.name == "stream" {
                continue;
            }
            if let Some(parent) = line.parent.as_deref().filter(|p| !p.is_empty()) {
                *kids.entry(parent).or_default() += line.ms;
            }
        }
        kids
    }

    fn self_ms_of(line: &Line, kids: &HashMap<&str, u64>) -> u64 {
        let below = kids.get(line.id.as_str()).copied().unwrap_or(0);
        line.ms.saturating_sub(below)
    }

    pub fn p95(values: &mut [u64]) -> u64 {
        if values.is_empty() {
            return 0;
        }
        values.sort_unstable();
        let rank = (values.len() * 95).div_ceil(100).max(1);
        values[rank - 1]
    }

    pub fn samples<K: Ord>(
        &self,
        extract: impl Fn(&Line, u64) -> Option<(K, u64)>,
    ) -> Vec<(K, Vec<u64>)> {
        let kids = self.child_ms();
        let mut grouped: BTreeMap<K, Vec<u64>> = BTreeMap::new();
        for line in self.0 {
            let self_ms = Self::self_ms_of(line, &kids);
            if let Some((key, value)) = extract(line, self_ms) {
                grouped.entry(key).or_default().push(value);
            }
        }
        grouped.into_iter().collect()
    }

    pub fn tally<K: Ord>(&self, key: impl Fn(&Line) -> Option<K>) -> Vec<(K, Tally)> {
        let kids = self.child_ms();
        let mut sums: BTreeMap<K, Tally> = BTreeMap::new();
        for line in self.0 {
            let Some(key) = key(line) else { continue };
            let tally = sums.entry(key).or_default();
            tally.count += 1;
            tally.ms += Self::self_ms_of(line, &kids);
            tally.fails += u64::from(Self::failed(line));
            tally.tokens += line
                .fields
                .get("tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            tally.usd += line
                .fields
                .get("usd")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
        }
        sums.into_iter().collect()
    }

    fn of_sessions(&self, value: &str) -> HashMap<&str, &str> {
        self.0
            .iter()
            .filter(|line| line.name == "session")
            .map(|line| (Self::text_of(line, "session"), Self::text_of(line, value)))
            .filter(|(session, value)| !session.is_empty() && !value.is_empty())
            .collect()
    }

    fn kind_of(line: &Line, stages: &HashMap<&str, &str>) -> Option<String> {
        match line.name.as_str() {
            "stream" => {
                let session = Self::text_of(line, "session");
                let stage = stages
                    .get(session)
                    .copied()
                    .or_else(|| session.splitn(3, '-').nth(2))
                    .unwrap_or("-");
                Some(format!("session:{stage}"))
            }
            "reply" => Some("reply".to_string()),
            "agent" => Some(format!("agent:{}", Self::text_of(line, "agent_type"))),
            _ => None,
        }
    }

    pub fn by_lane_and_step(&self) -> Vec<((String, String), Tally)> {
        let by_session = self.of_sessions("lane");
        let by_sid: HashMap<&str, &str> = self
            .0
            .iter()
            .filter(|line| line.name == "stream")
            .filter_map(|line| {
                let lane = by_session.get(Self::text_of(line, "session"))?;
                Some((Self::text_of(line, "sid"), *lane))
            })
            .filter(|(sid, _)| !sid.is_empty())
            .collect();
        self.tally(|line| {
            if line.name == "stream" {
                return None;
            }
            let lane = Some(Self::text_of(line, "lane"))
                .filter(|lane| !lane.is_empty())
                .or_else(|| by_session.get(Self::text_of(line, "session")).copied())
                .or_else(|| by_sid.get(Self::text_of(line, "sid")).copied())
                .unwrap_or("-");
            Some((lane.to_string(), Self::step_of(line)))
        })
    }

    pub fn by_kind(&self) -> Vec<(String, Tally)> {
        let stages = self.of_sessions("stage");
        self.tally(|line| Self::kind_of(line, &stages))
    }

    pub fn token_samples(&self) -> Vec<(String, Vec<u64>)> {
        let stages = self.of_sessions("stage");
        self.samples(|line, _| {
            let kind = Self::kind_of(line, &stages)?;
            let tokens = line
                .fields
                .get("tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            Some((kind, tokens))
        })
    }
}
