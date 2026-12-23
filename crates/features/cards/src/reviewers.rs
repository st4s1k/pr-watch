use prw_answers::mineparts::{GroupChoice, Offer, Person, Reviewers, TakenOff};
use prw_types::clock;
use serde_json::{json, Value};

use crate::asks::Asks;
use crate::card::Card;

pub(crate) struct ReviewersRow<'a> {
    card: &'a Card,
    now: i64,
}

impl<'a> ReviewersRow<'a> {
    pub(crate) fn of(card: &'a Card, now: i64) -> Self {
        Self { card, now }
    }

    fn when(&self, at: i64) -> String {
        clock::when(at, self.now)
    }

    fn others(&self, logins: &[String]) -> Vec<String> {
        let author = &self.card.pic.author;
        logins
            .iter()
            .filter(|login| !login.eq_ignore_ascii_case(author))
            .cloned()
            .collect()
    }

    fn people(&self) -> Vec<String> {
        let pic = &self.card.pic;
        let mut people = Asks::of(self.card).people();
        for review in &pic.reviews {
            let listed = people
                .iter()
                .any(|one| one.eq_ignore_ascii_case(&review.by));
            if !listed && !review.mine && pic.approved_by(&review.by) {
                people.push(review.by.clone());
            }
        }
        people
    }

    fn asked_line(&self) -> String {
        let notes = &self.card.asking;
        let Some(members) = notes.groups.get(&notes.asked) else {
            return String::new();
        };
        let asks = Asks::of(self.card);
        let standing: Vec<String> = asks
            .people()
            .into_iter()
            .filter(|one| {
                members
                    .iter()
                    .any(|member| member.eq_ignore_ascii_case(one))
            })
            .collect();
        if standing.is_empty() {
            return String::new();
        }
        match asks.since(&standing) {
            Some(at) => format!("{} asked {}", notes.asked, self.when(at)),
            None => format!("{} asked", notes.asked),
        }
    }

    fn off(&self, people: &[String]) -> Vec<TakenOff> {
        let events = Asks::of(self.card).last_events().into_iter();
        events
            .filter(|event| {
                event.removed
                    && !people
                        .iter()
                        .any(|one| one.eq_ignore_ascii_case(&event.login))
            })
            .map(|event| {
                let at = clock::parse(&event.at).map_or_else(String::new, |at| self.when(at));
                TakenOff {
                    login: event.login.clone(),
                    at,
                }
            })
            .collect()
    }

    pub(crate) fn typed(&self) -> Reviewers {
        let pic = &self.card.pic;
        let notes = &self.card.asking;
        let people = self.people();
        let asked = |login: &String| people.iter().any(|one| one.eq_ignore_ascii_case(login));
        let offer = notes
            .default
            .as_ref()
            .filter(|_| people.is_empty())
            .map(|group| Offer {
                group: group.name.clone(),
                count: self.others(&group.logins).len(),
                own: group.own,
            });
        let groups: Vec<GroupChoice> = notes
            .groups
            .iter()
            .map(|(name, logins)| {
                let members = self.others(logins);
                let new: Vec<String> = members
                    .iter()
                    .filter(|login| !asked(login))
                    .cloned()
                    .collect();
                GroupChoice {
                    name: name.clone(),
                    count: members.len(),
                    new,
                }
            })
            .collect();
        Reviewers {
            people: people
                .iter()
                .map(|login| Person {
                    login: login.clone(),
                    approved: pic.approved_by(login),
                })
                .collect(),
            asked_line: self.asked_line(),
            off: self.off(&people),
            default: offer,
            groups,
        }
    }

    pub(crate) fn to_json(reviewers: &Reviewers) -> Value {
        json!({
            "people": reviewers.people.iter().map(|p| json!({"login": p.login, "approved": p.approved})).collect::<Vec<_>>(),
            "askedLine": reviewers.asked_line,
            "off": reviewers.off.iter().map(|o| json!({"login": o.login, "at": o.at})).collect::<Vec<_>>(),
            "default": reviewers.default.as_ref().map(|d| json!({"group": d.group, "count": d.count, "own": d.own})),
            "groups": reviewers.groups.iter().map(|g| json!({"name": g.name, "count": g.count, "new": g.new})).collect::<Vec<_>>(),
        })
    }

    #[cfg(test)]
    pub(crate) fn json(&self) -> Value {
        Self::to_json(&self.typed())
    }
}

#[cfg(test)]
#[path = "tests/reviewers.rs"]
mod tests;
