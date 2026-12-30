use prw_core::log::OrLog;
use prw_core::session::Kind;
use prw_pr::debate::{Debate, Debated};
use prw_pr::engine::Ctx;
use prw_pr::items::{mark_of, ItemRow, DETAIL};
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_pr::lastpass::LastPass;
use prw_pr::request::PullRequest;
use prw_store::keep;
use prw_store::shell::{Shell, ShellError};
use prw_types::failure::{refused, Failure};
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde::{Deserialize, Serialize};

use crate::closes::Close;
use crate::press::{NamedPr, Press, Said};
use crate::rules::findings::{FindingRowSnap, FindingsRule, FindingsSnap, MarkSnap};
use prw_sessions::record::Record;

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Found {
    pub file: String,
    pub line: u32,
    #[serde(rename = "where")]
    pub area: String,
    pub title: String,
    pub problem: String,
    pub fix: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closes: Option<bool>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub fallback: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub stays: String,
    pub severity: String,
    pub ac: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub existing: bool,
    #[serde(skip_serializing)]
    pub earlier: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Read {
    Code,
    References,
    Text,
}

impl Found {
    fn place(&self) -> String {
        if self.file.is_empty() {
            self.area.clone()
        } else {
            format!("{}:{}", self.file, self.line)
        }
    }

    pub fn detail(ctx: &Ctx, key: &str, id: &str) -> Result<Self, Failure> {
        Ok(keep::Keep::on(ctx.conn)
            .note_get(DETAIL, &format!("{key}/{id}"))?
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default())
    }

    pub fn line(ctx: &Ctx, key: &str, row: &ItemRow) -> Result<String, Failure> {
        let found = Self::detail(ctx, key, &row.item)?;
        let mark = match mark_of(&row.state) {
            "" => "open",
            mark => mark,
        };
        Ok(format!(
            "{} {} {mark} {}",
            row.item,
            found.place(),
            found.title
        ))
    }

    pub fn debating_lines(ctx: &Ctx, key: &str) -> Result<String, Failure> {
        let rows = Debate::of(key).debating(ctx.conn)?;
        if rows.is_empty() {
            return Ok(String::new());
        }
        let pr_key: PrKey = key.parse()?;
        let (repo, number) = (pr_key.repo(), pr_key.number());
        let mut text = String::from(
        "debating: your session answered these findings. Check each answer as you checked the code, then give your verdict on each:\n",
    );
        for Debated { id, .. } in rows {
            let found = Self::detail(ctx, key, &id)?;
            let said = keep::Keep::on(ctx.conn)
                .note_get("said", &format!("{key}/{id}"))?
                .unwrap_or_default();
            let line = format!(
                "{id} {} {}: your session said: {}\n",
                found.place(),
                found.title,
                said.split_whitespace().collect::<Vec<_>>().join(" ")
            );
            text.push_str(&line);
        }
        let settle = format!("settle each with `pr-watch review settle {repo} {number} <id> agreed|\"not a problem\"|\"left as is\"|round|repeated ...` (the words are in your skill)\n");
        text.push_str(&settle);
        text.push_str(
        "one you agree on: name it again in the findings file (`earlier`) while the head still has it; leave it out once its fix is in the head\n",
    );
        Ok(text)
    }

    pub fn keep_all(
        ctx: &mut Ctx,
        key: &str,
        job: &str,
        found: &[Found],
        read: Read,
    ) -> Result<LastPass, Failure> {
        let pr = PullRequest::load(ctx, key)?;
        let state_word = ctx.word(&pr.kept().state);
        let owner = pr.into_kept().job;
        let rows_raw: Vec<ItemRow> = ItemRow::list(ctx, key)?
            .into_iter()
            .filter(|row| row.kind == "finding")
            .collect();
        let waits = if read == Read::References {
            false
        } else {
            ctx.picture(key)?.staged.fixes || Self::worked_on(ctx, key)?
        };
        let mut rows = Vec::with_capacity(rows_raw.len());
        for row in &rows_raw {
            let detail_has_area = if read == Read::Text {
                !Self::detail(ctx, key, &row.item)?.area.is_empty()
            } else {
                false
            };
            rows.push(FindingRowSnap {
                item: row.item.clone(),
                state: row.state.clone(),
                version: row.version,
                detail_has_area,
                owners: keep::Keep::on(ctx.conn).item_owners(&row.item)?,
            });
        }
        let (decision, pass) = FindingsRule::decide_keep_all(&FindingsSnap {
            key: key.into(),
            state_word,
            job: job.into(),
            owner: owner.clone(),
            read,
            waits,
            rows,
            found: found.to_vec(),
        })?;
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)?;
        Ok(pass)
    }

    fn worked_on(ctx: &Ctx, key: &str) -> Result<bool, Failure> {
        Ok(Record::live(ctx.conn).map_err(refused)?.iter().any(|one| {
            one.pr == key && !matches!(one.kind, Kind::Review | Kind::Mine | Kind::Chat)
        }))
    }

    fn leave_after_change(ctx: &mut Ctx, key: &str, id: &str) -> Result<(), Failure> {
        let change = ItemRow::list(ctx, key)?
            .iter()
            .any(|row| row.item == id && row.kind == "change" && row.state != "open");
        if change {
            PullRequest::load(ctx, key)?.leave_a_settled_call(ctx)?;
        }
        Ok(())
    }

    pub fn mark(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        close: &Close,
        pr: &PrKey,
        id: &str,
        mark: &str,
        why: &str,
    ) -> Said {
        Self::mark_in(&DirectCtx::on(ctx), state_dir, close, pr, id, mark, why)
    }

    pub fn mark_in(
        lane: &impl CtxLane,
        state_dir: &StateDir,
        close: &Close,
        pr: &PrKey,
        id: &str,
        mark: &str,
        why: &str,
    ) -> Said {
        let NamedPr { key, toast } = match Press::named(state_dir, pr) {
            Ok(named) => named,
            Err(said) => return said,
        };
        let (key_s, toast_s, id_s, mark_s, why_s) = (
            key.clone(),
            toast.clone(),
            id.to_string(),
            mark.to_string(),
            why.to_string(),
        );
        let outcome = lane.write(move |ctx| {
            let yours = PullRequest::is_open_at(ctx, &key_s)
                && ctx.picture(&key_s).is_ok_and(|picture| picture.mine);
            let has_detail = keep::Keep::on(ctx.conn)
                .note_get(DETAIL, &format!("{key_s}/{id_s}"))
                .is_ok_and(|found| found.is_some());
            let item_version = ItemRow::list(ctx, &key_s)
                .ok()
                .and_then(|rows| rows.into_iter().find(|r| r.item == id_s))
                .map_or(0, |r| r.version);
            let item_owners = keep::Keep::on(ctx.conn)
                .item_owners(&id_s)
                .unwrap_or_default();
            let (state_word, kept_job) = PullRequest::load(ctx, &key_s)
                .map(|pr| (ctx.word(&pr.kept().state), pr.into_kept().job))
                .unwrap_or_default();
            let decision = FindingsRule::decide_mark(&MarkSnap {
                key: key_s.clone(),
                toast: toast_s.clone(),
                id: id_s.clone(),
                mark: mark_s.clone(),
                why: why_s,
                yours,
                has_detail,
                item_version,
                item_owners,
                state_word,
                kept_job,
            })?;
            Shell {
                reg: ctx.reg,
                now: ctx.now,
            }
            .apply_changes(ctx.conn, &decision.changes)
            .map_err(|why| {
                Said::no(format!("{toast_s}: {}", ShellError::into_failure(why).line))
            })?;
            crate::wrongs::Wrongs(ctx).ended(&key_s, &id_s, &mark_s);
            if let Err(why) = Self::leave_after_change(ctx, &key_s, &id_s) {
                return Err(Said::no(format!(
                    "{toast_s}: {id_s} marked, but {}",
                    why.line
                )));
            }
            Ok(())
        });
        match outcome {
            Ok(Ok(())) => {
                close.check_in(lane, &key).or_log("close review check");
                let word = if mark.is_empty() { "open again" } else { mark };
                Said::new(true, format!("{toast}: {id} marked {word}"))
            }
            Ok(Err(said)) => said,
            Err(why) => Said::no(format!("{toast}: {}", why.line)),
        }
    }
}
