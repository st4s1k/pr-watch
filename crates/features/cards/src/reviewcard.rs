use prw_answers::cardrun::ReviewedRun;
use prw_answers::cardsessions::ChainSession;
use prw_answers::did::{DidPanel, DidResult};
use prw_answers::myprs::Run;
use prw_answers::reviewnote::{BackgroundNote, QueuedNote};
use prw_answers::reviews::{
    Approve, CardPill, CardRun, CardTone, MorePill, QueuedLine, ReviewCard as ReviewCardAnswer,
    ReviewStage, Said, StageAt,
};
use prw_pr::pr::Pr;
use prw_types::capital::capital;
use prw_types::clock;

use crate::did::{Did, DidSource};
use crate::minequeue::{hours_start, queued_review_starts_typed};
use crate::pageheader::PageHeader;
use crate::reviewgo::ReviewGo;
use crate::reviewrun::ReviewRun;
use crate::section::Section;
use crate::tag::Tag;
use crate::teammate::{CiState, FailingCheck, RepoState, ReviewDecision, TeammateCard};

const SHOWN: usize = 3;
const MODEL_TIP: &str = "The model it runs with: Settings › AI provider › Model per kind";
const NOTHING: &str = "Open terminal starts a closed review session again only while the CLI still has it and its folder can be made again";
pub(crate) const COMMENTS_WHY: &str = ": the review holds the merge while it runs (its lock), then leaves only comments: never an approval or a change request";

struct Outcome {
    tone: CardTone,
    words: String,
}

impl Outcome {
    fn found(open: u32) -> Outcome {
        match open {
            0 => Outcome {
                tone: CardTone::Green,
                words: "Nothing found".to_string(),
            },
            1 => Outcome {
                tone: CardTone::Amber,
                words: "1 finding".to_string(),
            },
            many => Outcome {
                tone: CardTone::Amber,
                words: format!("{many} findings"),
            },
        }
    }
}

struct Stage;

impl Stage {
    fn active(at: StageAt, verdict: &str, tone: CardTone) -> ReviewStage {
        ReviewStage {
            at,
            verdict: verdict.to_string(),
            tone,
            live: false,
            done: false,
        }
    }

    fn live() -> ReviewStage {
        ReviewStage {
            at: StageAt::Review,
            verdict: "Approved".to_string(),
            tone: CardTone::Blue,
            live: true,
            done: false,
        }
    }

    fn done() -> ReviewStage {
        ReviewStage {
            at: StageAt::Verdict,
            verdict: "Approved".to_string(),
            tone: CardTone::Green,
            live: false,
            done: true,
        }
    }
}

fn item(words: impl Into<String>, tone: CardTone, tip: impl Into<String>) -> Said {
    Said {
        words: words.into(),
        tone,
        tip: tip.into(),
    }
}

fn pill(words: &str, tone: CardTone, url: Option<String>, tip: &str) -> CardPill {
    CardPill {
        words: words.to_string(),
        tone,
        url,
        tip: tip.to_string(),
        busy: false,
        folded: false,
    }
}

fn said_at(at: Option<&str>, now: i64) -> String {
    at.and_then(clock::parse)
        .map_or_else(String::new, |secs| clock::when(secs, now))
}

#[derive(Clone, Copy)]
pub(crate) struct Runs {
    pub(crate) live: bool,
    pub(crate) shown: bool,
}

pub(crate) struct ReviewCard<'a> {
    pr: &'a TeammateCard,
    header: &'a PageHeader,
    repos: &'a [RepoState],
    band: Section,
    runs: Runs,
    now: i64,
}

impl<'a> ReviewCard<'a> {
    pub(crate) fn of(
        pr: &'a TeammateCard,
        header: &'a PageHeader,
        repos: &'a [RepoState],
        band: Section,
        runs: Runs,
        now: i64,
    ) -> Option<ReviewCardAnswer> {
        if band == Section::Draft {
            return None;
        }
        let card = ReviewCard {
            pr,
            header,
            repos,
            band,
            runs,
            now,
        };
        let go = card.go();
        if band == Section::NotReviewed && pr.state == Pr::Held {
            return Some(ReviewCardAnswer {
                go: go.go(),
                stamp: go.stamp(),
                auto_review: pr.auto_review.clone(),
                merge_after: pr.merge_after.clone(),
                stage: Stage::active(StageAt::Queued, "Approved", CardTone::Amber),
                ..ReviewCardAnswer::default()
            });
        }
        let (pills, more) = card.pills();
        let queued = go.queued();
        let stage = card.stage(queued.as_ref());
        Some(ReviewCardAnswer {
            pills,
            more,
            notes: card.notes(),
            line: card.line(),
            session: card.session(),
            gone: card.gone(),
            approve: card.approve(),
            run: card.run(),
            did: card.did(),
            go: go.go(),
            resume: go.resume(),
            queued,
            quiet: go.quiet(),
            stops: pr.stops.clone(),
            stamp: go.stamp(),
            auto_review: pr.auto_review.clone(),
            merge_after: pr.merge_after.clone(),
            stage,
            slack_threads: Vec::new(),
        })
    }

