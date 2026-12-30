use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_core::githost::{Facts, Inline, Thread};
use prw_core::log::{self, OrLog};
use prw_errors::Report;
use prw_pr::engine::Ctx;
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_sessions::lane::OfCtx;
use prw_settings::prauto::PrAuto;
use prw_store::store::Db;
use prw_types::failure::{refused, usage, Failure};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::act::Act;
use crate::approvalback::{ApprovalBack, Tried};
use crate::claim::Claim;
use crate::closes::Close;
use crate::endpass::EndPass;
use crate::level::Level;
use crate::lock;
use crate::lock::{Lock, Off};
use crate::lockbody::{Next, Stop, StopCause};
use crate::lockpost::LockPost;
use crate::lockqa::Plan;
use crate::newslines::NewsLines;
use crate::parts::ReviewParts;
use crate::pass::ReviewPass;
use crate::posting::Posting;
use crate::queue::Entry;
use crate::rebaseline::RebaseLine;
use crate::reviewrules::Rules;
use crate::runs::Runs;
use crate::standing::Standing;
use crate::stops::Stops;
use crate::wordsread::WordsRead;

type Said = Result<String, Failure>;

#[derive(Clone, Copy)]
struct LockSpec<'a> {
    facts: &'a Facts,
    take_anyway: bool,
    now: i64,
}

pub struct Beat<'a> {
    pub session: &'a str,
    pub step: Option<&'a str>,
    pub detail: Option<&'a str>,
    pub waiting: Option<&'a str>,
    pub skips: Vec<&'a str>,
}

pub struct SessionWords<'a> {
    pub(crate) parts: ReviewParts<'a>,
    pub(crate) host: &'a dyn GitHost,
    pub(crate) close: &'a Close<'a>,
}

impl<'a> SessionWords<'a> {
    pub fn of(parts: ReviewParts<'a>, host: &'a dyn GitHost, close: &'a Close<'a>) -> Self {
        Self { parts, host, close }
    }

