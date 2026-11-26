use serde_json::{json, Value};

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
    all: Vec<&'a Value>,
    subs: Vec<(String, Vec<&'a Value>)>,
}

impl<'a> Group<'a> {
    fn new(key: &str) -> Self {
        Group {
            key: key.to_string(),
            all: Vec::new(),
            subs: Vec::new(),
        }
    }

    fn add(&mut self, card: &'a Value, sub: Option<&str>) {
        self.all.push(card);
        let Some(sub) = sub else { return };
        match self.subs.iter_mut().find(|(key, _)| key == sub) {
            Some((_, cards)) => cards.push(card),
            None => self.subs.push((sub.to_string(), vec![card])),
        }
    }

    fn own(&self) -> Vec<&'a Value> {
        let held = |card: &&Value| {
            let mut subbed = self.subs.iter().flat_map(|(_, cards)| cards);
            subbed.any(|one| one["key"] == card["key"])
        };
        self.all
            .iter()
            .copied()
            .filter(|card| !held(card))
            .collect()
    }

    fn folds(&self) -> bool {
        self.key == NONE || !self.subs.is_empty() || self.all.len() > 1
    }

    fn needs(&self) -> bool {
        self.all.iter().any(|card| truthy(&card["needs"]))
    }

    fn word(&self) -> &'a str {
        self.all.first().map_or("", |card| text(&card["word"]))
    }

    fn line(&self, ticket: &Value) -> Line {
        let card = &ticket["card"];
        let asks = text(&card["tone"]) == "you";
        let amber = self.all.iter().find(|one| text(&one["colour"]) == "amber");
        match amber {
            _ if truthy(&ticket["running"]) && truthy(card) && (asks || amber.is_none()) => {
                Line::new(text(&card["owner"]), text(&card["say"]), asks)
            }
            Some(one) if truthy(&ticket["running"]) && truthy(card) => {
                let word = text(&one["word"]);
                match truthy(&one["needs"]) {
                    true => Line::new(YOU, word, true),
                    false => Line::new(NOT_YOU, &format!("{word}."), false),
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

    fn json(&self, tickets: &Value) -> Value {
        let ticket = &tickets[&self.key];
        let title = match self.key.as_str() {
            NONE => "No ticket".to_string(),
            key => headline(key, text(&ticket["title"])),
        };
        let titled = self.folds() && self.key != NONE;
        let line = if titled {
            self.line(ticket)
        } else {
            Line::new("", "", false)
        };
        let subs: Vec<Value> = self
            .subs
            .iter()
            .map(|(key, cards)| {
                let one = &tickets[key];
                json!({"key": key, "title": text(&one["title"]), "url": text(&one["url"]), "cards": card_keys(cards)})
            })
            .collect();
        json!({
            "key": self.key, "title": title, "url": text(&ticket["url"]),
            "count": self.count(ticket), "owner": line.owner, "say": line.say, "needs": line.needs,
            "fold": self.folds(),
            "cards": card_keys(&self.own()), "subs": subs,
        })
    }
}

fn headline(key: &str, title: &str) -> String {
    match title {
        "" => key.to_string(),
        title => format!("[{key}] {title}"),
    }
}

fn card_keys(cards: &[&Value]) -> Vec<Value> {
    cards.iter().map(|card| card["key"].clone()).collect()
}

pub struct MineGroups;

impl MineGroups {
    pub fn of(cards: &[Value], tickets: &Value) -> Value {
        if tickets["login"] != true {
            return json!([]);
        }
        let known = &tickets["tickets"];
        let mut groups: Vec<Group> = Vec::new();
        let mut none = Group::new(NONE);
        for card in cards {
            let ticket = text(&card["ticket"]);
            if ticket.is_empty() {
                none.add(card, None);
                continue;
            }
            let story = Some(text(&known[ticket]["story"])).filter(|story| !story.is_empty());
            let story = story.unwrap_or(ticket);
            let at = groups.iter().position(|group| group.key == story);
            let group = match at {
                Some(at) => &mut groups[at],
                None => {
                    groups.push(Group::new(story));
                    groups.last_mut().expect("just pushed")
                }
            };
            group.add(card, (ticket != story).then_some(ticket));
        }
        if !none.all.is_empty() {
            groups.push(none);
        }
        json!(groups
            .iter()
            .map(|group| group.json(known))
            .collect::<Vec<_>>())
    }

    pub fn stops(band: &mut Value, tickets: &Value) {
        let known = &tickets["tickets"];
        for card in band["cards"].as_array_mut().into_iter().flatten() {
            let ticket = text(&card["ticket"]).to_string();
            let story = text(&known[ticket.as_str()]["story"]).to_string();
            let stoppable = |key: &str| !key.is_empty() && truthy(&known[key]["card"]["stop"]);
            let Some(key) = [ticket, story].into_iter().find(|key| stoppable(key)) else {
                continue;
            };
            card["ticketStop"] =
                json!({"key": key, "version": text(&known[key.as_str()]["version"])});
        }
    }
}

#[cfg(test)]
#[path = "tests/minegroups.rs"]
mod tests;
