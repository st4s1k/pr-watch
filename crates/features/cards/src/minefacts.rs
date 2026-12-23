use prw_answers::cardrun::ReviewedRun;
use prw_answers::cardsessions::ChainSession;
use prw_answers::did::DidPanel;
use prw_answers::mineparts::{FactLine, ReviewFact, ReviewFactPiece, ReviewFacts};
use prw_answers::reviewnote::BackgroundNote;

use crate::did::{Did, DidSource};
use crate::mineentry::{said_str, Entry};
use crate::minequeue::reviews_start_for;
use crate::minestate::Kind;
use crate::owncard::{OwnCard, OwnReview};
use crate::pageheader::PageHeader;
use crate::push_notes::CarriedReview;

const NO_REVIEW: &str = "The next private review reads what is on GitHub.";
const LOCAL_ONLY: &str = "A push of what the review read locally needs no new review.";

fn plain_piece(words: impl Into<String>) -> ReviewFactPiece {
    ReviewFactPiece {
        text: words.into(),
        b: false,
    }
}

fn bold_piece(words: &str) -> ReviewFactPiece {
    ReviewFactPiece {
        text: words.to_string(),
        b: true,
    }
}

fn plain_fact(words: impl Into<String>) -> ReviewFact {
    ReviewFact {
        pieces: vec![plain_piece(words)],
    }
}

fn at_for_done(mut fact: ReviewFact) -> ReviewFact {
    if let Some(first) = fact.pieces.first_mut() {
        if let Some(rest) = first.text.strip_prefix("reviewed at ") {
            first.text = format!("at {rest}");
        }
    }
    fact
}

pub(crate) struct Facts<'a> {
    pr: Entry<'a>,
    header: &'a PageHeader,
    now: i64,
}

