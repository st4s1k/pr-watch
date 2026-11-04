//! `prw check --once`: the repos of config.json, read in parallel, their pictures sent to `prw state pictures`'
//! engine in one call, one summary line in actions.log.
use std::collections::HashMap;
use std::thread;
use std::time::{Duration, Instant};

use prw_core::gh::Gh;
use prw_core::settings::{self, Repo};
use prw_core::store::Connection;
use prw_core::table::Registry;
use prw_core::wire::{usage, Failure};
use prw_core::{keep, log};
use prw_pr::engine::{Answer, Ctx, PR};
use prw_pr::picture::Picture;
use prw_pr::pictures;
use serde_json::{json, Value};

use crate::{oldrows, repo, settled};

const LIMIT_SECS: u64 = 240;

/// What one check did.
pub struct Report {
    pub repos: usize,
    pub calls: usize,
    pub secs: f64,
    pub names: usize,
    pub failed: Vec<(String, String)>,
    /// Each PR read: its answer and its ticket.
    pub prs: Vec<(Answer, String)>,
    /// Every picture this check read, and the picture of each of those PRs kept before it.
    pub found: Vec<Picture>,
    pub before: HashMap<String, Picture>,
    /// Wall seconds of reading GitHub, and of keeping the pictures and settling each PR.
    pub read_secs: f64,
    pub write_secs: f64,
    /// The check's last step: the Jira read and the Jira moves.
    pub jira: prw_tickets::Step,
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

/// The numbers of a repo's PRs prw keeps that have not ended.
fn known(ctx: &Ctx, repo: &Repo) -> Result<Vec<u64>, Failure> {
    let prefix = format!("{}#", repo.name);
    Ok(pictures::open_keys(ctx)?
        .iter()
        .filter_map(|key| key.strip_prefix(&prefix)?.parse().ok())
        .collect())
}

pub fn once(
    state_dir: &std::path::Path,
    registry: &Registry,
    conn: &mut Connection,
    now: i64,
) -> Result<Report, Failure> {
    let repos = settings::watched(state_dir);
    let mut ctx = Ctx {
        conn,
        reg: registry,
        now,
        auto_push: settings::auto_push(state_dir),
        auto_merge: settings::auto_merge(state_dir),
    };
    oldrows::fold_all(&mut ctx, &repos)?;
    let gh = if repos.is_empty() {
        None
    } else {
        Some(Gh::find().map_err(usage)?)
    };
    let numbers: Vec<Vec<u64>> = repos
        .iter()
        .map(|repo| known(&ctx, repo))
        .collect::<Result<_, _>>()?;
    let limit = limit();
    let read_began = Instant::now();
    let reads: Vec<Result<repo::Read, String>> = thread::scope(|scope| {
        let tasks: Vec<_> = repos
            .iter()
            .zip(&numbers)
            .filter_map(|(repo, known)| {
                gh.as_ref()
                    .map(|gh| scope.spawn(move || repo::read(gh, repo, known, limit)))
            })
            .collect();
        tasks
            .into_iter()
            .map(|task| {
                task.join()
                    .unwrap_or_else(|_| Err("a read panicked".into()))
            })
            .collect()
    });
    let (mut found, mut names, mut calls, mut failed) =
        (Vec::<Picture>::new(), Vec::new(), Vec::new(), Vec::new());
    for (repo, read) in repos.iter().zip(reads) {
        match read {
            Ok(read) => {
                found.extend(read.pictures);
                names.extend(read.names);
                calls.extend(read.calls);
            }
            Err(why) => {
                log::action(&why);
                failed.push((repo.name.clone(), why));
            }
        }
    }
    let read_secs = read_began.elapsed().as_secs_f64();
    let write_began = Instant::now();
    let before = found
        .iter()
        .filter_map(|picture| {
            let facts = keep::picture(ctx.conn, PR, &picture.key).ok()??;
            Some((picture.key.clone(), serde_json::from_str(&facts).ok()?))
        })
        .collect();
    settled::mute(ctx.conn, &mut found);
    prw_rebase::trial::run(state_dir, &mut found);
    prw_merge::checks::main(&mut ctx, state_dir, &found);
    let kept_names = keep::put_names(ctx.conn, &names, now)?;
    let answers = pictures::apply(&mut ctx, &found)?;
    prw_push::act::run(&mut ctx, state_dir);
    prw_rebase::act::run(&mut ctx, state_dir);
    prw_fix::act::run(&mut ctx, state_dir);
    prw_reviews::act::run(&mut ctx, state_dir);
    prw_merge::act::run(&mut ctx, state_dir);
    let jira = prw_tickets::check(state_dir, ctx.reg, ctx.conn, now);
    prw_chat::session::sweep(state_dir, ctx.conn, now);
    prw_errors::oldstate::look(state_dir, ctx.conn, now);
    prw_sessions::usage::keep_series(ctx.conn, state_dir, now);
    let report = Report {
        repos: repos.len(),
        calls: calls.len(),
        secs: calls.iter().map(Duration::as_secs_f64).sum(),
        names: kept_names,
        failed,
        read_secs,
        write_secs: write_began.elapsed().as_secs_f64(),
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
    };
    log::action(report.summary().trim_end());
    Ok(report)
}
