//! The My PRs band's groups by ticket, for the native window: a story, a ticket with several PRs and "No ticket" fold at
//! a title line, a ticket with one PR is a plain card. The web page works the same out in
//! `dashboard/ui/ticketgroups/ticketgroups.js`; the window only draws what is here. A group lists its cards by key, so
//! a card is written once, in the band.
use serde_json::{json, Value};

use crate::mineentry::{list, text, truthy};

/// The key "No ticket" is kept and named by.
const NONE: &str = "none";

/// The words of a card whose owner is you, and of one that waits for someone else.
const YOU: &str = "You:";
const NOT_YOU: &str = "Nothing for you now:";

/// A group's owner line: who acts first, the words after it, and whether it is you.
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

/// One group while the cards are sorted into it.
struct Group<'a> {
    key: String,
    /// Every card of the group, in the band's order.
    all: Vec<&'a Value>,
    /// A story's subtasks that have PRs, in the order of their first card, each with its cards.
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

    /// Takes a card, under `sub` when it is a subtask's of this story.
    fn add(&mut self, card: &'a Value, sub: Option<&str>) {
        self.all.push(card);
        let Some(sub) = sub else { return };
        match self.subs.iter_mut().find(|(key, _)| key == sub) {
            Some((_, cards)) => cards.push(card),
            None => self.subs.push((sub.to_string(), vec![card])),
        }
    }

    /// The story's own cards: those no subtask holds.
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

    /// Whether the group has a title line. One PR of a ticket with no subtask is that PR's own card.
    fn folds(&self) -> bool {
        self.key == NONE || !self.subs.is_empty() || self.all.len() > 1
    }

    /// Whether a card of the group needs you.
    fn needs(&self) -> bool {
        self.all.iter().any(|card| truthy(&card["needs"]))
    }

    /// The first card's word: "2 findings", "Waits for Lena".
    fn word(&self) -> &'a str {
        self.all.first().map_or("", |card| text(&card["word"]))
    }

    /// Who acts first, then the words, and whether it is you: "You:" "2 findings", "Nothing for you now:" "Waits for
    /// Lena". A ticket whose session runs says its card's own line; an amber PR row says its word instead, unless
    /// the card asks you something (`ticketgroups.js` `owner`). The others say the first card's word.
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

    /// "2 PRs", with the merged ones when the ticket's card counts some: "2 open · 1 merged".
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

    fn json(&self, tickets: &Value, kept: &dyn Fn(&str) -> Option<bool>) -> Value {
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
            "fold": self.folds(), "open": kept(&self.key).unwrap_or(true),
            "cards": card_keys(&self.own()), "subs": subs,
        })
    }
}

/// "[API-7] Cancel an order", or the key when the ticket has no title.
fn headline(key: &str, title: &str) -> String {
    match title {
        "" => key.to_string(),
        title => format!("[{key}] {title}"),
    }
}

fn card_keys(cards: &[&Value]) -> Vec<Value> {
    cards.iter().map(|card| card["key"].clone()).collect()
}

/// The My PRs band's groups.
pub struct MineGroups;

impl MineGroups {
    /// The groups of the band's `cards` (`Row::json`, in the band's order), by the `tickets` of
    /// `GET /api/tickets/groups`: `[{key, title, url, count, owner, say, needs, fold, open, cards, subs: [{key,
    /// title, url, cards}]}]`, in the order of each group's first card and "No ticket" last. `kept` gives a group's kept fold by
    /// its key, none when it was never pressed (open). While Jira is signed out there are none: every card is plain.
    pub fn of(cards: &[Value], tickets: &Value, kept: &dyn Fn(&str) -> Option<bool>) -> Value {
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
            .map(|group| group.json(known, kept))
            .collect::<Vec<_>>())
    }

    /// Puts `ticketStop: {key, version}` on each card whose ticket's session can be stopped: Stop on the card ends it. The
    /// ticket is the card's own, else its story, whichever `tickets` (`GET /api/tickets/groups`) says can stop.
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

    /// Whether `groups` has a group of this key that folds: only those keep a fold.
    pub fn has(groups: &Value, key: &str) -> bool {
        list(groups)
            .iter()
            .any(|group| group["key"] == key && group["fold"] == true)
    }
}

#[cfg(test)]
#[path = "tests/minegroups.rs"]
mod tests;
