use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_types::prkey::PrKey;
use std::process::Child;
use std::time::Duration;

use prw_core::githost::{ReviewEvent, Thread};
use prw_core::log::{self, OrLog};
use prw_core::session::Tool;
use prw_core::table::Who;
use prw_core::HostError;
use prw_pr::engine::Ctx;
use prw_store::pass::PassEvent;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::failure::{refused, usage, Failure};
use prw_types::settings::Repo;

use crate::approvalback::Tried;
use crate::claim::{Claim, EndAsk, Triage};
use crate::closes::Close;
use crate::endreads::EndReads;
use crate::floor::Floor;
use crate::level::Level;
use crate::lock::{Lock, Off};
use crate::lockbody::StopCause;
use crate::lockpost::LockPost;
use crate::lockqa::Plan;
use crate::parts::ReviewParts;
use crate::pass::{Ending, ReviewPass, CARRIED};
use crate::stops::Stops;
use crate::view::View;
use crate::Error;

const ANSWER: Duration = Duration::from_secs(25);
const ABANDONED: i64 = 120;

pub struct Ask<'a> {
    pub session: &'a str,
    pub head: &'a str,
    pub verdict: &'a str,
    pub note: Option<String>,
    pub no_mark: bool,
}

pub struct EndPass<'a> {
    pub(crate) parts: ReviewParts<'a>,
    pub(crate) host: &'a dyn GitHost,
    pub(crate) close: &'a Close<'a>,
}

impl<'a> EndPass<'a> {
    pub fn of(parts: ReviewParts<'a>, host: &'a dyn GitHost, close: &'a Close<'a>) -> Self {
        Self { parts, host, close }
    }

    fn answer_within() -> Duration {
        std::env::var("PRW_ANSWER_MS")
            .ok()
            .and_then(|ms| ms.parse().ok())
            .map_or(ANSWER, Duration::from_millis)
    }

