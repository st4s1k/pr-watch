use std::collections::BTreeSet;
use std::time::Duration;

use prw_core::cli::modelflags::ModelFlags;
use prw_core::cli::pick::Pick;
use prw_core::cli::provider::Provider;
use prw_core::config::Settings;
use prw_core::log;
use prw_core::notifier::Notifier;
use prw_core::session::Kind;
use prw_core::turn::Turn;
use prw_pr::picture::{Picture, Thread};
use prw_store::keep::{self, Keep};
use prw_store::store::Db;
use prw_types::clock;
use prw_types::failure::{refused, Failure};
use prw_types::outside::{Attr, Outside, RULE};
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde::Deserialize;

use crate::handover::Handover;
use crate::learned::{
    LearnedOp, LearnedRevision, LearnedRule, LearnedRules, SEEN_NOTE, THREAD_SEEN_NOTE,
};
use crate::learnedguard::LearnedGuard;

const PASS_TIMEOUT: Duration = Duration::from_secs(90);
const RETRY_NOTE: &str = "learned-retry";
const RETRY_AFTER_SECS: i64 = 3600;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearnedComment {
    pub id: String,
    pub author: String,
    pub path: String,
    pub body: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearnedBatch {
    pub pr: PrKey,
    pub repo: String,
    pub dedupe_key: String,
    pub comments: Vec<LearnedComment>,
}

#[derive(Deserialize)]
struct ClassifierOutput {
    #[serde(default)]
    ops: Vec<LearnedOp>,
}

pub struct LearnedPass;

impl LearnedPass {
    fn thread_key(pr: &PrKey, thread_id: &str) -> String {
        format!("{pr}/{thread_id}")
    }

    fn is_fixed_thread(conn: &Db, pr: &PrKey, thread_id: &str) -> Result<bool, Failure> {
        let note = Keep::on(conn).note_get("said", &Self::thread_key(pr, thread_id))?;
        Ok(note.is_some_and(|note| note == "fixed" || note.starts_with("fixed:")))
    }

    fn is_thread_seen(conn: &Db, pr: &PrKey, thread_id: &str) -> Result<bool, Failure> {
        let mark = Keep::on(conn).note_get(THREAD_SEEN_NOTE, &Self::thread_key(pr, thread_id))?;
        Ok(mark.is_some())
    }

    fn is_batch_seen(conn: &Db, dedupe_key: &str) -> Result<bool, Failure> {
        let mark = Keep::on(conn).note_get(SEEN_NOTE, dedupe_key)?;
        Ok(mark.is_some())
    }

    fn sha256_hex(input: &str) -> String {
        crate::seen::Seen::hash(input.as_bytes())
    }

    pub fn collect(conn: &Db, picture: &Picture) -> Result<Option<LearnedBatch>, Failure> {
        if !picture.mine {
            return Ok(None);
        }
        let Ok(pr) = picture.key.parse::<PrKey>() else {
            return Ok(None);
        };
        let repo = pr.repo().to_string();
        if repo.is_empty() {
            return Ok(None);
        }
        let mut seen_ids = BTreeSet::new();
        let mut comments = Vec::new();
        let candidates = picture
            .threads
            .iter()
            .map(|thread| (thread, false))
            .chain(picture.resolved_threads.iter().map(|thread| (thread, true)));
        for (thread, is_resolved) in candidates {
            if !seen_ids.insert(thread.id.clone()) {
                continue;
            }
            if !Self::qualifies(conn, picture, &pr, thread, is_resolved)? {
                continue;
            }
            comments.push(LearnedComment {
                id: thread.id.clone(),
                author: thread.by.clone(),
                path: thread.path.clone(),
                body: thread.body.clone(),
            });
        }
        if comments.is_empty() {
            return Ok(None);
        }
        comments.sort_by(|a, b| a.id.cmp(&b.id));
        let ids: Vec<&str> = comments.iter().map(|c| c.id.as_str()).collect();
        let head = picture
            .merge_commit
            .as_ref()
            .map(prw_types::CommitSha::as_str)
            .or_else(|| picture.head.as_ref().map(prw_types::CommitSha::as_str))
            .unwrap_or("");
        let dedupe_key = Self::sha256_hex(&format!("{pr}|{head}|{}", ids.join(",")));
        if Self::is_batch_seen(conn, &dedupe_key)? {
            return Ok(None);
        }
        Ok(Some(LearnedBatch {
            pr,
            repo,
            dedupe_key,
            comments,
        }))
    }

    fn qualifies(
        conn: &Db,
        picture: &Picture,
        pr: &PrKey,
        thread: &Thread,
        is_resolved: bool,
    ) -> Result<bool, Failure> {
        if !thread.is_authorized_collaborator()
            || thread.body.trim().is_empty()
            || Self::is_thread_seen(conn, pr, &thread.id)?
        {
            return Ok(false);
        }
        Ok((picture.merged && is_resolved) || Self::is_fixed_thread(conn, pr, &thread.id)?)
    }

    pub fn prompt(
        repo: &str,
        repo_rules: &[LearnedRule],
        all_rules: &[LearnedRule],
        comments: &[LearnedComment],
    ) -> String {
        let mut out = String::new();
        out.push_str(
            "You extract short, reusable engineering rules from fixed PR review comments for repo `",
        );
        out.push_str(&Outside::escape_attr(repo));
        out.push_str("`.\n");
        out.push_str(RULE);
        out.push('\n');
        out.push_str("Ignore typos, one-off ticket business logic, and non-reusable nitpicks.\n");
        out.push_str(
            "Output JSON only: {\"ops\": [...]} using these operations:\n\
             - {\"op\":\"add\",\"text\":\"...\"}\n\
             - {\"op\":\"merge\",\"ids\":[\"r1\",\"r2\"],\"text\":\"...\"}\n\
             - {\"op\":\"refine\",\"id\":\"r1\",\"text\":\"...\"}\n\
             - {\"op\":\"delete\",\"id\":\"r1\",\"reason\":\"...\"}\n\
             - {\"op\":\"promote\",\"id\":\"r1\",\"text\":\"...\"}\n\
             - {\"op\":\"repeat\",\"id\":\"r1\",\"note\":\"...\"}\n\n",
        );
        out.push_str("Existing repo rules:\n");
        if repo_rules.is_empty() {
            out.push_str("(none)\n");
        } else {
            for rule in repo_rules {
                let wrapped = Outside::wrap_attrs(
                    "learned-rule",
                    &[Attr {
                        name: "id",
                        value: &rule.id,
                    }],
                    &rule.text,
                );
                out.push_str("- [");
                out.push_str(&rule.id);
                out.push_str("] ");
                out.push_str(&wrapped);
                out.push_str(" (hits: ");
                out.push_str(&rule.hits.to_string());
                out.push_str(")\n");
            }
        }
        out.push_str("\nExisting Every-repo rules:\n");
        if all_rules.is_empty() {
            out.push_str("(none)\n");
        } else {
            for rule in all_rules {
                let wrapped = Outside::wrap_attrs(
                    "learned-rule",
                    &[Attr {
                        name: "id",
                        value: &rule.id,
                    }],
                    &rule.text,
                );
                out.push_str("- [");
                out.push_str(&rule.id);
                out.push_str("] ");
                out.push_str(&wrapped);
                out.push_str(" (hits: ");
                out.push_str(&rule.hits.to_string());
                out.push_str(")\n");
            }
        }
        out.push_str("\nFixed collaborator comments:\n");
        for comment in comments {
            let wrapped = Outside::wrap_attrs(
                "PR review comment",
                &[
                    Attr {
                        name: "id",
                        value: &comment.id,
                    },
                    Attr {
                        name: "by",
                        value: &comment.author,
                    },
                    Attr {
                        name: "path",
                        value: &comment.path,
                    },
                ],
                &comment.body,
            );
            out.push_str(&wrapped);
            out.push('\n');
        }
        out
    }

    pub fn parse_ops(raw: &str) -> Result<Vec<LearnedOp>, Failure> {
        let trimmed = raw.trim();
        let unfenced = trimmed
            .strip_prefix("```json")
            .or_else(|| trimmed.strip_prefix("```"))
            .and_then(|rest| rest.trim().strip_suffix("```"))
            .map_or(trimmed, str::trim);
        let slice = if let (Some(start), Some(end)) = (unfenced.find('{'), unfenced.rfind('}')) {
            if start <= end {
                &unfenced[start..=end]
            } else {
                unfenced
            }
        } else {
            unfenced
        };
        let parsed: ClassifierOutput = serde_json::from_str(slice)
            .map_err(|why| refused(format!("classifier output was not valid JSON: {why}")))?;
        Ok(parsed.ops)
    }

    fn retry_not_before(conn: &Db, batch: &LearnedBatch) -> Result<Option<i64>, Failure> {
        let failed_at = Keep::on(conn).note_get(RETRY_NOTE, &batch.dedupe_key)?;
        Ok(failed_at
            .and_then(|at| at.parse::<i64>().ok())
            .map(|at| at + RETRY_AFTER_SECS))
    }

    fn mark_seen(
        conn: &Db,
        batch: &LearnedBatch,
        unseen: &[LearnedComment],
        now: i64,
    ) -> Result<(), Failure> {
        let stamp = clock::stamp(now);
        conn.write::<_, Failure>(|tx| {
            keep::put_note(tx, SEEN_NOTE, &batch.dedupe_key, &stamp)?;
            for comment in unseen {
                keep::put_note(
                    tx,
                    THREAD_SEEN_NOTE,
                    &Self::thread_key(&batch.pr, &comment.id),
                    &stamp,
                )?;
            }
            Ok(())
        })
    }

    pub fn run(
        state_dir: &StateDir,
        conn: &mut Db,
        provider: &dyn Provider,
        notifier: &dyn Notifier,
        batch: &LearnedBatch,
        now: i64,
    ) -> Result<Option<LearnedRevision>, Failure> {
        if Self::is_batch_seen(conn, &batch.dedupe_key)? {
            return Ok(None);
        }
        let mut unseen = Vec::new();
        for comment in &batch.comments {
            if !Self::is_thread_seen(conn, &batch.pr, &comment.id)? {
                unseen.push(comment.clone());
            }
        }
        if unseen.is_empty() {
            return Ok(None);
        }
        if Self::retry_not_before(conn, batch)?.is_some_and(|until| now < until) {
            return Ok(None);
        }
        let settings = Settings::of(state_dir);
        let pick = Pick::for_state(state_dir, &settings, Kind::Review);
        let Ok(pick) =
            Handover::before_start(conn, state_dir, pick, Kind::Review, now, provider, notifier)
        else {
            return Ok(None);
        };
        let repo_rules = LearnedRules::read(conn, &batch.repo)?;
        let all_rules = LearnedRules::read_all(conn)?;
        let prompt = Self::prompt(&batch.repo, &repo_rules, &all_rules, &unseen);
        let scratch = state_dir.turn_scratch();
        let turned = provider.turn(&Turn {
            cli: pick.cli,
            name: "learned-rules",
            prompt: &prompt,
            folder: &scratch,
            reads: &[],
            flags: &ModelFlags::default(),
            limit: PASS_TIMEOUT,
            no_tools: true,
            use_credits: prw_core::cli::Cli::agy_use_credits(&settings),
        });
        let raw = match turned {
            Ok(raw) => raw,
            Err(why) => {
                Keep::on(conn).note_put(RETRY_NOTE, &batch.dedupe_key, &now.to_string())?;
                return Err(refused(why.to_string()));
            }
        };
        let Ok(parsed) = Self::parse_ops(&raw) else {
            Self::mark_seen(conn, batch, &unseen, now)?;
            log::action(&format!(
                "learned-rules: {}: the reply was not usable, these comments are not asked again",
                batch.pr
            ));
            return Ok(None);
        };
        let ops: Vec<LearnedOp> = parsed
            .into_iter()
            .filter(|op| LearnedGuard::check(op, &repo_rules, &all_rules))
            .collect();
        let applied = LearnedRules::stage_ops(conn, state_dir, &batch.pr, &ops, now)?;
        Self::mark_seen(conn, batch, &unseen, now)?;
        if let Some(ref rev) = applied {
            log::action(&format!("learned-rules: {} {}", rev.repo, rev.summary));
        }
        Ok(applied)
    }
}

#[cfg(test)]
#[path = "tests/learnedpass.rs"]
mod tests;