    fn locks(&self) -> LockPost<'_> {
        LockPost::new(self.parts.state_dir, self.host)
    }

    fn end(&self) -> EndPass<'_> {
        self.parts.end_pass(self.host, self.close)
    }

    fn host(result: Result<String, prw_core::HostError>) -> Said {
        result.map_err(|e| refused(e.to_string()))
    }

    fn held(ctx: &Ctx, key: &str, session: &str) -> Result<Claim, Failure> {
        Claim::held(ctx.conn, key, ctx.now)?
            .filter(|claim| claim.session == session)
            .ok_or_else(|| refused(format!("session {session} holds no claim on {key}")))
    }

    pub fn pass_read(
        conn: &mut Db,
        key: &str,
        session: &str,
        now: i64,
        words: Vec<u64>,
    ) -> Result<(), Failure> {
        WordsRead::of(key).add(conn, session, now, words)
    }

    pub fn pass_head(conn: &Db, key: &str, session: &str, now: i64) -> Option<String> {
        if session.is_empty() {
            return None;
        }
        Claim::held(conn, key, now)
            .ok()
            .flatten()
            .filter(|claim| claim.session == session)
            .map(|claim| claim.head)
    }

    fn reviewable_in(
        &self,
        lane: &impl CtxLane,
        repo: &Repo,
        pr: &PrKey,
        full: bool,
    ) -> Result<Facts, Failure> {
        let key = pr.to_string();
        let facts = self
            .host
            .facts(repo, pr.number())
            .map_err(|e| refused(e.to_string()))?;
        if !facts.open {
            return Err(refused(format!("{key} is not open")));
        }
        if repo
            .me
            .as_ref()
            .is_some_and(|me| facts.author.eq_ignore_ascii_case(me))
        {
            return Err(refused(format!(
                "{key} is your own PR: its review is private"
            )));
        }
        if !full {
            let blocked = lane.read(|ctx| {
                PrAuto::switched_off(ctx.conn, &key)
                    || Level::of_pr(ctx.conn, self.parts.state_dir, &key, facts.author.as_str())
                        .level
                        == "none"
            })?;
            if blocked {
                return Err(refused(format!(
                    "{key} is not reviewed: only Review now reviews it"
                )));
            }
        }
        Ok(facts)
    }

    pub fn claim_pr(
        &self,
        ctx: &mut Ctx,
        repo: &Repo,
        pr: &PrKey,
        session: &str,
        head: Option<&str>,
        full: bool,
    ) -> Said {
        let key = pr.to_string();
        let facts = self.reviewable_in(&DirectCtx::on(ctx), repo, pr, full)?;
        let head = head.unwrap_or(facts.head.as_str());
        Claim::take(
            ctx.conn,
            &key,
            &Claim::new(session, head, facts.author.as_str(), ctx.now),
            full,
        )?;
        Runs::begin(ctx, &key, session, 1).or_log("begin review run");
        Ok(format!("{key}: claimed at {head}\n"))
    }

    pub fn start_pass(
        &self,
        ctx: &mut Ctx,
        repo: &Repo,
        pr: &PrKey,
        session: &str,
        full: bool,
    ) -> Said {
        self.start_pass_in(&DirectCtx::on(ctx), repo, pr, session, full)
    }

    pub fn start_pass_in(
        &self,
        lane: &impl CtxLane,
        repo: &Repo,
        pr: &PrKey,
        session: &str,
        full: bool,
    ) -> Said {
        let key = pr.to_string();
        let facts = self.reviewable_in(lane, repo, pr, full)?;
        let (since, news, retry, out_of_date, level, existing, now) = lane.read(|ctx| {
            let since = ReviewPass::of(&key).news(ctx)?;
            let news = since.is_some();
            let retry = Entry::get(ctx.conn, &key)?.is_some_and(|e| e.retry);
            let picture = ctx.picture(&key).ok();
            let out_of_date = Act::out_of_date(ctx, &key, picture.as_ref())?;
            let level = Level::of_pr(ctx.conn, self.parts.state_dir, &key, facts.author.as_str());
            let existing = match Claim::held(ctx.conn, &key, ctx.now)? {
                Some(claim) if claim.session == session && claim.head == facts.head.as_str() => {
                    Lock::get(ctx.conn, &key)?.filter(|lock| {
                        lock.session == session
                            && lock.head == facts.head.as_str()
                            && !lock.id.is_empty()
                    })
                }
                _ => None,
            };
            Ok::<_, Failure>((since, news, retry, out_of_date, level, existing, ctx.now))
        })??;
        let lock = if let Some(lock) = existing {
            lock
        } else {
            self.ensure_lock_in(
                lane,
                repo,
                pr,
                session,
                &LockSpec {
                    facts: &facts,
                    take_anyway: full || news || retry || out_of_date,
                    now,
                },
            )?
        };
        let (picture, old_head) = lane.read(|ctx| {
            let picture = ctx.picture(&key).unwrap_or_default();
            let old_head = ReviewPass::of(&key).ended_head(ctx)?;
            Ok::<_, Failure>((picture, old_head))
        })??;
        let told = since.map_or_else(String::new, |since| {
            NewsLines(&picture.told_since(&picture.counted_from(since))).printed()
        });
        let rebase = match old_head {
            Some(old) if !full && old != facts.head.as_str() => self
                .parts
                .git
                .and_then(|git| {
                    RebaseLine::of(self.parts.state_dir, git, self.host).line(
                        repo,
                        pr.number(),
                        &facts,
                        &old,
                    )
                })
                .unwrap_or_default(),
            _ => String::new(),
        };
        Ok(format!(
            "head: {}\nbase: {}\n{}author: {}\nlock: {}\nreview level: {}\nverdict: {}\npass: {}\n{told}{rebase}",
            facts.head,
            facts.base,
            Standing(&picture).lines(),
            facts.author,
            lock.id,
            level.level,
            level.verdict_line(),
            if full { "a full review" } else { "a review" },
        ))
    }

    fn ensure_lock_in(
        &self,
        lane: &impl CtxLane,
        repo: &Repo,
        pr: &PrKey,
        session: &str,
        spec: &LockSpec<'_>,
    ) -> Result<Lock, Failure> {
        let &LockSpec {
            facts,
            take_anyway,
            now,
        } = spec;
        let key = pr.to_string();
        let (key_s, ses, head_s, author_s) = (
            key.clone(),
            session.to_string(),
            facts.head.to_string(),
            facts.author.clone(),
        );
        let stale = lane.write(move |ctx| -> Result<Option<(Lock, Stop)>, Failure> {
            Claim::take(
                ctx.conn,
                &key_s,
                &Claim::new(&ses, &head_s, author_s.as_str(), ctx.now),
                take_anyway,
            )?;
            Lock::get(ctx.conn, &key_s)?
                .map(|lock| lock.kept_stop(ctx.conn, &key_s).map(|stop| (lock, stop)))
                .transpose()
        })??;
        if let Some((stale, stop)) = stale {
            if let Err(why) =
                self.locks()
                    .take_off_in(&stale, &OfCtx(lane), repo, pr, now, &Off::Early(stop))
            {
                let (key_s, ses) = (key, session.to_string());
                lane.write(move |ctx| -> Result<(), Failure> {
                    Claim::release(ctx.conn, &key_s, &ses)?;
                    Ok(())
                })??;
                return Err(refused(format!(
                    "{pr}: the older lock is still on: {why}; the next check tries again"
                )));
            }
        }
        let key_s = key.clone();
        lane.write(move |ctx| -> Result<(), Failure> {
            Plan::clear(ctx.conn, &key_s)?;
            Ok(())
        })??;
        let lock = match self
            .locks()
            .put_up_in(&OfCtx(lane), repo, pr, session, &facts.head, now)
        {
            Ok(lock) => lock,
            Err(line) => {
                let (key_s, ses) = (key, session.to_string());
                lane.write(move |ctx| -> Result<(), Failure> {
                    Claim::release(ctx.conn, &key_s, &ses)?;
                    Ok(())
                })??;
                return Err(refused(format!("{pr}: the lock did not go up: {line}")));
            }
        };
        if let Err(why) = self.host.fold_old_reviews(repo, pr.number(), &lock.id) {
            prw_core::log::action(&format!("{key}: older reviews not folded: {why}"));
        }
        let (key_s, ses) = (key, session.to_string());
        lane.write(move |ctx| {
            Runs::begin(ctx, &key_s, &ses, 1).or_log("begin review run");
            Runs::moved(ctx, &key_s, 2).or_log("move review run");
        })?;
        Ok(lock)
    }

    fn skip_of(word: &str) -> Result<(usize, String), Failure> {
        let (step, short) = word.split_once('=').unwrap_or((word, ""));
        step.trim()
            .parse::<usize>()
            .ok()
            .filter(|step| (1..=6).contains(step))
            .map(|step| (step, short.trim().to_string()))
            .ok_or_else(|| usage(format!("{word} is not a skipped step (<1 to 6>=<why>)")))
    }

    pub fn heartbeat(&self, ctx: &mut Ctx, repo: &Repo, pr: &PrKey, beat: &Beat) -> Said {
        let session = beat.session;
        let key = pr.to_string();
        Self::held(ctx, &key, session)?;
        Claim::refresh(ctx.conn, &key, ctx.now)?;
        let mut lock = Lock::get(ctx.conn, &key)?
            .filter(|lock| lock.session == session)
            .ok_or_else(|| refused(format!("{key} has no lock of session {session}")))?;
        for word in &beat.skips {
            let (step, short) = Self::skip_of(word)?;
            lock.skips.retain(|(one, _)| *one != step);
            lock.skips.push((step, short));
        }
        if let Some(step) = beat.step {
            lock.step = step
                .parse()
                .map_err(|_| usage(format!("{step} is not a step (1 to 6)")))?;
        }
        while lock.step < 6 && lock.skips.iter().any(|(one, _)| *one == lock.step as usize) {
            lock.step += 1;
        }
        lock.detail = beat.detail.map_or(lock.detail.clone(), str::to_string);
        lock.waiting = beat.waiting.unwrap_or_default().to_string();
        self.locks()
            .refresh(&mut lock, ctx.conn, repo, pr, ctx.now)
            .map_err(refused)?;
        Runs::moved(ctx, &key, lock.step as usize).or_log("move review run");
        let step = lock.step.clamp(1, 6);
        let checklist = if step == 6 {
            Self::checklist(self.parts.state_dir)
        } else {
            String::new()
        };
        Ok(format!("{key}: lock at step {step} of 6\n{checklist}"))
    }

    fn checklist(state_dir: &StateDir) -> String {
        prw_core::skillfolder::SkillFolder::file(
            state_dir,
            "prw-pr-review",
            "references/checklist.md",
        )
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default()
    }

    pub fn threads(&self, ctx: &mut Ctx, repo: &Repo, pr: &PrKey, session: &str) -> Said {
        let mut out = String::new();
        let threads = self.gh_threads(repo, pr)?;
        let shown = threads
            .iter()
            .flat_map(|thread| &thread.urls)
            .filter_map(|url| prw_pr::picture::Said::number_in(url));
        WordsRead::of(&pr.to_string()).add(ctx.conn, session, ctx.now, shown)?;
        for thread in threads {
            let state = thread
                .resolved_by
                .map_or("open".to_string(), |by| format!("resolved by {by}"));
            let outdated = if thread.outdated { " outdated" } else { "" };
            let (began, first) = thread
                .comments
                .first()
                .map_or(("", ""), |(author, body)| (author, body));
            let link = if thread.link.is_empty() {
                String::new()
            } else {
                format!(" {}", thread.link)
            };
            let head_line = format!(
                "{} {state}{outdated}{link} {} {began}: {first}\n",
                thread.id, thread.place
            );
            out.push_str(&head_line);
            for (author, body) in thread.comments.iter().skip(1) {
                out.extend(["  ", author.as_str(), ": ", body.as_str(), "\n"]);
            }
        }
        Ok(out)
    }

    fn gh_threads(&self, repo: &Repo, pr: &PrKey) -> Result<Vec<Thread>, Failure> {
        self.host
            .threads(repo, pr.number())
            .map_err(|e| refused(e.to_string()))
    }

    pub fn resolve(&self, repo: &Repo, thread: &str) -> Said {
        Self::host(
            self.host
                .resolve(repo, thread)
                .landed()
                .map(|_| format!("{thread}: resolved\n")),
        )
    }

    pub fn resolve_own(&self, repo: &Repo, thread: &str) -> Said {
        let began = self
            .host
            .thread_starter(repo, thread)
            .map_err(|e| refused(e.to_string()))?;
        match began {
            Some(author) if repo.me.as_ref().is_some_and(|me| me.is(author.as_str())) => {
                self.resolve(repo, thread)
            }
            Some(author) => Err(refused(format!(
                "{thread} was begun by {author}, not by {}: only its author closes it",
                repo.me.as_ref().map_or("", prw_types::GitLogin::as_str)
            ))),
            None => Err(refused(format!("{thread} is not a thread on GitHub"))),
        }
    }

    pub fn reply(&self, repo: &Repo, pr: &PrKey, thread: &str, file: &str) -> Said {
        let text = Self::file_text(file)?;
        if text.trim().is_empty() {
            return Err(usage(format!("{file} is empty: a reply needs words")));
        }
        Self::host(
            self.host
                .reply(repo, pr.number(), thread, text.trim())
                .landed()
                .map(|_| format!("{thread}: replied\n")),
        )
    }

    pub fn hide(&self, repo: &Repo, pr: &PrKey, review: &str) -> Said {
        Self::host(
            self.host
                .hide_review(repo, pr.number(), review)
                .landed()
                .map(|_| format!("review {review}: folded away\n")),
        )
    }

    pub fn post(&self, ctx: &mut Ctx, repo: &Repo, pr: &PrKey, session: &str, file: &str) -> Said {
        let key = pr.to_string();
        let claim = Self::held(ctx, &key, session)?;
        let text = Self::file_text(file)?;
        let review: Value = serde_json::from_str(&text)
            .map_err(|why| usage(format!("{file} is not JSON: {why}")))?;
        let inline: Vec<Inline> = review["comments"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|one| Inline {
                path: one["path"].as_str().unwrap_or_default().into(),
                line: one["line"].as_u64().unwrap_or(0),
                body: Self::said_body(one),
            })
            .collect();
        let body = review["body"].as_str().unwrap_or_default();
        let head: prw_types::commitsha::CommitSha = claim
            .head
            .parse()
            .map_err(|why: prw_types::commitsha::BadCommitSha| refused(why.to_string()))?;
        let id = Posting::of(self.host).send(repo, pr, &head, body, &inline)?;
        let findings = if inline.is_empty() && !body.trim().is_empty() {
            1
        } else {
            inline.len()
        };
        Runs::commented(ctx, &key, findings).or_log("review run findings");
        Ok(format!(
            "{key}: {findings} comments posted in review {id}\n"
        ))
    }

    fn file_text(file: &str) -> Said {
        std::fs::read_to_string(file).map_err(|why| usage(format!("{file} cannot be read: {why}")))
    }

    pub fn edit(
        &self,
        ctx: &mut Ctx,
        repo: &Repo,
        pr: &PrKey,
        session: &str,
        comment: &str,
        file: &str,
    ) -> Said {
        Self::held(ctx, &pr.to_string(), session)?;
        let body = Self::file_text(file)?;
        if comment.is_empty() || !comment.bytes().all(|b| b.is_ascii_digit()) {
            return Err(usage(
                "pr-watch review edit wants the comment's number: the digits after discussion_r in its link"
                    .to_string(),
            ));
        }
        let author = self
            .host
            .comment_author(repo, comment)
            .map_err(|e| refused(e.to_string()))?;
        match author {
            Some(author) if repo.me.as_ref().is_some_and(|me| me.is(author.as_str())) => Self::host(
                self.host
                    .edit_inline(repo, comment, &body)
                    .landed()
                    .map(|_| format!("comment {comment}: edited\n")),
            ),
            Some(author) => Err(refused(format!(
                "comment {comment} was written by {author}, not by {}: only your own comment is edited",
                repo.me.as_ref().map_or("", prw_types::GitLogin::as_str)
            ))),
            None => Err(refused(format!(
                "comment {comment} is not a comment on GitHub"
            ))),
        }
    }

    fn said_body(one: &Value) -> String {
        let body = one["body"].as_str().unwrap_or_default();
        if one["existing"] == true {
            format!("{}{body}", Thread::EXISTING)
        } else {
            body.into()
        }
    }

    pub fn release(&self, ctx: &mut Ctx, repo: &Repo, pr: &PrKey, session: &str) -> Said {
        let key = pr.to_string();
        let held = Claim::held(ctx.conn, &key, ctx.now)?.filter(|claim| claim.session == session);
        let lock = Lock::get(ctx.conn, &key)?.filter(|lock| lock.session == session);
        let cause = lock
            .as_ref()
            .map_or(StopCause::Unknown, |lock| lock.stop_cause(ctx.conn, &key));
        let stopped_early = held.is_some() && !ReviewPass::of(&key).end_pending(ctx);
        let off = match lock {
            Some(mut lock) => {
                let stop = if stopped_early {
                    let stop = Stops::judge(ctx, &key, cause)?;
                    lock.put_stopped(ctx.conn, &key, stop)?;
                    stop
                } else {
                    lock.kept_stop(ctx.conn, &key)?
                };
                self.locks()
                    .take_off(&lock, ctx.conn, repo, pr, ctx.now, &Off::Early(stop))
                    .map(|_| ())
            }
            None => Ok(()),
        };
        Claim::release(ctx.conn, &key, session)?;
        if let Some(held) = held {
            if stopped_early {
                ReviewPass::of(&key).done(ctx, session)?;
                Close::pass_ended(ctx, &key)?;
                Stops::record(ctx, &key, cause)?;
            } else {
                ReviewPass::of(&key).settle(ctx, session, &held.head)?;
            }
        }
        off.map_err(refused)?;
        Ok(format!("{key}: released\n"))
    }

    pub fn cancel_start_in(&self, lane: &impl CtxLane, repo: &Repo, pr: &PrKey, session: &str) {
        let key = pr.to_string();
        if let Ok(Some((lock, now))) = lane.read(|ctx| {
            Lock::get(ctx.conn, &key)
                .ok()
                .flatten()
                .map(|l| (l, ctx.now))
        }) {
            if lock.session == session {
                if let Err(why) = self.locks().take_off_in(
                    &lock,
                    &OfCtx(lane),
                    repo,
                    pr,
                    now,
                    &Off::Early(Stop {
                        cause: StopCause::AppError,
                        next: Next::AfterAPush,
                    }),
                ) {
                    prw_core::log::action(&format!(
                        "{key}: could not take off pre-start lock: {why}"
                    ));
                }
            }
        }
        let (key_s, ses) = (key, session.to_string());
        lane.write(move |ctx| {
            Claim::release(ctx.conn, &key_s, &ses).or_log("release review claim");
            Runs::clear(ctx.conn, &key_s, &ses).or_log("clear review run");
        })
        .or_log("cancel review start");
    }

    pub fn rebind_start(conn: &mut Db, key: &str, from: &str, to: &str) -> Result<(), Failure> {
        if from == to {
            return Ok(());
        }
        Claim::rebind(conn, key, from, to)?;
        if let Some(mut lock) = Lock::get(conn, key)? {
            if lock.session == from {
                lock.session = to.into();
                lock.put(conn, key)?;
            }
        }
        prw_sessions::did::Done::clear(conn, to).map_err(usage)?;
        Ok(())
    }

    pub fn status(ctx: &Ctx, key: &str) -> Result<String, Failure> {
        let mut parts = Vec::new();
        if let Some(head) = Claim::reviewed(ctx.conn, key)? {
            parts.push(format!("reviewed {head}"));
        }
        if let Some(claim) = Claim::held(ctx.conn, key, ctx.now)? {
            parts.push(format!("claimed by {} at {}", claim.session, claim.head));
        }
        Ok(format!(
            "{}\n",
            if parts.is_empty() {
                "free".to_string()
            } else {
                parts.join(" · ")
            }
        ))
    }

    pub fn sweep(&self, ctx: &mut Ctx) -> usize {
        let state_dir = self.parts.state_dir;
        let mut off = 0;
        let settings = Settings::of(state_dir);
        let background = Rules::read(state_dir).background;
        let running = ctx.reg.running();
        let mut tried = Vec::new();
        for (key, lock) in Lock::all(ctx.conn).unwrap_or_default() {
            let pass = ReviewPass::of(&key);
            let waits = pass.waits_to_try_again(ctx, background);
            if running.contains(&key) || Lock::read_or_keep(&key, "retry", waits).unwrap_or(true) {
                continue;
            }
            let Some((repo, pr)) = self.watched(&settings, &key) else {
                continue;
            };
            let held = pass.standing_claim(ctx, background);
            let Some(held) = Lock::read_or_keep(&key, "claim", held) else {
                continue;
            };
            let live = held.is_some_and(|claim| claim.session == lock.session);
            if live && !pass.end_pending(ctx) {
                let mut lock = lock;
                if ctx.now - lock.at >= lock::REFRESH {
                    self.locks()
                        .refresh(&mut lock, ctx.conn, &repo, &pr, ctx.now)
                        .or_log("refresh review lock");
                }
            } else if !live {
                let stop = lock.kept_stop(ctx.conn, &key);
                let Some(stop) = Lock::read_or_keep(&key, "stop", stop) else {
                    continue;
                };
                match self
                    .locks()
                    .take_off(&lock, ctx.conn, &repo, &pr, ctx.now, &Off::Early(stop))
                {
                    Ok(_) => {
                        Self::lock_recovered(state_dir, &key);
                        Claim::drop_broken(ctx.conn, &key).or_log("drop broken review claim");
                        tried.push(key);
                        off += 1;
                    }
                    Err(why) => Self::lock_still_on(state_dir, &repo, &pr, &why.to_string()),
                }
            }
        }
        self.approvals(ctx, &settings, &tried);
        self.end().resume(ctx);
        off
    }

    fn watched(&self, settings: &Settings, key: &str) -> Option<(Repo, PrKey)> {
        let pr = key.parse::<PrKey>().ok()?;
        Some((
            settings.repo_with_login(&pr.repo_name()?, self.parts.account())?,
            pr,
        ))
    }

    fn approvals(&self, ctx: &mut Ctx, settings: &Settings, tried: &[String]) {
        let state_dir = self.parts.state_dir;
        for key in ApprovalBack::keys(ctx.conn) {
            let busy = tried.contains(&key)
                || !matches!(Lock::get(ctx.conn, &key), Ok(None))
                || !matches!(Claim::held(ctx.conn, &key, ctx.now), Ok(None));
            if busy {
                continue;
            }
            let Some((repo, pr)) = self.watched(settings, &key) else {
                continue;
            };
            if let Tried::Refused(why) =
                ApprovalBack::settle(ctx.conn, state_dir, self.host, &repo, &pr)
            {
                ApprovalBack::not_back(state_dir, &repo, &pr, &why);
            }
        }
    }

    pub fn tidy(&self, ctx: &mut Ctx) -> String {
        match self.sweep(ctx) {
            0 => "tidy: nothing to do\n".into(),
            1 => "tidy: 1 lock taken off\n".into(),
            many => format!("tidy: {many} locks taken off\n"),
        }
    }

    fn lock_error_source(key: &str) -> String {
        format!("end-pass:{key}:lock")
    }

    fn lock_still_on(state_dir: &StateDir, repo: &Repo, pr: &PrKey, why: &str) {
        let (key, number) = (&pr.to_string(), pr.number());
        let what = format!("{} PR {number}", repo.name);
        let mut error = Report::new(
            &Self::lock_error_source(key),
            "critical",
            &format!("{what}: reviewing lock still on after one more try: {why}"),
        );
        error.fix_hint = Some(
            match repo
                .me
                .as_ref()
                .map(prw_types::GitLogin::as_str)
                .filter(|me| !me.is_empty())
            {
                Some(me) => {
                    format!(
                        "It blocks the merge: dismiss that review on the PR (the link), as {me}."
                    )
                }
                None => "It blocks the merge: dismiss that review on the PR (the link).".into(),
            },
        );
        error.link = Some(format!("https://{}/{}/pull/{number}", repo.host, repo.repo));
        error.repo = Some(repo.name.to_string());
        error.pr = i64::try_from(number.get()).ok();
        error.send(state_dir);
        log::action(&format!(
            "{what}: the lock end-pass left is still on after one more try"
        ));
    }

    fn lock_recovered(state_dir: &StateDir, key: &str) {
        prw_errors::Record::recovered(state_dir, &Self::lock_error_source(key));
    }
}

#[cfg(test)]
#[path = "tests/session.rs"]
mod tests;
