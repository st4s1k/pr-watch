use prw_pr::picture::AskEvent;
use prw_types::clock;

use crate::card::Card;

pub(crate) struct Asks<'a> {
    card: &'a Card,
}

impl<'a> Asks<'a> {
    pub(crate) fn of(card: &'a Card) -> Self {
        Self { card }
    }

    pub(crate) fn last_events(&self) -> Vec<&'a AskEvent> {
        let mut last: Vec<&AskEvent> = Vec::new();
        for event in &self.card.pic.asks {
            last.retain(|one| !one.login.eq_ignore_ascii_case(&event.login));
            last.push(event);
        }
        last
    }

    fn on_head(&self, head: &str) -> bool {
        head == self.card.pic.head_str()
            || self
                .card
                .asking
                .same_heads
                .split_whitespace()
                .any(|same| same == head)
    }

    fn has_reviewed(&self, login: &str) -> bool {
        let pic = &self.card.pic;
        !login.ends_with("[bot]")
            && !login.eq_ignore_ascii_case(&pic.author)
            && pic.reviews.iter().any(|review| {
                !review.mine
                    && review.by.eq_ignore_ascii_case(login)
                    && review.is_given()
                    && review
                        .head
                        .as_ref()
                        .is_some_and(|head| self.on_head(head.as_str()))
            })
    }

    fn has_prior_review(&self) -> bool {
        let pic = &self.card.pic;
        pic.reviews.iter().any(|review| {
            !review.mine
                && !review.by.ends_with("[bot]")
                && !review.by.eq_ignore_ascii_case(&pic.author)
                && review.is_given()
        })
    }

    pub(crate) fn people(&self) -> Vec<String> {
        let mut people = self.card.pic.requested.clone();
        for event in self.last_events() {
            let listed = people
                .iter()
                .any(|one| one.eq_ignore_ascii_case(&event.login));
            if !event.removed && !listed && self.has_reviewed(&event.login) {
                people.push(event.login.clone());
            }
        }
        people
    }

    pub(crate) fn since(&self, people: &[String]) -> Option<i64> {
        let events = self.last_events();
        let times: Option<Vec<i64>> = people
            .iter()
            .map(|login| {
                events
                    .iter()
                    .find(|event| !event.removed && event.login.eq_ignore_ascii_case(login))
                    .and_then(|event| clock::parse(&event.at))
            })
            .collect();
        times?.into_iter().min()
    }

    pub(crate) fn say(&self) -> String {
        let people = self.people();
        let checks = &self.card.pic.checks;
        let running = checks.pending > 0 && checks.failing == 0;
        if people.is_empty() {
            let waits = if running { "waits for checks · " } else { "" };
            return format!("{waits}nobody asked yet");
        }
        let waits = if running {
            "waits for checks and approval"
        } else {
            "waits for approval"
        };
        let since = self.since(&people).map_or_else(String::new, |at| {
            format!(" since {}", clock::month_day_time(at))
        });
        let reviewed = match people.iter().filter(|one| self.has_reviewed(one)).count() {
            0 if self.has_prior_review() => "nobody has reviewed this push yet".to_string(),
            0 => "nobody has reviewed yet".to_string(),
            count => format!("{count} reviewed"),
        };
        format!("{waits} · {} asked{since} · {reviewed}", people.len())
    }
}
