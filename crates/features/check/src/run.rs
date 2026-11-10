//! `prw check --once`: the repos of config.json, read in parallel, their pictures sent to `prw state pictures`'
//! engine in one call, one summary line in actions.log.
use std::collections::{HashMap, HashSet};
use std::thread;
use std::time::Duration;

use prw_core::gh::Gh;
use prw_core::process;
use prw_core::reach::says_network;
use prw_core::settings::{self, Repo};
use prw_core::store::Connection;
use prw_core::table::Registry;
use prw_core::wire::{usage, Failure};
use prw_core::{keep, log};
use prw_pr::engine::{Answer, Ctx, PR};
use prw_pr::picture::Picture;
use prw_pr::pictures;
use serde_json::{json, Value};

use crate::progress::{Progress, RepoRead};
use crate::repo::{self, Call};
use crate::{acts, faillog, merged, oldrows, settled};

const LIMIT_SECS: u64 = 240;

/// What one check did.
pub struct Report {
    pub repos: usize,
    pub calls: usize,
    pub secs: f64,
    pub names: usize,
    /// Each repo's read: its time and gh calls.
    pub read: Vec<RepoRead>,
    /// The PRs prw keeps of a repo that failed, with why: they were not read.
    pub unread: Vec<(String, u64, String)>,
    /// The repos prw had read before this check.
    pub seen: HashSet<String>,
    pub failed: Vec<(String, String)>,
    /// Each PR read: its answer and its ticket.
    pub prs: Vec<(Answer, String)>,
    /// Every picture this check read, and the picture of each of those PRs kept before it.
    pub found: Vec<Picture>,
    pub before: HashMap<String, Picture>,
    /// The check's last step: the Jira read and the Jira moves.
    pub jira: prw_tickets::Step,
    /// Each repo whose main went red or green again.
    pub main: Vec<prw_mainred::Notice>,
}

impl Report {
    pub fn json(&self) -> Value {
        json!({
            "repos": self.repos, "calls": self.calls, "seconds": self.secs, "names": self.names,
            "failed": self.failed.iter().map(|(repo, why)| json!({"repo": repo, "why": why})).collect::<Vec<_>>(),
            "jira": {"state": self.jira.state, "summary": self.jira.summary,
                "lines": self.jira.lines.iter().map(|(text, _)| text).collect::<Vec<_>>()},
            "prs": self.prs.iter().map(|(answer, ticket)| {
                let mut pr = answer.json();
                pr["ticket"] = json!(ticket);
                pr
            }).collect::<Vec<_>>(),
        })
    }

    pub fn text(&self) -> String {
        let mut out = String::new();
        for (answer, _) in &self.prs {
            out.push_str(&answer.line());
        }
        for (_, why) in &self.failed {
            out.push_str(&format!("{why}\n"));
        }
        out.push_str(&self.summary());
        out
    }

    fn summary(&self) -> String {
        format!(
            "check: {} repos, {} PRs, {} calls, {:.1} s\n",
            self.repos,
            self.prs.len(),
            self.calls,
            self.secs
        )
    }
}

/// The limit of one repo's read: 4 minutes. `PRW_REPO_LIMIT_SECS` shortens it for tests.
fn limit() -> Duration {
    let secs = std::env::var("PRW_REPO_LIMIT_SECS")
        .ok()
        .and_then(|secs| secs.parse().ok());
    Duration::from_secs(secs.unwrap_or(LIMIT_SECS))
}

/// The numbers among `keys` that are `repo`'s.
fn numbers_of(keys: &[String], repo: &Repo) -> Vec<u64> {
    let prefix = format!("{}#", repo.name);
    keys.iter()
        .filter_map(|key| key.strip_prefix(&prefix)?.parse().ok())
        .collect()
}

