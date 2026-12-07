use prw_types::failure::{usage, Failure};
use prw_types::prkey::PrKey;
use serde_json::Value;

use crate::jira::JiraRead;

pub enum Subject {
    Pr(PrKey),
    Ticket(String),
}

impl Subject {
    pub fn of(target: &str) -> Result<Self, Failure> {
        if let Ok(pr) = target.parse::<PrKey>() {
            return Ok(Self::Pr(pr));
        }
        JiraRead::key(target)
            .map(|key| Self::Ticket(key.to_string()))
            .map_err(|_| {
                usage(format!(
                    "{target} is neither a ticket key nor <repo>#<number>"
                ))
            })
    }

    pub fn cards<'v>(&self, my_prs: &'v Value) -> Vec<&'v Value> {
        let band = &my_prs["band"];
        let all = band["cards"].as_array().map_or(&[][..], Vec::as_slice);
        match self {
            Self::Pr(pr) => {
                let key = pr.to_string();
                all.iter().filter(|card| card["key"] == key).collect()
            }
            Self::Ticket(key) => {
                let subs: Vec<&str> = band["groups"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|group| group["key"] == key.as_str())
                    .flat_map(|group| group["subs"].as_array().into_iter().flatten())
                    .filter_map(|sub| sub["key"].as_str())
                    .collect();
                all.iter()
                    .filter(|card| {
                        let ticket = card["ticket"].as_str().unwrap_or("");
                        ticket == key || subs.contains(&ticket)
                    })
                    .collect()
            }
        }
    }

    pub fn ticket(&self, cards: &[&Value]) -> Option<String> {
        match self {
            Self::Ticket(key) => Some(key.clone()),
            Self::Pr(_) => cards
                .first()
                .and_then(|card| card["ticket"].as_str())
                .filter(|ticket| !ticket.is_empty())
                .map(String::from),
        }
    }

    pub fn prs<'v>(&self, cards: &[&'v Value]) -> Vec<(PrKey, Option<&'v Value>)> {
        match self {
            Self::Pr(pr) => vec![(pr.clone(), cards.first().copied())],
            Self::Ticket(_) => cards
                .iter()
                .filter_map(|card| Some((card["key"].as_str()?.parse().ok()?, Some(*card))))
                .collect(),
        }
    }
}
