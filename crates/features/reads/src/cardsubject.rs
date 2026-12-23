use prw_answers::myprs::{Card, MyPrs};
use prw_types::failure::{usage, Failure};
use prw_types::prkey::PrKey;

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

    pub fn cards<'v>(&self, my_prs: &'v MyPrs) -> Vec<&'v Card> {
        let band = &my_prs.band;
        match self {
            Self::Pr(pr) => {
                let key = pr.to_string();
                band.cards.iter().filter(|card| card.key == key).collect()
            }
            Self::Ticket(key) => {
                let subs: Vec<&str> = band
                    .groups
                    .iter()
                    .filter(|group| group.key == *key)
                    .flat_map(|group| &group.subs)
                    .map(|sub| sub.key.as_str())
                    .collect();
                band.cards
                    .iter()
                    .filter(|card| {
                        let ticket = card.ticket.as_deref().unwrap_or("");
                        ticket == key || subs.contains(&ticket)
                    })
                    .collect()
            }
        }
    }

    pub fn ticket(&self, cards: &[&Card]) -> Option<String> {
        match self {
            Self::Ticket(key) => Some(key.clone()),
            Self::Pr(_) => cards
                .first()
                .and_then(|card| card.ticket.as_deref())
                .filter(|ticket| !ticket.is_empty())
                .map(String::from),
        }
    }

    pub fn prs<'v>(&self, cards: &[&'v Card]) -> Vec<(PrKey, Option<&'v Card>)> {
        match self {
            Self::Pr(pr) => vec![(pr.clone(), cards.first().copied())],
            Self::Ticket(_) => cards
                .iter()
                .filter_map(|card| Some((card.key.parse().ok()?, Some(*card))))
                .collect(),
        }
    }
}
