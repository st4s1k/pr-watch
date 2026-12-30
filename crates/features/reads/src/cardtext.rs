use prw_answers::myprs::{Card, MyPrs};
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;

use crate::cardparts::CardParts;
use crate::cardsubject::Subject;
use crate::cardview::CardView;
use crate::cardwaits::CardWaits;

const LATELY: usize = 5;
const NO_CARD: &str = "PR Watch keeps no My PRs card for it\n";
const NO_SESSION: &str = "  No session on this card yet";

pub struct CardText<'a> {
    parts: &'a dyn CardParts,
}

impl<'a> CardText<'a> {
    pub fn of(parts: &'a dyn CardParts) -> Self {
        Self { parts }
    }

    fn section(title: &str, body: Result<String, Failure>) -> String {
        let body = match body {
            Ok(body) => body.trim_end().to_string(),
            Err(why) => format!("not read: {}", why.line),
        };
        format!("\n{title}\n{body}\n")
    }

    fn names(said: &str, pr: &PrKey) -> bool {
        let said = said.strip_prefix("pr ").unwrap_or(said);
        [
            format!("{pr}: "),
            format!("{} PR {}: ", pr.repo(), pr.number()),
        ]
        .iter()
        .any(|start| said.starts_with(start.as_str()))
    }

    fn lately(pr: &PrKey, actions: &[String]) -> String {
        let ours: Vec<&String> = actions
            .iter()
            .filter(|line| {
                line.split_once(' ')
                    .is_some_and(|(_, said)| Self::names(said, pr))
            })
            .collect();
        let newest = &ours[ours.len().saturating_sub(LATELY)..];
        if newest.is_empty() {
            return "lately: nothing today\n".to_string();
        }
        let lines: String = newest.iter().fold(String::new(), |mut out, line| {
            out.push_str("  ");
            out.push_str(line);
            out.push('\n');
            out
        });
        format!("lately:\n{lines}")
    }

    fn view(band: &Result<MyPrs, Failure>, card: Option<&Card>) -> String {
        match (band, card) {
            (Err(why), _) => format!("PR Watch: not read: {}\n", why.line),
            (Ok(_), Some(card)) => CardView(card).text(),
            (Ok(_), None) => NO_CARD.to_string(),
        }
    }

    pub fn text(&self, target: &str, now: i64) -> Result<String, Failure> {
        let subject = Subject::of(target)?;
        let band = self.parts.my_prs();
        let cards = band
            .as_ref()
            .map_or_else(|_| Vec::new(), |band| subject.cards(band));
        let ticket = subject.ticket(&cards);
        let prs = subject.prs(&cards);
        let mut out = format!(
            "Card {target}, read {}. `ticket-workflow read card {target}` reads it again.\n",
            clock::stamp(now)
        );
        if let Some(ticket) = &ticket {
            out.push_str(&Self::section(
                &format!("Jira {ticket}"),
                self.parts.ticket(ticket),
            ));
        }
        let actions = self.parts.actions();
        let queue = (!prs.is_empty()).then(|| self.parts.queue());
        for (pr, card) in &prs {
            let facts = self.parts.pr(pr);
            out.push_str(&Self::section(&format!("PR {pr}"), facts));
            out.push('\n');
            out.push_str(&Self::view(&band, *card));
            if let Some(queue) = &queue {
                out.push_str(&CardWaits(queue).text(pr));
            }
            out.push_str(&Self::lately(pr, &actions));
        }
        if let (Err(why), true) = (&band, prs.is_empty()) {
            out.push_str("\nPR Watch: not read: ");
            out.push_str(&why.line);
            out.push('\n');
        }
        let keys: Vec<String> = prs.iter().map(|(pr, _)| pr.to_string()).collect();
        let sessions = self
            .parts
            .sessions(&Self::tickets(&cards, ticket), &keys)
            .map(|lines| Self::sessions(&lines));
        out.push_str(&Self::section("Sessions", sessions));
        Ok(out)
    }

    fn tickets(cards: &[&Card], ticket: Option<String>) -> Vec<String> {
        let mut tickets: Vec<String> = Vec::new();
        for one in cards
            .iter()
            .filter_map(|card| card.ticket.clone())
            .chain(ticket)
        {
            if !tickets.contains(&one) {
                tickets.push(one);
            }
        }
        tickets
    }

    fn sessions(lines: &[String]) -> String {
        if lines.is_empty() {
            return NO_SESSION.to_string();
        }
        lines
            .iter()
            .map(|line| format!("  {line}"))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[cfg(test)]
#[path = "tests/cardtext.rs"]
mod tests;