#[allow(clippy::disallowed_methods)] // stray until github-owner
pub fn once(
    state_dir: &std::path::Path,
    registry: &Registry,
    conn: &mut Connection,
    now: i64,
    progress: &mut dyn FnMut(Progress),
) -> Result<Report, Failure> {
    let repos = settings::watched(state_dir);
    let mut ctx = Ctx {
        conn,
        reg: registry,
        now,
        auto_push: settings::auto_push(state_dir),
        auto_fix: settings::auto_fix(state_dir),
        auto_merge: settings::auto_merge(state_dir),
    };
    oldrows::fold_all(&mut ctx, &repos)?;
    let gh = if repos.is_empty() {
        None
    } else {
        Some(Gh::find().map_err(usage)?)
    };
    let open = pictures::open_keys(&ctx)?;
    let numbers: Vec<Vec<u64>> = repos.iter().map(|repo| numbers_of(&open, repo)).collect();
    let again = merged::to_read_again(&ctx, settings::merged_keep(state_dir), now)?;
    let limit = limit();
    let reads: Vec<(repo::Timed, Result<repo::Read, String>)> = thread::scope(|scope| {
        let tasks: Vec<_> = repos
            .iter()
            .zip(&numbers)
            .filter_map(|(repo, known)| {
                let wanted = [known.clone(), numbers_of(&again, repo)].concat();
                gh.as_ref()
                    .map(|gh| scope.spawn(move || repo::read(gh, repo, &wanted, limit)))
            })
            .collect();
        tasks
            .into_iter()
            .map(|task| {
                task.join()
                    .unwrap_or_else(|_| (repo::Timed::default(), Err("a read panicked".into())))
            })
            .collect()
    });
    // stopped at its limit while it read: it writes and starts nothing more
    if process::is_halted() {
        return Err(usage("the check was stopped at its limit"));
    }
    let (mut found, mut names, mut failed) = (Vec::<Picture>::new(), Vec::new(), Vec::new());
    let (mut timed, mut unread) = (Vec::<RepoRead>::new(), Vec::new());
    for ((repo, known), (took, read)) in repos.iter().zip(&numbers).zip(reads) {
        let mut one = RepoRead {
            name: repo.name.clone(),
            start: took.start,
            end: took.end,
            error: None,
            prs: 0,
            calls: took.calls,
        };
        match read {
            Ok(read) => {
                one.prs = read.pictures.len();
                found.extend(read.pictures);
                names.extend(read.names);
                if let Some(line) = faillog::worked(ctx.conn, &repo.name) {
                    log::action(&line);
                }
            }
            Err(why) => {
                if let Some(line) = faillog::failed(ctx.conn, &repo.name, &why, now) {
                    log::action(&line);
                }
                unread.extend(
                    known
                        .iter()
                        .map(|number| (repo.name.clone(), *number, why.clone())),
                );
                one.error = Some(why.clone());
                failed.push((repo.name.clone(), why));
            }
        }
        timed.push(one);
    }
    let seen: HashSet<String> = repos
        .iter()
        .zip(&numbers)
        .filter(|(_, known)| !known.is_empty())
        .map(|(repo, _)| repo.name.clone())
        .collect();
    progress(Progress::Read { repos: &timed });
    let before = found
        .iter()
        .filter_map(|picture| {
            let facts = keep::picture(ctx.conn, PR, &picture.key).ok()??;
            Some((picture.key.clone(), serde_json::from_str(&facts).ok()?))
        })
        .collect();
    settled::mute(ctx.conn, &mut found);
    found
        .iter_mut()
        .for_each(|picture| prw_pr::closed::settle(ctx.conn, picture));
    prw_rebase::trial::run(state_dir, &mut found);
    let main = gh
        .as_ref()
        .map(|gh| prw_mainred::check(gh, ctx.conn, &repos, now))
        .unwrap_or_default();
    prw_merge::checks::main(&mut ctx, state_dir, &found);
    let kept_names = keep::put_names(ctx.conn, &names, now)?;
    let answers = pictures::apply(&mut ctx, &found)?;
    let looked: Vec<(String, bool)> = repos
        .iter()
        .map(|repo| {
            (
                repo.name.clone(),
                !failed.iter().any(|(name, _)| *name == repo.name),
            )
        })
        .collect();
    prw_reviews::firstlook::mark(&mut ctx, state_dir, &looked, &seen, &found)?;
    progress(Progress::Cards { cards: found.len() });
    let read_well: Vec<&Repo> = repos
        .iter()
        .filter(|repo| !failed.iter().any(|(name, _)| *name == repo.name))
        .collect();
    prw_reviews::oldguard::sweep(state_dir, &read_well, &found);
    // the story's PRs' state first: a message told in this check carries it as it is now
    prw_tickets::storyline::write(state_dir, ctx.conn);
    let mut lines = act(&mut ctx, state_dir, &failed);
    lines.extend(
        answers
            .iter()
            .filter(|answer| answer.moved || answer.parked || answer.start.is_some())
            .map(|answer| {
                (
                    format!("{}: {}", answer.key.replacen('#', " #", 1), answer.state),
                    answer.parked,
                )
            }),
    );
    progress(Progress::Act { lines });
    let jira = prw_tickets::check(state_dir, ctx.reg, ctx.conn, now);
    prw_chat::session::sweep(state_dir, ctx.conn, now);
    prw_errors::oldstate::look(state_dir, ctx.conn, now);
    crate::rogue::check(ctx.conn, state_dir);
    prw_sessions::usage::keep_series(ctx.conn, state_dir, now);
    let calls: Vec<&Call> = timed.iter().flat_map(|one| &one.calls).collect();
    let report = Report {
        repos: repos.len(),
        calls: calls.len(),
        secs: calls
            .iter()
            .map(|call| (call.end - call.start) as f64 / 1000.0)
            .sum(),
        names: kept_names,
        read: timed,
        unread,
        seen,
        failed,
        prs: answers
            .into_iter()
            .map(|answer| {
                let ticket = found
                    .iter()
                    .find(|p| p.key == answer.key)
                    .map(|p| p.ticket.clone())
                    .unwrap_or_default();
                (answer, ticket)
            })
            .collect(),
        found,
        before,
        jira,
        main,
    };
    log::action(report.summary().trim_end());
    Ok(report)
}

/// The switches act, each on its own so its log is its own: (rebase, reviews, merge, push), and what they did as lines.
/// `failed`: the repos this check could not read, with why.
fn act(ctx: &mut Ctx, state_dir: &std::path::Path, failed: &[(String, String)]) -> Vec<acts::Said> {
    let unread: Vec<String> = failed.iter().map(|(repo, _)| repo.clone()).collect();
    let (_, push) = log::captured(|| prw_push::act::run(ctx, state_dir));
    let (_, rebase) = log::captured(|| prw_rebase::act::run(ctx, state_dir));
    prw_fix::act::run(ctx, state_dir);
    let offline = failed.iter().any(|(_, why)| says_network(why));
    let (_, reviews) = log::captured(|| prw_reviews::act::run(ctx, state_dir, offline));
    let (_, merge) = log::captured(|| prw_merge::act::run(ctx, state_dir, &unread));
    let queued = prw_reviews::act::queued(ctx);
    acts::lines(&[rebase, reviews, merge, push], queued)
}