    pub fn run(
        &self,
        ctx: &mut Ctx,
        repo: &Repo,
        pr: &PrKey,
        ask: &Ask,
    ) -> Result<String, Failure> {
        let spent = clock::begin();
        let key = pr.to_string();
        let claim = Claim::held(ctx.conn, &key, ctx.now)?
            .filter(|claim| claim.session == ask.session)
            .ok_or_else(|| refused(format!("session {} holds no claim on {key}", ask.session)))?;
        Claim::refresh(ctx.conn, &key, ctx.now)?;
        if ask.no_mark && (ask.verdict != "none" || ask.note.is_some()) {
            return Err(refused(
                "--no-mark ends a pass early: it takes no verdict and no note",
            ));
        }
        if !ask.no_mark {
            self.ready(ctx.conn, repo, pr, &claim, ask)?;
        }
        let pass = ReviewPass::of(&key);
        let new_ask = EndAsk {
            verdict: ask.verdict.into(),
            note: ask.note.clone(),
            no_mark: ask.no_mark,
            floor: Floor::default(),
        };
        ctx.catch_up(spent);
        let ending = pass.ending(ctx)?;
        let same = claim.end.as_ref().is_some_and(|end| {
            end.verdict == new_ask.verdict
                && end.note == new_ask.note
                && end.no_mark == new_ask.no_mark
        });
        match ending {
            None => {
                Claim::ask_end(ctx.conn, &key, &claim.session, &new_ask)?;
                pass.advance(ctx, PassEvent::End, Who::Session(&claim.session))?;
            }
            Some(ending) if !same && ending.failed.is_some() => {
                Claim::ask_end(ctx.conn, &key, &claim.session, &new_ask)?;
                pass.advance(ctx, PassEvent::End, Who::Session(&claim.session))?;
            }
            Some(_) if !same => {
                return Err(refused(format!(
                    "{key}: the end is posting with its first ask: wait for it, then end again"
                )));
            }
            Some(_) => {}
        }
        let began = pass.ending(ctx)?.map_or(0, |ending| ending.version);
        let mut posting = self.start(pr)?;
        let began_at = clock::begin();
        let within = Self::answer_within();
        loop {
            let posted = !matches!(posting.try_wait(), Ok(None));
            let late = began_at.elapsed() >= within;
            if pass.state(ctx)?.as_deref() == Some("ended") && (posted || late) {
                return Ok(format!(
                    "{key}: pass ended at {}, verdict {}\n",
                    claim.head, ask.verdict
                ));
            }
            if let Some(line) = pass
                .ending(ctx)?
                .filter(|ending| ending.version > began)
                .and_then(|ending| ending.failed)
            {
                return Err(refused(line));
            }
            if late {
                let then = if ask.no_mark {
                    "; the head stays unmarked, as --no-mark asks"
                } else {
                    ", the head is marked when it is done"
                };
                return Ok(format!("{key}: the posting goes on{then}\n"));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn ready(
        &self,
        conn: &Db,
        repo: &Repo,
        pr: &PrKey,
        claim: &Claim,
        ask: &Ask,
    ) -> Result<(), Failure> {
        let key = pr.to_string();
        if ask.head != claim.head {
            return Err(refused(format!(
            "{key}: this pass read {}, not {}: end it with --head {}, or start a new pass for the new head",
            claim.head, ask.head, claim.head
        )));
        }
        let plan = Plan::load(conn, &key)?;
        if plan.questions.is_empty() && plan.limits.is_empty() {
            return Err(refused(
                "record what this pass checked first: pr-watch review ask/answer, or pr-watch review limit",
            ));
        }
        if let Some(why) =
            Level::of_pr(conn, self.parts.state_dir, &key, &claim.author).refuses(ask.verdict)
        {
            return Err(refused(why));
        }
        let threads = || Self::answered(&key, self.host.threads(repo, pr.number()));
        if ask.verdict == "approve" {
            if let Some(note) = ask.note.as_deref() {
                if Self::holds_approval(Some(note), &threads()?) {
                    return Err(refused(format!(
                        "{key}: the note lists an open ask: it holds the approval: end with --verdict comment; another reviewer's question goes under Other reviewers"
                    )));
                }
            }
            if !Self::answered(&key, self.host.facts(repo, pr.number()))?.to_default() {
                return Err(refused(Self::off_default(&key)));
            }
        }
        if ask.verdict == "request" && Thread::only_existing(&threads()?, EndReads::me(repo)) {
            return Err(refused(format!(
                "{key}: every open finding of yours is Already there and holds no approval: end with --verdict comment, or approve while Approve by itself is on"
            )));
        }
        Ok(())
    }

    fn answered<T>(key: &str, read: Result<T, HostError>) -> Result<T, Failure> {
        read.map_err(|why| {
            refused(format!(
                "{key}: GitHub did not answer: {why}: nothing was posted, run the same end-pass again"
            ))
        })
    }

    pub(crate) fn off_default(key: &str) -> String {
        format!("{key}: Base is not the default branch: no approval: end with --verdict comment")
    }

    pub(crate) fn event(verdict: &str) -> Option<ReviewEvent> {
        match verdict {
            "comment" => Some(ReviewEvent::Comment),
            "approve" => Some(ReviewEvent::Approve),
            _ => None,
        }
    }

    fn start(&self, pr: &PrKey) -> Result<Child, Failure> {
        let args = [
            "review".to_string(),
            "finish".to_string(),
            pr.repo().to_string(),
            pr.number().to_string(),
            "--state-dir".to_string(),
            self.parts.state_dir.to_string_lossy().into_owned(),
        ];
        self.parts
            .programs
            .prw(Tool::PrWatch, &args)
            .map_err(|why| usage(format!("the posting cannot start: {why}")))
    }

    pub fn finish(&self, ctx: &mut Ctx, repo: &Repo, pr: &PrKey) -> Result<(), Failure> {
        let spent = clock::begin();
        let key = pr.to_string();
        let pass = ReviewPass::of(&key);
        let Some(mut ending) = pass.ending(ctx)? else {
            return Ok(());
        };
        let open =
            matches!(ending.last.as_str(), "end" | "fail") || ending.since + ABANDONED < ctx.now;
        if !open {
            return Ok(());
        }
        let Ok(version) = pass.receipt(ctx, PassEvent::Take, ending.version, "take") else {
            return Ok(());
        };
        ending.version = version;
        let Some((claim, ask)) = Claim::held(ctx.conn, &key, ctx.now)?
            .and_then(|claim| Some((claim.clone(), claim.end?)))
        else {
            log::action(&format!(
                "{key}: the end has no claim to post for: it is let go"
            ));
            pass.receipt(ctx, PassEvent::Done, ending.version, "no claim")?;
            return Ok(());
        };
        let posted = self.post_all(ctx, repo, pr, &claim, &ask, &mut ending);
        ctx.catch_up(spent);
        match posted {
            Ok(early) => {
                if ask.no_mark {
                    pass.advance(ctx, PassEvent::Done, Who::App)?;
                    Claim::release(ctx.conn, &key, &claim.session)?;
                    Stops::record(ctx, &key, early.unwrap_or(StopCause::Unknown))?;
                } else {
                    pass.keep_run(ctx, &claim);
                    pass.settle(ctx, &claim.session, &claim.head)?;
                    Claim::release(ctx.conn, &key, &claim.session)?;
                }
            }
            Err(line) => {
                log::action(&format!("{key}: the pass did not end: {line}"));
                pass.receipt(ctx, PassEvent::Fail, ending.version, &line.to_string())
                    .or_log("fail receipt");
            }
        }
        View::write(ctx, self.parts.state_dir, self.close)
    }

    pub fn resume(&self, ctx: &mut Ctx) {
        let settings = Settings::of(self.parts.state_dir);
        for key in ReviewPass::free_in(ctx, "ending").unwrap_or_default() {
            let stuck = ReviewPass::of(&key)
                .ending(ctx)
                .ok()
                .flatten()
                .is_some_and(|ending| ending.since + ABANDONED < ctx.now);
            let Ok(pr_key) = key.parse::<PrKey>() else {
                continue;
            };
            if let (true, Some(repo)) = (
                stuck,
                pr_key
                    .repo_name()
                    .and_then(|name| settings.repo_with_login(&name, self.parts.account())),
            ) {
                self.finish(ctx, &repo, &pr_key)
                    .or_log("finish abandoned review");
            }
        }
    }

    fn post_all(
        &self,
        ctx: &mut Ctx,
        repo: &Repo,
        pr: &PrKey,
        claim: &Claim,
        ask: &EndAsk,
        ending: &mut Ending,
    ) -> Result<Option<StopCause>, Error> {
        let key = pr.to_string();
        let reads = EndReads::of(self.host, repo, pr, &claim.head, ask, ending)?;
        if reads.floor != ask.floor {
            let ask = EndAsk {
                floor: reads.floor,
                ..ask.clone()
            };
            Claim::ask_end(ctx.conn, &key, &claim.session, &ask)?;
        }
        let facts = &reads.facts;
        let level = Level::of_pr(ctx.conn, self.parts.state_dir, &key, &claim.author);
        let early = ask.no_mark.then(|| {
            if facts.head.as_str() == claim.head {
                StopCause::Unknown
            } else {
                StopCause::NewCommits
            }
        });
        if !ending.has(PassEvent::LockOff) {
            let held = Lock::get(ctx.conn, &key)?;
            let mut tried = Tried::Nothing;
            if let Some(held) = held.filter(|held| held.session == claim.session) {
                let off = if let Some(cause) = early {
                    Off::Early(cause)
                } else {
                    let current = facts.open && facts.head.as_str() == claim.head;
                    Off::Reviewed {
                        no_approval: current
                            .then(|| Self::no_approval(&level, ask, facts.to_default()))
                            .flatten(),
                        ask: ask.clone(),
                    }
                };
                tried = LockPost::new(self.parts.state_dir, self.host)
                    .take_off(&held, ctx.conn, repo, pr, ctx.now, &off)?;
            }
            ending.receipt(ctx, &key, PassEvent::LockOff, tried.word())?;
        }
        let untouched = ending
            .said(PassEvent::LockOff)
            .is_none_or(|word| word == Tried::NOTHING);
        let mut carried = ending.carried();
        if !ending.has(PassEvent::Verdict) {
            let mut why = "none";
            if facts.open {
                if facts.head.as_str() == claim.head {
                    carried = self.verdict(ctx, repo, pr, &reads, ask, untouched)?;
                    why = if carried { CARRIED } else { "posted" };
                } else {
                    log::action(&format!(
                        "{key}: the head moved to {}: no verdict for {}",
                        facts.head, claim.head
                    ));
                    why = "head moved";
                }
            }
            ending.receipt(ctx, &key, PassEvent::Verdict, why)?;
        }
        if !ending.has(PassEvent::Note) {
            if let (true, false, Some(text)) = (facts.open, carried, &ask.note) {
                self.triage_note(ctx, repo, pr, &claim.head, text, &reads)?;
            }
            ending.receipt(ctx, &key, PassEvent::Note, "note")?;
        }
        if !ask.no_mark && !ending.has(PassEvent::Mark) {
            Claim::mark(ctx.conn, &key, &claim.head)?;
            ending.receipt(ctx, &key, PassEvent::Mark, "mark")?;
        }
        Ok(early)
    }

    fn no_approval(level: &Level, ask: &EndAsk, to_default: bool) -> Option<&'static str> {
        if ask.verdict != "comment" {
            return None;
        }
        if !level.comments_only() && !to_default {
            return Some("Base is not the default branch: no approval");
        }
        level.no_approval()
    }

    pub(crate) fn holds_approval(note: Option<&str>, threads: &[Thread]) -> bool {
        note.is_some_and(|text| Self::lists(&Self::without_resolved(text, threads), &Self::OURS))
    }

    const OURS: [&'static str; 3] = ["spec", "standards", "still open"];
    const OTHERS: &'static str = "other reviewers";

    fn lists(text: &str, heads: &[&str]) -> bool {
        text.lines().any(|line| {
            let plain = line.trim_start_matches(['*', '#', '_', ' ']).to_lowercase();
            heads
                .iter()
                .filter_map(|head| plain.strip_prefix(head))
                .any(|rest| {
                    let rest = rest.trim_matches(['*', '_', ' ']);
                    rest.is_empty() || rest.starts_with(':')
                })
        })
    }

    fn verdict(
        &self,
        ctx: &mut Ctx,
        repo: &Repo,
        pr: &PrKey,
        reads: &EndReads,
        ask: &EndAsk,
        untouched: bool,
    ) -> Result<bool, Error> {
        let head = &reads.facts.head;
        let key = &pr.to_string();
        let level = Level::of_pr(
            ctx.conn,
            self.parts.state_dir,
            key,
            reads.facts.author.as_str(),
        );
        let (event, body) = match ask.verdict.as_str() {
            "comment" => (
                ReviewEvent::Comment,
                Self::note_body(
                    head.as_str(),
                    &reads.threads,
                    EndReads::me(repo),
                    ask.note.as_deref().unwrap_or(""),
                ),
            ),
            "approve" => (ReviewEvent::Approve, String::new()),
            "request" => {
                Claim::offer(ctx.conn, key, None)?;
                return Ok(false);
            }
            _ => return Ok(false),
        };
        let old = Triage::get(ctx.conn, key)?;
        let id = reads.review(self.host, repo, pr, event, &body)?;
        let carried = ask.verdict == "comment";
        if carried {
            let triage = Triage { id, review: true };
            triage.put(ctx.conn, key)?;
            triage.replace(old, repo, pr, self.host);
        }
        let clean = untouched
            && carried
            && !level.comments_only()
            && !Self::holds_approval(ask.note.as_deref(), &reads.threads);
        let offer = clean.then_some(head.as_str());
        if clean || event == ReviewEvent::Approve {
            Claim::drop_approval(ctx.conn, key, None)?;
        }
        Claim::offer(ctx.conn, key, offer)?;
        Ok(carried)
    }

    fn note_body(head: &str, threads: &[Thread], me: &str, text: &str) -> String {
        let text = Self::without_resolved(text, threads);
        let open = Thread::any_open(threads, me)
            || Self::lists(&text, &Self::OURS)
            || Self::lists(&text, &[Self::OTHERS]);
        Self::framed(head, open, &text)
    }

    fn without_resolved(text: &str, threads: &[Thread]) -> String {
        let is_head =
            |line: &str| Self::lists(line, &Self::OURS) || Self::lists(line, &[Self::OTHERS]);
        let mut kept: Vec<&str> = Vec::new();
        let mut head: Option<(usize, bool)> = None;
        let emptied = |kept: &mut Vec<&str>, head: Option<(usize, bool)>| {
            if let Some((at, true)) = head {
                if kept[at + 1..].iter().all(|line| line.trim().is_empty()) {
                    kept.truncate(at);
                }
            }
        };
        for line in text.lines() {
            if is_head(line) {
                emptied(&mut kept, head);
                head = Some((kept.len(), false));
            } else if Thread::all_resolved(threads, line) {
                if let Some((_, lost)) = head.as_mut() {
                    *lost = true;
                }
                continue;
            }
            kept.push(line);
        }
        emptied(&mut kept, head);
        kept.join("\n")
    }

    fn framed(head: &str, open: bool, text: &str) -> String {
        let short: String = head.chars().take(7).collect();
        let first = if open {
            format!("**Triage: head `{short}`.**")
        } else {
            format!("**Triage: head `{short}`.** Nothing outstanding.")
        };
        let text = Self::without_head_line(text.trim());
        let text = if open {
            text
        } else {
            text.strip_prefix("Nothing outstanding.")
                .map_or(text, str::trim_start)
        };
        match text {
            "" => first,
            under => format!("{first}\n\n{under}"),
        }
    }

    fn without_head_line(text: &str) -> &str {
        let first = text.lines().next().unwrap_or_default();
        let plain = first.trim_start_matches(['*', '_', ' ']).to_lowercase();
        let rest = plain
            .strip_prefix("triage: head")
            .or_else(|| plain.strip_prefix("head"));
        let names_head = rest.is_some_and(|rest| {
            rest.trim_start_matches([':', ' ', '*', '_'])
                .starts_with(|c: char| c.is_ascii_hexdigit() || c == '`' || c == '[')
                && !rest.starts_with(|c: char| c.is_alphabetic())
        });
        if names_head {
            text.split_once('\n')
                .map_or("", |(_, rest)| rest.trim_start())
        } else {
            text
        }
    }

    fn triage_note(
        &self,
        ctx: &mut Ctx,
        repo: &Repo,
        pr: &PrKey,
        head: &str,
        text: &str,
        reads: &EndReads,
    ) -> Result<(), Error> {
        let key = &pr.to_string();
        let old = Triage::get(ctx.conn, key)?;
        let body = Self::note_body(head, &reads.threads, EndReads::me(repo), text);
        let id = reads.note(self.host, repo, pr, &body)?;
        let triage = Triage { id, review: false };
        triage.put(ctx.conn, key)?;
        triage.replace(old, repo, pr, self.host);
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/endpass.rs"]
mod tests;