impl<'a> Facts<'a> {
    pub(crate) fn of(pr: &'a OwnCard, header: &'a PageHeader, now: i64) -> Facts<'a> {
        Facts {
            pr: Entry(pr),
            header,
            now,
        }
    }

    pub(crate) fn running(&self) -> bool {
        self.pr.reviewing()
    }

    fn finished(&self) -> Option<&'a ReviewedRun> {
        (!self.running())
            .then_some(self.pr.0.run.reviewed.as_ref())
            .flatten()
    }

    pub(crate) fn did(&self, key: &str) -> Option<DidPanel> {
        let pass = self.finished().filter(|pass| !pass.steps.is_empty())?;
        Some(Did::of_typed(
            DidSource {
                key: key.to_string(),
                running: false,
                steps: &pass.steps,
                rows: &pass.did,
                head: &pass.head,
                started_at: &pass.started_at,
                ended_at: &pass.ended_at,
                result: None,
            },
            self.now,
        ))
    }

    pub(crate) fn typed(&self) -> ReviewFacts {
        ReviewFacts { mac: self.line() }
    }

    fn line(&self) -> FactLine {
        let head = self.head();
        let (facts, mut notes) = self.session(&head);
        if let Some(hint) = self.hint() {
            notes.push(hint);
        }
        let review = self.byline();
        if self.finished().is_some_and(|pass| !pass.steps.is_empty()) {
            let at = review.map(at_for_done);
            let after: Vec<ReviewFact> = at.into_iter().chain(facts).collect();
            FactLine {
                mode: "done".into(),
                facts: after,
            }
        } else {
            let all: Vec<ReviewFact> = review.into_iter().chain(facts).chain(notes).collect();
            let mode = if all.is_empty() { "none" } else { "line" };
            FactLine {
                mode: mode.into(),
                facts: all,
            }
        }
    }

    fn head(&self) -> String {
        if self.pr.current() {
            short_sha(
                self.pr
                    .review
                    .as_ref()
                    .and_then(|r| r.head.as_deref())
                    .unwrap_or(""),
            )
        } else {
            String::new()
        }
    }

    fn byline(&self) -> Option<ReviewFact> {
        let pr = &self.pr;
        let mut phrases: Vec<Vec<ReviewFactPiece>> = Vec::new();
        if self.running()
            && pr
                .note
                .background
                .as_ref()
                .is_some_and(|bg| bg.activity.asking)
        {
            phrases.push(vec![plain_piece("may be waiting for your answer")]);
        }
        if let Some(review) = pr.review.as_ref() {
            if pr.current() {
                phrases.extend(self.reviewed(review));
            } else {
                phrases.push(self.stale(review));
            }
        }
        let mut pieces: Vec<ReviewFactPiece> = Vec::new();
        for (at, phrase) in phrases.into_iter().enumerate() {
            if at > 0 {
                pieces.push(plain_piece(" · "));
            }
            pieces.extend(phrase);
        }
        (!pieces.is_empty()).then_some(ReviewFact { pieces })
    }

    fn reviewed(&self, review: &OwnReview) -> Vec<Vec<ReviewFactPiece>> {
        let all = &review.findings;
        let left = self.pr.found_findings().len();
        let local = all.iter().filter(|f| f.mark == "fixed locally").count();
        let plural = |n: usize| if n == 1 { "" } else { "s" };
        let is_findings = self
            .pr
            .mine_state
            .as_ref()
            .is_some_and(|s| s.kind == Kind::Findings);
        let found = match (all.len(), is_findings && left == all.len()) {
            (0, _) => ": nothing found".to_string(),
            (_, true) => String::new(),
            (n, false) => {
                let open = if left == n {
                    String::new()
                } else {
                    format!(", {left} open")
                };
                let fixed = if local > 0 {
                    format!(", {local} fixed locally")
                } else {
                    String::new()
                };
                format!(": {n} finding{}{open}{fixed}", plural(n))
            }
        };
        let head = short_sha(review.head.as_deref().unwrap_or(""));
        let mut phrases = vec![vec![plain_piece(format!("reviewed at {head}{found}"))]];
        if review.no_ticket {
            phrases.push(vec![plain_piece("no ticket")]);
        }
        if let Some(previous) = review.previous_head.as_deref().filter(|s| !s.is_empty()) {
            let fresh = all
                .iter()
                .filter(|f| f.since.as_deref() == Some("new"))
                .count();
            let fixed = review.fixed.len();
            let recheck = if review.recheck { "recheck " } else { "" };
            let since = short_sha(previous);
            phrases.push(vec![plain_piece(format!(
                "{recheck}since {since}: {fixed} fixed, {fresh} new"
            ))]);
        }
        if let Some(carried) = &review.carried {
            phrases.push(vec![plain_piece(Self::carried(carried))]);
        }
        phrases
    }

    fn carried(carried: &CarriedReview) -> String {
        if carried.local {
            return "reviewed before the push".to_string();
        }
        let base = carried
            .base
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("main");
        let from = short_sha(carried.from.as_deref().unwrap_or(""));
        let main = short_sha(carried.main.as_deref().unwrap_or(""));
        format!("carried over from {from} after a rebase on {base} {main}")
    }

    fn stale(&self, review: &OwnReview) -> Vec<ReviewFactPiece> {
        let pr = &self.pr;
        let head = short_sha(review.head.as_deref().unwrap_or(""));
        let changed = pr.changed_since.as_deref().filter(|s| !s.is_empty());
        let what = if let Some(changed) = changed {
            format!("{changed} since the review of {head}")
        } else if pr.edited {
            format!("title or description edited since the review of {head}")
        } else {
            format!("pushed since the review of {head}")
        };
        let mut pieces = vec![plain_piece(what)];
        let unreviewed = pr
            .mine_state
            .as_ref()
            .is_some_and(|s| s.kind == Kind::Unreviewed);
        if unreviewed {
            let again = pr.edited || changed.is_some();
            let target = if again {
                "it again".to_string()
            } else {
                short_sha(&pr.head)
            };
            pieces.push(plain_piece(": "));
            pieces.push(bold_piece("Review now"));
            pieces.push(plain_piece(format!(" reviews {target}")));
        }
        pieces
    }

    fn hint(&self) -> Option<ReviewFact> {
        let pr = &self.pr;
        let review = pr.review.as_ref().filter(|_| pr.current())?;
        let left = pr.found_findings();
        let local = review.findings.iter().any(|f| f.mark == "fixed locally");
        if left.is_empty() && !local {
            return None;
        }
        let pieces = if left.is_empty() {
            vec![plain_piece(LOCAL_ONLY)]
        } else {
            let on_github = left
                .iter()
                .all(|f| f.area.as_deref().is_some_and(|w| !w.is_empty()));
            self.next(if on_github {
                "an edit of the PR"
            } else {
                "a push"
            })
        };
        Some(ReviewFact { pieces })
    }

    fn next(&self, what: &str) -> Vec<ReviewFactPiece> {
        let (header, pr) = (self.header, &self.pr);
        let auto = &header.auto_review;
        let too_big = auto
            .max_lines
            .is_some_and(|limit| u64::from(pr.lines) > limit);
        let busy = auto
            .max_per_day
            .is_some_and(|limit| u64::from(auto.today) >= limit);
        if !reviews_start_for(pr, header) || too_big || busy {
            return vec![plain_piece(NO_REVIEW)];
        }
        if pr.auto_review.as_ref().is_some_and(|auto| !auto.on) {
            vec![
                plain_piece(format!("After {what}, ")),
                bold_piece("Review now"),
                plain_piece(" starts the next private review."),
            ]
        } else {
            vec![plain_piece(format!(
                "The next private review starts after {what}."
            ))]
        }
    }

    fn session(&self, head: &str) -> (Vec<ReviewFact>, Vec<ReviewFact>) {
        if let Some(background) = &self.pr.note.background {
            return (self.open_session(background), Vec::new());
        }
        let Some(past) = &self.pr.sessions.past else {
            return (Vec::new(), Vec::new());
        };
        let past_head = match past.head.as_deref().filter(|h| !h.is_empty()) {
            Some(h) if !h.chars().take(7).eq(head.chars()) => format!("review of {h} · "),
            _ => String::new(),
        };
        let mut facts = vec![plain_fact(format!(
            "{past_head}{}",
            said_str(past.at.as_deref(), self.now)
        ))];
        facts.extend(provider_facts(
            self.header.providers.both,
            &past.cli_name,
            &past.sessions,
        ));
        if let Some(ended) = past
            .ended
            .as_deref()
            .filter(|e| !e.is_empty() && !past.open)
        {
            facts.push(plain_fact(ended));
        }
        let notes = match past.why.as_deref().filter(|w| !w.is_empty()) {
            Some(why) => vec![plain_fact(format!("Nothing to reopen: {why}"))],
            None => Vec::new(),
        };
        (facts, notes)
    }

    fn open_session(&self, background: &BackgroundNote) -> Vec<ReviewFact> {
        let mut facts = Vec::new();
        if let Some(model) = background.model.as_deref().filter(|m| !m.is_empty()) {
            facts.push(plain_fact(model));
        }
        if let Some(provider) = &self.pr.sessions.provider {
            facts.extend(provider_facts(
                self.header.providers.both,
                &provider.cli_name,
                &provider.sessions,
            ));
        }
        if background.activity.asking {
            facts.push(plain_fact("open the terminal to answer"));
        }
        facts
    }
}

fn provider_facts(both: bool, cli_name: &str, chain: &[ChainSession]) -> Vec<ReviewFact> {
    if !both {
        return Vec::new();
    }
    if chain.len() > 1 {
        chain
            .iter()
            .map(|one| one.cli_name.as_str())
            .filter(|name| !name.is_empty())
            .map(plain_fact)
            .collect()
    } else if !cli_name.is_empty() {
        vec![plain_fact(cli_name)]
    } else {
        Vec::new()
    }
}

fn short_sha(sha: &str) -> String {
    sha.chars().take(7).collect()
}
