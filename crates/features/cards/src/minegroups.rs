use prw_answers::myprs::{Card, CardColour, Group as GroupAnswer, Sub, TicketStop};
use prw_types::StateVersion;
use serde_json::Value;

use crate::mineentry::{text, truthy};

const NONE: &str = "none";

const YOU: &str = "You:";
const NOT_YOU: &str = "Nothing for you now:";

struct Line {
    owner: String,
    say: String,
    needs: bool,
}

impl Line {
    fn new(owner: &str, say: &str, needs: bool) -> Self {
        Line {
            owner: owner.to_string(),
            say: say.to_string(),
            needs,
        }
    }
}

struct Group<'a> {
    key: String,
    all: Vec<&'a Card>,
    subs: Vec<(String, Vec<&'a Card>)>,
}

impl<'a> Group<'a> {
    fn new(key: &str) -> Self {
        Group {
            key: key.to_string(),
            all: Vec::new(),
            subs: Vec::new(),
        }
    }

    fn add(&mut self, card: &'a Card, sub: Option<&str>) {
        self.all.push(card);
        let Some(sub) = sub else { return };
        match self.subs.iter_mut().find(|(key, _)| key == sub) {
            Some((_, cards)) => cards.push(card),
            None => self.subs.push((sub.to_string(), vec![card])),
        }
    }

    fn own(&self) -> Vec<&'a Card> {
        let held = |card: &&Card| {
            let mut subbed = self.subs.iter().flat_map(|(_, cards)| cards);
            subbed.any(|one| one.key == card.key)
        };
        self.all
            .iter()
            .copied()
            .filter(|card| !held(card))
            .collect()
    }

    fn folds(&self) -> bool {
        self.key != NONE
    }

    fn needs(&self) -> bool {
        self.all.iter().any(|card| card.needs.unwrap_or(false))
    }

    fn word(&self) -> &'a str {
        self.all.first().map_or("", |card| card.word.as_str())
    }

    fn line(&self, ticket: &Value) -> Line {
        let card = &ticket["card"];
        let asks = text(&card["tone"]) == "you";
        let amber = self.all.iter().find(|one| one.colour == CardColour::Amber);
        match amber {
            _ if truthy(&ticket["running"]) && truthy(card) && (asks || amber.is_none()) => {
                Line::new(text(&card["owner"]), text(&card["say"]), asks)
            }
            Some(one) if truthy(&ticket["running"]) && truthy(card) => {
                let word = one.word.as_str();
                if one.needs.unwrap_or(false) {
                    Line::new(YOU, word, true)
                } else {
                    Line::new(NOT_YOU, &format!("{word}."), false)
                }
            }
            _ => Line::new(
                if self.needs() { YOU } else { NOT_YOU },
                self.word(),
                self.needs(),
            ),
        }
    }

    fn count(&self, ticket: &Value) -> String {
        let (open, merged) = (
            self.all.len(),
            ticket["card"]["merged"].as_u64().unwrap_or(0),
        );
        let noun = if open == 1 { "PR" } else { "PRs" };
        match merged {
            0 => format!("{open} {noun}"),
            merged => format!("{open} open · {merged} merged"),
        }
    }

    fn typed(&self, tickets: &Value) -> GroupAnswer {
        let ticket = &tickets[&self.key];
        let title = match self.key.as_str() {
            NONE => "No ticket".to_string(),
            key => headline(key, text(&ticket["title"]), text(&ticket["url"])),
        };
        let titled = self.folds() && self.key != NONE;
        let line = if titled {
            self.line(ticket)
        } else {
            Line::new("", "", false)
        };
        let subs: Vec<Sub> = self
            .subs
            .iter()
            .map(|(key, cards)| {
                let one = &tickets[key];
                Sub {
                    key: key.clone(),
                    title: text(&one["title"]).to_string(),
                    url: text(&one["url"]).to_string(),
                    cards: card_keys(cards),
                }
            })
            .collect();
        GroupAnswer {
            key: self.key.clone(),
            title,
            url: text(&ticket["url"]).to_string(),
            count: self.count(ticket),
            owner: line.owner,
            say: line.say,
            needs: line.needs,
            fold: self.folds(),
            cards: card_keys(&self.own()),
            subs,
        }
    }
}

fn headline(key: &str, title: &str, url: &str) -> String {
    match (title, url) {
        ("", _) => key.to_string(),
        (title, "") => format!("[{key}] {title}"),
        (title, _) => title.to_string(),
    }
}

fn card_keys(cards: &[&Card]) -> Vec<String> {
    cards.iter().map(|card| card.key.clone()).collect()
}

pub struct MineGroups;

impl MineGroups {
    pub fn of(cards: &[Card], tickets: &Value) -> Vec<GroupAnswer> {
        if tickets["login"] != true {
            return Vec::new();
        }
        let known = &tickets["tickets"];
        let mut groups: Vec<Group> = Vec::new();
        let mut none = Group::new(NONE);
        for card in cards {
            let ticket = card.ticket.as_deref().unwrap_or("");
            if ticket.is_empty() {
                none.add(card, None);
                continue;
            }
            let story = Some(text(&known[ticket]["story"])).filter(|story| !story.is_empty());
            let story = story.unwrap_or(ticket);
            let at = if let Some(at) = groups.iter().position(|group| group.key == story) {
                at
            } else {
                groups.push(Group::new(story));
                groups.len() - 1
            };
            groups[at].add(card, (ticket != story).then_some(ticket));
        }
        if !none.all.is_empty() {
            groups.push(none);
        }
        groups.iter().map(|group| group.typed(known)).collect()
    }

    pub fn stops(cards: &mut [Card], tickets: &Value) {
        let known = &tickets["tickets"];
        for card in cards.iter_mut() {
            let ticket = card.ticket.clone().unwrap_or_default();
            let story = text(&known[ticket.as_str()]["story"]).to_string();
            let stoppable = |key: &str| !key.is_empty() && truthy(&known[key]["card"]["stop"]);
            let Some(key) = [ticket, story].into_iter().find(|key| stoppable(key)) else {
                continue;
            };
            let version = &known[key.as_str()]["version"];
            let version = version
                .as_i64()
                .or_else(|| version.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
                .map(StateVersion::new);
            card.ticket_stop = Some(TicketStop { key, version });
        }
    }
}

#[cfg(test)]
#[path = "tests/minegroups.rs"]
mod tests;
