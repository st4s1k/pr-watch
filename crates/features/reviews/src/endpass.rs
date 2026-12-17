use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_core::programs::Programs;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use std::process::Child;
use std::time::Duration;

use prw_core::githost::{ReviewEvent, Thread, Wrote};
use prw_core::log::{self, OrLog};
use prw_core::session::Tool;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_store::pass::PassEvent;
use prw_types::clock;
use prw_types::failure::{refused, usage, Failure};
use prw_types::settings::Repo;

use crate::claim::{Claim, EndAsk, Triage};
use crate::closes::Close;
use crate::level::Level;
use crate::lock::{Lock, Off};
use crate::lockbody::StopCause;
use crate::lockpost::LockPost;
use crate::lockqa::Plan;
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
    state_dir: &'a StateDir,
    reads: &'a dyn GitHost,
    writes: &'a dyn GitHost,
    programs: &'a dyn Programs,
    close: &'a Close<'a>,
    account: Option<&'a dyn GitHost>,
}

impl<'a> EndPass<'a> {
    pub fn new(
        state_dir: &'a StateDir,
        reads: &'a dyn GitHost,
        writes: &'a dyn GitHost,
        programs: &'a dyn Programs,
        close: &'a Close<'a>,
    ) -> Self {
        Self {
            state_dir,
            reads,
            writes,
            programs,
            close,
            account: None,
        }
    }

