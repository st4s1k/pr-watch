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

    fn off(&self, people: &[String]) -> Vec<Value> {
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
                json!({"login": event.login, "at": at})
            })
            .collect()
    }

    pub(crate) fn json(&self) -> Value {
        let pic = &self.card.pic;
        let notes = &self.card.asking;
        let people = self.people();
        let asked = |login: &String| people.iter().any(|one| one.eq_ignore_ascii_case(login));
        let offer = notes
            .default
            .as_ref()
            .filter(|_| people.is_empty())
            .map(|group| {
                let count = self.others(&group.logins).len();
                json!({"group": group.name, "count": count, "own": group.own})
            });
        let groups: Vec<Value> = notes
            .groups
            .iter()
            .map(|(name, logins)| {
                let members = self.others(logins);
                let new: Vec<&String> = members.iter().filter(|login| !asked(login)).collect();
                json!({"name": name, "count": members.len(), "new": new})
            })
            .collect();
        json!({
            "people": people
                .iter()
                .map(|login| json!({"login": login, "approved": pic.approved_by(login)}))
                .collect::<Vec<_>>(),
            "askedLine": self.asked_line(),
            "off": self.off(&people),
            "default": offer,
            "groups": groups,
        })
    }
}

#[cfg(test)]
#[path = "tests/reviewers.rs"]
mod tests;
