use prw_types::statedir::StateDir;
use prw_types::TicketKey;

const STATUSES: [&str; 3] = ["planned", "test written", "done"];
const HAND: &str = "By hand:";
const OWNERS: [(&str, By); 3] = [
    ("- Agent:", By::Agent),
    ("- You:", By::You),
    (HAND, By::You),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    Agent,
    You,
}

impl By {
    pub fn name(self) -> &'static str {
        match self {
            Self::Agent => "agent",
            Self::You => "you",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        [Self::Agent, Self::You]
            .into_iter()
            .find(|by| by.name() == name)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Agent => "Agent",
            Self::You => "You",
        }
    }

    pub fn other(self) -> Self {
        match self {
            Self::Agent => Self::You,
            Self::You => Self::Agent,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlanStep {
    pub by: By,
    pub words: String,
}

impl PlanStep {
    fn of(line: &str) -> Option<Self> {
        OWNERS.iter().find_map(|(mark, by)| {
            let words = line.strip_prefix(mark)?.trim();
            (!words.is_empty()).then(|| Self {
                by: *by,
                words: words.into(),
            })
        })
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct Criterion {
    pub text: String,
    pub test: Option<String>,
    pub status: String,
}

#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    pub repo: Option<String>,
    pub why: Option<String>,
    pub needs: Option<String>,
    pub untested: Option<String>,
    pub not_by_ci: Option<String>,
    pub steps: Vec<PlanStep>,
    pub listed: bool,
    pub also: Vec<(String, String)>,
    pub first: Option<String>,
    pub criteria: Vec<Criterion>,
}

fn item(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix("- [")?;
    let (status, text) = rest.split_once("] ")?;
    (STATUSES.contains(&status) && !text.trim().is_empty()).then_some((status, text.trim()))
}

fn once(slot: &mut Option<String>, value: &str) {
    if slot.is_none() && !value.trim().is_empty() {
        *slot = Some(value.trim().to_string());
    }
}

pub fn parse(text: &str) -> Plan {
    let mut plan = Plan::default();
    let mut last = false;
    for line in text.lines().map(str::trim_end) {
        if let Some((status, words)) = item(line) {
            plan.criteria.push(Criterion {
                text: words.into(),
                test: None,
                status: status.into(),
            });
            last = true;
            continue;
        }
        if let (true, Some(test)) = (last, line.trim_start().strip_prefix("Test: ")) {
            if line.starts_with(char::is_whitespace) {
                if let Some(one) = plan.criteria.last_mut() {
                    one.test = Some(test.trim().to_string());
                }
                last = false;
                continue;
            }
        }
        last = false;
        if let Some(step) = PlanStep::of(line) {
            plan.listed |= !line.starts_with(HAND);
            plan.steps.push(step);
            continue;
        }
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        match name {
            "Repo" => once(&mut plan.repo, value),
            "Why this repo" => once(&mut plan.why, value),
            "Also needs" => once(&mut plan.needs, value),
            "Tests not run here" => once(&mut plan.untested, value),
            "Not run by CI" => once(&mut plan.not_by_ci, value),
            "Merges first" => once(&mut plan.first, value),
            "Also in" => {
                if let Some((repo, change)) = value.split_once(':') {
                    if !repo.trim().is_empty() && !change.trim().is_empty() {
                        plan.also.push((repo.trim().into(), change.trim().into()));
                    }
                }
            }
            _ => {}
        }
    }
    plan
}

impl Plan {
    pub fn of(state_dir: &StateDir, key: &str) -> Self {
        TicketKey::parse_unit(key)
            .ok()
            .and_then(|(ticket, _)| {
                std::fs::read_to_string(state_dir.ticket_work(&ticket).join("plan.md")).ok()
            })
            .map(|text| parse(&text))
            .unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "tests/plan.rs"]
mod tests;