    #[must_use]
    pub fn with_account(mut self, account: Option<&'a dyn GitHost>) -> Self {
        self.account = account;
        self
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
        if ask.no_mark && (ask.verdict != "none" || ask.note.is_some()) {
            return Err(refused(
                "--no-mark ends a pass early: it takes no verdict and no note",
            ));
        }
        if !ask.no_mark && ask.head != claim.head {
            return Err(refused(format!(
            "{key}: this pass read {}, not {}: end it with --head {}, or start a new pass for the new head",
            claim.head, ask.head, claim.head
        )));
        }
        if !ask.no_mark {
            let plan = Plan::load(ctx.conn, &key)?;
            if plan.questions.is_empty() && plan.limits.is_empty() {
                return Err(refused(
                    "record what this pass checked first: pr-watch review ask/answer, or pr-watch review limit",
                ));
            }
            if let Some(why) =
                Level::of(self.state_dir, repo.name.as_str(), &claim.author).refuses(ask.verdict)
            {
                return Err(refused(why));
            }
            if ask.verdict == "approve"
                && Self::holds_approval(ask.note.as_deref(), &self.threads_or_none(repo, pr))
            {
                return Err(refused(format!(
                    "{key}: the note lists an open ask: it holds the approval: end with --verdict comment; another reviewer's question goes under Other reviewers"
                )));
            }
            if ask.verdict == "approve" && self.off_default_base(repo, pr) {
                return Err(refused(format!(
                    "{key}: Base is not the default branch: no approval: end with --verdict comment"
                )));
            }
            if ask.verdict == "request" && self.only_existing(pr, repo) {
                return Err(refused(format!(
                "{key}: every open finding of yours is Already there and holds no approval: end with --verdict comment, or approve while Approve by itself is on"
            )));
            }
        }
        let pass = ReviewPass::of(&key);
        let new_ask = EndAsk {
            verdict: ask.verdict.into(),
            note: ask.note.clone(),
            no_mark: ask.no_mark,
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

    fn only_existing(&self, pr: &PrKey, repo: &Repo) -> bool {
        self.reads.threads(repo, pr.number()).is_ok_and(|threads| {
            Thread::only_existing(
                &threads,
                repo.me.as_ref().map_or("", prw_types::GitLogin::as_str),
            )
        })
    }

    fn start(&self, pr: &PrKey) -> Result<Child, Failure> {
        let args = [
            "review".to_string(),
            "finish".to_string(),
            pr.repo().to_string(),
            pr.number().to_string(),
            "--state-dir".to_string(),
            self.state_dir.to_string_lossy().into_owned(),
        ];
        self.programs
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
        View::write(ctx, self.state_dir, self.close)
    }

    pub fn resume(&self, ctx: &mut Ctx) {
        let settings = Settings::of(self.state_dir);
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
                    .and_then(|name| settings.repo_with_login(&name, self.account)),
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
        let facts = self.reads.facts(repo, pr.number())?;
        let level = Level::of(self.state_dir, repo.name.as_str(), &claim.author);
        let early = ask.no_mark.then(|| {
            if facts.head.as_str() == claim.head {
                StopCause::Unknown
            } else {
                StopCause::NewCommits
            }
        });
        if !ending.has(PassEvent::LockOff) {
            let held = Lock::get(ctx.conn, &key)?;
            if let Some(held) = held.filter(|held| held.session == claim.session) {
                let off = if let Some(cause) = early {
                    Off::Early(cause)
                } else {
                    let current = facts.open && facts.head.as_str() == claim.head;
                    Off::Reviewed(
                        current
                            .then(|| Self::no_approval(&level, ask, facts.to_default()))
                            .flatten(),
                    )
                };
                LockPost::new(self.state_dir, self.reads, self.writes)
                    .take_off(&held, ctx.conn, repo, pr, ctx.now, off)?;
            }
            ending.receipt(ctx, &key, PassEvent::LockOff, "lock off")?;
        }
        let mut carried = ending.carried();
        if !ending.has(PassEvent::Verdict) {
            let mut why = "none";
            if facts.open {
                if facts.head.as_str() == claim.head {
                    carried = self.verdict(ctx, repo, pr, &facts, claim, ask)?;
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
                self.triage_note(ctx, repo, pr, &claim.head, text)?;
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

    fn off_default_base(&self, repo: &Repo, pr: &PrKey) -> bool {
        self.reads
            .facts(repo, pr.number())
            .is_ok_and(|facts| !facts.to_default())
    }

    fn threads_or_none(&self, repo: &Repo, pr: &PrKey) -> Vec<Thread> {
        self.reads.threads(repo, pr.number()).unwrap_or_default()
    }

    fn holds_approval(note: Option<&str>, threads: &[Thread]) -> bool {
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
        facts: &prw_core::githost::Facts,
        claim: &Claim,
        ask: &EndAsk,
    ) -> Result<bool, Error> {
        let head = &facts.head;
        let key = &pr.to_string();
        let level = Level::of(self.state_dir, repo.name.as_str(), &claim.author);
        let (event, body) = match ask.verdict.as_str() {
            "comment" => (
                ReviewEvent::Comment,
                Self::note_body(
                    head.as_str(),
                    &self.reads.threads(repo, pr.number())?,
                    repo.me.as_ref().map_or("", prw_types::GitLogin::as_str),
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
        let wrote = match event {
            ReviewEvent::Approve => self.writes.approve(repo, pr.number(), head),
            ReviewEvent::RequestChanges | ReviewEvent::Comment => {
                self.writes
                    .review(repo, pr.number(), event, head, &body, &[])
            }
        };
        let id = Self::found_if_unsure(wrote, || {
            let first = body.lines().next().unwrap_or_default();
            let reviews = self.reads.reviews(repo, pr.number()).ok()?;
            let me = repo.me.as_ref().map_or("", prw_types::GitLogin::as_str);
            Self::newest(
                reviews
                    .iter()
                    .filter(|one| {
                        one.by.as_deref() == Some(me)
                            && one.state == "COMMENTED"
                            && one.commit == head.as_str()
                            && one.body.starts_with(first)
                    })
                    .map(|one| one.id),
            )
        })?;
        let carried = ask.verdict == "comment";
        if carried {
            let triage = Triage { id, review: true };
            triage.put(ctx.conn, key)?;
            triage.replace(old, repo, pr, self.writes);
        }
        let clean = carried
            && !level.comments_only()
            && !Self::holds_approval(ask.note.as_deref(), &self.threads_or_none(repo, pr));
        let restored = clean && Claim::dropped(ctx.conn, key)?.as_deref() == Some(head.as_str());
        if restored {
            self.writes.approve(repo, pr.number(), head).landed()?;
        }
        let offer = (clean && !restored).then_some(head.as_str());
        if clean || event == ReviewEvent::Approve {
            Claim::drop_approval(ctx.conn, key, None)?;
        }
        Claim::offer(ctx.conn, key, offer)?;
        Ok(carried)
    }

    fn found_if_unsure(
        wrote: Wrote,
        find: impl FnOnce() -> Option<String>,
    ) -> Result<String, Error> {
        if matches!(wrote, Wrote::Unsure(_)) {
            if let Some(id) = find() {
                return Ok(id);
            }
        }
        Ok(wrote.landed()?)
    }

    fn newest(ids: impl Iterator<Item = u64>) -> Option<String> {
        ids.max().map(|id| id.to_string())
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
    ) -> Result<(), Error> {
        let key = &pr.to_string();
        let old = Triage::get(ctx.conn, key)?;
        let body = Self::note_body(
            head,
            &self.reads.threads(repo, pr.number())?,
            repo.me.as_ref().map_or("", prw_types::GitLogin::as_str),
            text,
        );
        let id = Self::found_if_unsure(self.writes.note(repo, pr.number(), &body), || {
            let first = body.lines().next().unwrap_or_default();
            let notes = self.reads.conversation(repo, pr.number()).ok()?;
            let me = repo.me.as_ref().map_or("", prw_types::GitLogin::as_str);
            Self::newest(
                notes
                    .iter()
                    .filter(|one| one.by.as_deref() == Some(me) && one.body.starts_with(first))
                    .map(|one| one.id),
            )
        })?;
        let triage = Triage { id, review: false };
        triage.put(ctx.conn, key)?;
        triage.replace(old, repo, pr, self.writes);
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/endpass.rs"]
mod tests;
