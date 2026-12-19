use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::time::Duration;

use prw_core::cli::modelflags::ModelFlags;
use prw_core::cli::provider::Provider;
use prw_core::cli::providers::Providers;
use prw_core::log;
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
use sha2::{Digest, Sha256};

use crate::learned::{
    LearnedOp, LearnedRevision, LearnedRule, LearnedRules, SEEN_NOTE, THREAD_SEEN_NOTE,
};
use crate::learnedguard::LearnedGuard;

const PASS_TIMEOUT: Duration = Duration::from_secs(90);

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

    fn is_fixed_thread(conn: &Db, pr: &PrKey, thread_id: &str) -> bool {
        Keep::on(conn)
            .note_get("said", &Self::thread_key(pr, thread_id))
            .ok()
            .flatten()
            .is_some_and(|note| note == "fixed" || note.starts_with("fixed:"))
    }

    fn is_thread_seen(conn: &Db, pr: &PrKey, thread_id: &str) -> bool {
        Keep::on(conn)
            .note_get(THREAD_SEEN_NOTE, &Self::thread_key(pr, thread_id))
            .ok()
            .flatten()
            .is_some()
    }

    fn sha256_hex(input: &str) -> String {
        Sha256::digest(input.as_bytes())
            .iter()
            .fold(String::new(), |mut out, byte| {
                let _ = write!(out, "{byte:02x}");
                out
            })
    }

    pub fn collect(conn: &Db, picture: &Picture) -> Option<LearnedBatch> {
        if !picture.mine {
            return None;
        }
        let pr: PrKey = picture.key.parse().ok()?;
        let repo = pr.repo().to_string();
        if repo.is_empty() {
            return None;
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
            if !Self::qualifies(conn, picture, &pr, thread, is_resolved) {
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
            return None;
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
        if Keep::on(conn)
            .note_get(SEEN_NOTE, &dedupe_key)
            .ok()
            .flatten()
            .is_some()
        {
            return None;
        }
        Some(LearnedBatch {
            pr,
            repo,
            dedupe_key,
            comments,
        })
    }

    fn qualifies(
        conn: &Db,
        picture: &Picture,
        pr: &PrKey,
        thread: &Thread,
        is_resolved: bool,
    ) -> bool {
        if !thread.is_authorized_collaborator()
            || thread.body.trim().is_empty()
            || Self::is_thread_seen(conn, pr, &thread.id)
        {
            return false;
        }
        (picture.merged && is_resolved) || Self::is_fixed_thread(conn, pr, &thread.id)
    }

    pub fn prompt(
        repo: &str,
        repo_rules: &[LearnedRule],
        all_rules: &[LearnedRule],
        comments: &[LearnedComment],
    ) -> String {
        let mut out = String::new();
        let _ = writeln!(
            out,
            "You extract short, reusable engineering rules from fixed PR review comments for repo `{repo}`."
        );
        let _ = writeln!(out, "{RULE}");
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
                let _ = writeln!(out, "- [{}] {} (hits: {})", rule.id, rule.text, rule.hits);
            }
        }
        out.push_str("\nExisting Every-repo rules:\n");
        if all_rules.is_empty() {
            out.push_str("(none)\n");
        } else {
            for rule in all_rules {
                let _ = writeln!(out, "- [{}] {} (hits: {})", rule.id, rule.text, rule.hits);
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
            let _ = writeln!(out, "{wrapped}");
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

    pub fn run(
        state_dir: &StateDir,
        conn: &Db,
        provider: &dyn Provider,
        batch: &LearnedBatch,
        now: i64,
    ) -> Result<Option<LearnedRevision>, Failure> {
        if Keep::on(conn)
            .note_get(SEEN_NOTE, &batch.dedupe_key)?
            .is_some()
        {
            return Ok(None);
        }
        let unseen: Vec<LearnedComment> = batch
            .comments
            .iter()
            .filter(|comment| !Self::is_thread_seen(conn, &batch.pr, &comment.id))
            .cloned()
            .collect();
        if unseen.is_empty() {
            return Ok(None);
        }
        let repo_rules = LearnedRules::read(conn, &batch.repo)?;
        let all_rules = LearnedRules::read_all(conn)?;
        let prompt = Self::prompt(&batch.repo, &repo_rules, &all_rules, &unseen);
        let cli = Providers::new(state_dir).active_cli();
        let raw = provider
            .turn(&Turn {
                cli,
                name: "learned-rules",
                prompt: &prompt,
                folder: state_dir,
                reads: &[],
                flags: &ModelFlags::default(),
                limit: PASS_TIMEOUT,
                no_tools: true,
            })
            .map_err(|why| refused(why.to_string()))?;
        let ops: Vec<LearnedOp> = Self::parse_ops(&raw)?
            .into_iter()
            .filter(|op| LearnedGuard::check(op, &repo_rules, &all_rules))
            .collect();
        let applied = LearnedRules::apply_ops(conn, state_dir, &batch.pr, &ops, now)?;
        let stamp = clock::stamp(now);
        conn.write::<_, Failure>(|tx| {
            keep::put_note(tx, SEEN_NOTE, &batch.dedupe_key, &stamp)?;
            for comment in &unseen {
                keep::put_note(
                    tx,
                    THREAD_SEEN_NOTE,
                    &Self::thread_key(&batch.pr, &comment.id),
                    &stamp,
                )?;
            }
            Ok(())
        })?;
        if let Some(ref rev) = applied {
            log::action(&format!("learned-rules: {} {}", rev.repo, rev.summary));
        }
        Ok(applied)
    }
}

#[cfg(test)]
#[path = "tests/learnedpass.rs"]
mod tests;