    fn go(&self) -> ReviewGo<'a> {
        ReviewGo::new(self.pr, self.header, self.repos, self.runs, self.now)
    }

    fn has_line(&self) -> bool {
        (self.band == Section::InReview
            && !matches!(
                self.pr.tag,
                Some(Tag::Queued | Tag::Reviewing | Tag::AsksYou)
            ))
            || (self.band == Section::NotReviewed && self.pr.state != Pr::Held)
            || self.band == Section::Approved
    }

    fn pills(&self) -> (Vec<CardPill>, Option<MorePill>) {
        let pr = self.pr;
        let mut pills = Vec::new();
        if let Some(stale) = pr.stale_main.as_ref().filter(|stale| stale.red()) {
            let tip = if stale.text.is_empty() {
                "Stale main: update this branch"
            } else {
                stale.text.as_str()
            };
            pills.push(pill("Stale main", CardTone::Red, Some(pr.url.clone()), tip));
        }
        if pr.review_decision == ReviewDecision::ChangesRequested {
            let tip = "The change request, on GitHub";
            pills.push(pill(
                "Changes asked",
                CardTone::Plain,
                pr.changes_url.clone(),
                tip,
            ));
        }
        if pr
            .behind_main
            .as_ref()
            .is_some_and(|behind| behind.conflicts)
        {
            pills.push(pill("Conflicts", CardTone::Red, None, ""));
        }
        let failing = &pr.ci.failing;
        for (at, check) in failing.iter().enumerate() {
            let tone = if check.required {
                CardTone::Red
            } else {
                CardTone::Amber
            };
            let tip = format!("{} failed. {}", check.name, Self::needed(check.required));
            let mut one = pill(&check.name, tone, Some(check.url.clone()), &tip);
            one.folded = at >= SHOWN;
            pills.push(one);
        }
        if pr.ci.state == CiState::Running {
            let mut one = pill(
                "Checks running",
                CardTone::Plain,
                Some(format!("{}/checks", pr.url)),
                "The PR's checks, on GitHub",
            );
            one.busy = true;
            pills.push(one);
        }
        if !pr.base.is_empty() && !pr.default_branch.is_empty() && pr.base != pr.default_branch {
            pills.push(pill(&format!("→ {}", pr.base), CardTone::Plain, None, ""));
        }
        if let Some(words) = self.level_words().filter(|_| !self.says_comments_only()) {
            pills.push(pill(words, CardTone::Plain, None, &self.level_tip()));
        }
        (pills, Self::more(failing))
    }

    fn needed(required: bool) -> &'static str {
        if required {
            "GitHub requires it: it blocks the merge"
        } else {
            "Not required: it does not block the merge"
        }
    }

    fn more(failing: &[FailingCheck]) -> Option<MorePill> {
        let rest = failing.get(SHOWN..).unwrap_or_default();
        if rest.is_empty() {
            return None;
        }
        let names: Vec<String> = rest
            .iter()
            .map(|check| {
                let required = if check.required {
                    "required"
                } else {
                    "not required"
                };
                format!("{} ({required})", check.name)
            })
            .collect();
        let red = rest.iter().any(|check| check.required);
        Some(MorePill {
            words: format!("+{} more", rest.len()),
            less: "Show less".into(),
            tip: names.join(", "),
            less_tip: "Show the first 3 only".into(),
            tone: if red { CardTone::Red } else { CardTone::Amber },
        })
    }

    fn level_words(&self) -> Option<&'static str> {
        if self.pr.level == "comments" {
            Some("Comments only")
        } else if self.pr.level == "none" {
            Some("Not reviewed")
        } else {
            None
        }
    }

    fn says_comments_only(&self) -> bool {
        self.has_line() && self.pr.level == "comments"
    }

    fn level_tip(&self) -> String {
        let comments = if self.pr.level == "comments" {
            COMMENTS_WHY
        } else {
            ""
        };
        let level = self.level_words().unwrap_or_default();
        format!(
            "{} → {level}{comments} (Settings › Repos & rules › Rules)",
            self.pr.level_why
        )
    }

    fn notes(&self) -> String {
        let Some(queued) = self.pr.note.queued.as_ref() else {
            return String::new();
        };
        if self.runs.live || self.go().asked() {
            return String::new();
        }
        let auto_on = self.pr.auto_review.as_ref().is_some_and(|auto| auto.on);
        if queued_review_starts_typed(queued, auto_on, self.header) {
            return self.waiting(queued);
        }
        String::new()
    }

    fn waiting(&self, queued: &QueuedNote) -> String {
        if queued
            .quiet_until
            .as_deref()
            .is_some_and(|at| !at.is_empty())
        {
            return self.quiet(queued);
        }
        if queued.why == "hours" {
            return format!("review: at {}, in the background", hours_start(self.header));
        }
        if queued.wait.retried {
            return "review: once more in the background (stopped at its time limit)".to_string();
        }
        let waited = queued
            .waiting_since
            .as_deref()
            .and_then(clock::parse)
            .map(|since| format!(" · waited {}, goes first", clock::span(self.now - since)));
        format!(
            "review: next in the background{}",
            waited.unwrap_or_default()
        )
    }

    fn quiet(&self, queued: &QueuedNote) -> String {
        let until_str = queued.quiet_until.as_deref();
        let until = until_str.and_then(clock::parse);
        if until.is_none_or(|until| until <= self.now) {
            return "review: next in the background".to_string();
        }
        let at = said_at(until_str, self.now);
        let what = match (queued.unanswered.unwrap_or(0), queued.open.unwrap_or(0)) {
            (0, _) | (_, 0) => "waits for the author".to_string(),
            (_, 1) => "waits: your comment unanswered".to_string(),
            (unanswered, open) => format!("waits: {unanswered} of your {open} comments unanswered"),
        };
        if self.header.watcher.manual {
            format!("{what} · starts at a Check now once all are answered, or from {at}")
        } else {
            format!("{what} · starts by {at} at the latest")
        }
    }

    fn result(&self) -> Option<Outcome> {
        let pr = self.pr;
        pr.sessions.past.as_ref()?;
        let has_ready = pr.ready_at.as_deref().is_some_and(|at| !at.is_empty());
        if has_ready || pr.my_open_threads > 0 {
            let open = if has_ready { 0 } else { pr.my_open_threads };
            return Some(Outcome::found(open));
        }
        let words = if pr.review_decision == ReviewDecision::Approved {
            "Approved"
        } else {
            "Reviewed"
        };
        Some(Outcome {
            tone: CardTone::Green,
            words: words.to_string(),
        })
    }

    fn stage(&self, queued: Option<&QueuedLine>) -> ReviewStage {
        let pr = self.pr;
        let tag = pr.tag;
        if self.runs.shown || matches!(tag, Some(Tag::Reviewing | Tag::AsksYou)) {
            return Stage::live();
        }
        if queued.is_some() || tag == Some(Tag::Queued) {
            return Stage::active(StageAt::Queued, "Approved", CardTone::Amber);
        }
        let dropped = pr
            .approval_dropped
            .as_deref()
            .is_some_and(|head| !head.is_empty());
        if !dropped && self.band == Section::Approved {
            return Stage::done();
        }
        if !dropped && tag == Some(Tag::ReadyToApprove) {
            return Stage::active(StageAt::Verdict, "Approved", CardTone::Green);
        }
        let changes_asked = dropped
            || tag == Some(Tag::ChangesAsked)
            || pr.review_decision == ReviewDecision::ChangesRequested
            || self
                .result()
                .is_some_and(|outcome| outcome.tone != CardTone::Green);
        if changes_asked {
            return Stage::active(StageAt::Verdict, "Changes asked", CardTone::Red);
        }
        if matches!(tag, Some(Tag::AllHandled | Tag::NothingFound)) || self.approve().is_some() {
            return Stage::active(StageAt::Verdict, "Approved", CardTone::Green);
        }
        if matches!(tag, Some(Tag::NewCommits | Tag::AskedAgain | Tag::Stopped)) {
            return Stage::active(StageAt::Review, "Approved", CardTone::Amber);
        }
        Stage::active(StageAt::Queued, "Approved", CardTone::Amber)
    }

    fn line(&self) -> Vec<Said> {
        if !self.has_line() || self.runs.shown {
            return Vec::new();
        }
        let pr = self.pr;
        let only = (pr.level == "comments")
            .then(|| item("comments only", CardTone::Muted, self.level_tip()));
        let Some(result) = self.result() else {
            let said = item("Not reviewed yet", CardTone::Muted, "");
            return only.map(|only| vec![said, only]).unwrap_or_default();
        };
        let past = pr.sessions.past.as_ref();
        let done = pr.run.reviewed.as_ref();
        let head_src = [
            done.map(|d| d.head.as_str()),
            past.and_then(|p| p.head.as_deref()),
            Some(pr.head.as_str()),
        ]
        .into_iter()
        .flatten()
        .find(|s| !s.is_empty())
        .unwrap_or("");
        let head: String = head_src.chars().take(7).collect();
        let at_src = [
            done.map(|d| d.ended_at.as_str()),
            past.and_then(|p| p.at.as_deref()),
        ]
        .into_iter()
        .flatten()
        .find(|s| !s.is_empty());
        let at = said_at(at_src, self.now);
        let words = capital(&result.words);
        let parts = [
            Some(item(words, result.tone, "")),
            only,
            (!head.is_empty()).then(|| item(head, CardTone::Muted, "")),
            (!at.is_empty()).then(|| item(at, CardTone::Muted, "")),
            done.and_then(Self::brief)
                .map(|brief| item(brief, CardTone::Muted, "")),
        ];
        parts.into_iter().flatten().collect()
    }

    fn brief(done: &ReviewedRun) -> Option<String> {
        if done.steps.is_empty() {
            return None;
        }
        let took = clock::parse(&done.ended_at)
            .zip(clock::parse(&done.started_at))
            .map(|(end, start)| end - start)
            .filter(|took| *took >= 0);
        let finished = done
            .steps
            .iter()
            .filter(|step| step.state == "done")
            .count();
        let actions: i64 = done.steps.iter().filter_map(|step| step.actions).sum();
        let counted = |n: usize, one: &str| match n {
            0 => None,
            1 => Some(format!("1 {one}")),
            many => Some(format!("{many} {one}s")),
        };
        let said = [
            took.map(clock::span),
            counted(finished, "step"),
            counted(usize::try_from(actions).unwrap_or_default(), "action"),
        ];
        let said = said.into_iter().flatten().collect::<Vec<_>>().join(", ");
        (!said.is_empty()).then_some(said)
    }

    fn facts(&self, by_line: bool) -> Vec<Said> {
        let (pr, now) = (self.pr, self.now);
        if let Some(background) = pr.note.background.as_ref() {
            let what = if background.activity.asking {
                "open the terminal to answer".to_string()
            } else {
                String::new()
            };
            let model = background.model.as_deref().unwrap_or("");
            let both = self.header.providers.both;
            let (cli_name, cli_why, chain) = match pr.sessions.provider.as_ref() {
                Some(provider) => (
                    provider.cli_name.as_str(),
                    provider.cli_why.as_str(),
                    provider.sessions.as_slice(),
                ),
                None => (
                    background.cli_name.as_deref().unwrap_or(""),
                    background.cli_why.as_deref().unwrap_or(""),
                    &[][..],
                ),
            };
            return [
                (!what.is_empty()).then(|| item(what, CardTone::Muted, self.tip_of(background))),
                (!model.is_empty()).then(|| item(model, CardTone::Muted, MODEL_TIP)),
            ]
            .into_iter()
            .flatten()
            .chain(provider_items(both, cli_name, cli_why, chain))
            .collect();
        }
        let Some(past) = pr.sessions.past.as_ref() else {
            return Vec::new();
        };
        let ago = said_at(past.at.as_deref(), now);
        let before = match past.head.as_deref().filter(|head| !head.is_empty()) {
            Some(head) => format!("review of {head} · "),
            None => String::new(),
        };
        let why = past.why.as_deref().unwrap_or("");
        let ended = past.ended.as_deref().unwrap_or("");
        let both = self.header.providers.both;
        [
            (!by_line).then(|| item(format!("{before}{ago}"), CardTone::Muted, "")),
            (!ended.is_empty() && !past.open).then(|| item(ended, CardTone::Muted, "")),
        ]
        .into_iter()
        .flatten()
        .chain(provider_items(
            both,
            &past.cli_name,
            &past.cli_why,
            &past.sessions,
        ))
        .chain((!why.is_empty()).then(|| {
            item(
                format!("Nothing to reopen: {why}"),
                CardTone::Muted,
                NOTHING,
            )
        }))
        .collect()
    }

    fn tip_of(&self, background: &BackgroundNote) -> String {
        let attach = format!(
            "{} in a terminal opens it",
            background.attach.as_deref().unwrap_or("")
        );
        match (
            background.reviewing(),
            background
                .ends_at
                .as_deref()
                .filter(|ends| !ends.is_empty()),
        ) {
            (true, Some(ends)) => format!(
                "{attach}; stopped at {} if still running",
                said_at(Some(ends), self.now)
            ),
            _ => attach,
        }
    }

    fn session(&self) -> Vec<Said> {
        if self.runs.shown {
            Vec::new()
        } else {
            self.facts(self.has_line())
        }
    }

    fn gone(&self) -> String {
        match self.pr.approval_dropped.as_deref() {
            Some(head) if !head.is_empty() && !self.runs.shown => {
                format!("Your approval of {head} was dropped by this review: its findings stand")
            }
            _ => String::new(),
        }
    }

    fn approve(&self) -> Option<Approve> {
        let pr = self.pr;
        let head = pr.head.as_str();
        let tag = pr.tag;
        let (words, tip) = if tag == Some(Tag::ReadyToApprove) {
            let tip = format!("Post your approval of {head}, the head its review found nothing outstanding in. A new push takes this away.");
            ("Approve", tip)
        } else if pr
            .approval_dropped
            .as_deref()
            .is_some_and(|dropped| !dropped.is_empty())
            && !matches!(tag, Some(Tag::Reviewing | Tag::AsksYou))
        {
            let tip = format!("Post your approval of {head} again, over the findings that stand. A new push takes this away.");
            ("Approve again", tip)
        } else {
            return None;
        };
        Some(Approve {
            words: words.into(),
            tip,
            head: head.into(),
        })
    }

    fn did(&self) -> Option<DidPanel> {
        let (pr, key) = (self.pr, self.pr.key());
        if self.runs.shown {
            if let Some(progress) = pr.run.progress.as_ref().filter(|p| !p.steps.is_empty()) {
                return Some(Did::of_typed(
                    DidSource {
                        key,
                        running: true,
                        steps: &progress.steps,
                        rows: &progress.did,
                        head: "",
                        started_at: "",
                        ended_at: "",
                        result: None,
                    },
                    self.now,
                ));
            }
            if let Some(lock) = pr.run.lock.as_ref().filter(|l| !l.steps.is_empty()) {
                return Some(Did::of_typed(
                    DidSource {
                        key,
                        running: true,
                        steps: &lock.steps,
                        rows: &lock.did,
                        head: "",
                        started_at: "",
                        ended_at: "",
                        result: None,
                    },
                    self.now,
                ));
            }
            return None;
        }
        let done = pr.run.reviewed.as_ref()?;
        let result = self.result()?;
        if done.steps.is_empty() {
            return None;
        }
        let result = DidResult {
            tone: result.tone.as_str().to_string(),
            words: result.words,
        };
        Some(Did::of_typed(
            DidSource {
                key,
                running: false,
                steps: &done.steps,
                rows: &done.did,
                head: &done.head,
                started_at: &done.started_at,
                ended_at: &done.ended_at,
                result: Some(result),
            },
            self.now,
        ))
    }

    fn run(&self) -> Option<CardRun> {
        if !self.runs.shown {
            return None;
        }
        let pr = self.pr;
        let actions = pr
            .run
            .lock
            .as_ref()
            .and_then(|lock| lock.actions)
            .map(|actions| {
                let plural = if actions == 1 { "" } else { "s" };
                item(format!("{actions} action{plural}"), CardTone::Muted, "")
            });
        let meta: Vec<Said> = actions.into_iter().chain(self.facts(false)).collect();
        let steps = ReviewRun::steps_typed(pr, self.now);
        if meta.is_empty() && steps.is_empty() {
            return None;
        }
        Some(CardRun {
            meta,
            run: Run {
                steps,
                presses: ReviewRun::presses_for(
                    &pr.repo,
                    pr.number,
                    pr.note.background.as_ref(),
                    false,
                ),
                session: ReviewRun::session_typed(pr),
            },
        })
    }
}

fn provider_items(both: bool, name: &str, why: &str, chain: &[ChainSession]) -> Vec<Said> {
    if !both {
        return Vec::new();
    }
    if chain.len() > 1 {
        return chain
            .iter()
            .filter_map(|one| {
                if one.cli_name.is_empty() {
                    return None;
                }
                let tip = if one.cli_why.is_empty() {
                    one.cli_name.as_str()
                } else {
                    one.cli_why.as_str()
                };
                Some(item(one.cli_name.as_str(), CardTone::Muted, tip))
            })
            .collect();
    }
    if name.is_empty() {
        return Vec::new();
    }
    vec![item(
        name,
        CardTone::Muted,
        if why.is_empty() { name } else { why },
    )]
}

#[cfg(test)]
#[path = "tests/reviewcard.rs"]
mod tests;
