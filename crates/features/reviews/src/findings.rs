use prw_core::log::OrLog;
use prw_core::session::Kind;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::item::ItemEvent;
use prw_pr::items::{mark_of, ItemRow, PrItem, DETAIL};
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_pr::lastpass::LastPass;
use prw_pr::request::PullRequest;
use prw_store::keep;
use prw_types::failure::{refused, Failure};
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

use crate::closes::Close;
use crate::press::{Press, Said};
use crate::textpass::TextPass;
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

const NARROWS: &str = "a fix that only narrows the problem is not the fix: write the one that closes it in \"fix\" (a smaller one may go in \"fallback\", with what it leaves open in \"stays\")";
const NO_STAYS: &str = "a \"fallback\" needs \"stays\": what it leaves open";
const ALONE: &str = "a \"fallback\" goes only beside the full fix: write that in \"fix\"";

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
        let rows = prw_pr::debate::Debate::of(key).debating(ctx)?;
        if rows.is_empty() {
            return Ok(String::new());
        }
        let pr_key: PrKey = key.parse()?;
        let (repo, number) = (pr_key.repo(), pr_key.number());
        let mut text = String::from(
        "debating: your session answered these findings. Check each answer as you checked the code, then give your verdict on each:\n",
    );
        for (id, _) in rows {
            let found = Self::detail(ctx, key, &id)?;
            let said = keep::Keep::on(ctx.conn)
                .note_get("said", &format!("{key}/{id}"))?
                .unwrap_or_default();
            let _ = writeln!(
                text,
                "{id} {} {}: your session said: {}",
                found.place(),
                found.title,
                said.split_whitespace().collect::<Vec<_>>().join(" ")
            );
        }
        let _ = writeln!(text, "settle each with `pr-watch review settle {repo} {number} <id> agreed|\"not a problem\"|\"left as is\"|round|repeated ...` (the words are in your skill)"
    );
        text.push_str(
        "one you agree on: name it again in the findings file (`earlier`) while the head still has it; leave it out once its fix is in the head\n",
    );
        Ok(text)
    }

    fn check(&self, at: usize) -> Result<(), Failure> {
        let which = at + 1;
        if self.title.trim().is_empty() || self.problem.trim().is_empty() {
            return Err(refused(format!(
                "finding {which}: it needs a title and a problem"
            )));
        }
        if !["critical", "minor"].contains(&self.severity.as_str()) {
            return Err(refused(format!(
                "finding {which}: its severity is critical or minor"
            )));
        }
        if let Some(problem) = self.fix_problem() {
            return Err(refused(format!("finding {which}: {problem}")));
        }
        Ok(())
    }

    fn fix_problem(&self) -> Option<&'static str> {
        let (fallback, fix) = (
            !self.fallback.trim().is_empty(),
            !self.fix.trim().is_empty(),
        );
        if self.closes == Some(false) {
            Some(NARROWS)
        } else if fallback && !fix {
            Some(ALONE)
        } else if fallback && self.stays.trim().is_empty() {
            Some(NO_STAYS)
        } else {
            None
        }
    }

    pub fn keep_all(
        ctx: &mut Ctx,
        key: &str,
        job: &str,
        found: &[Found],
        read: Read,
    ) -> Result<LastPass, Failure> {
        for (at, one) in found.iter().enumerate() {
            one.check(at)?;
        }
        if read == Read::Text {
            TextPass::check(found)?;
        }
        let by = Who::Session(job);
        let owner = PullRequest::load(ctx, key)?.into_kept().job;
        let rows: Vec<ItemRow> = ItemRow::list(ctx, key)?
            .into_iter()
            .filter(|row| row.kind == "finding")
            .collect();
        let (mut named, mut count) = (Vec::new(), rows.len());
        let mut pass = LastPass::default();
        for one in found {
            let earlier = rows.iter().find(|row| row.item == one.earlier);
            let id = match earlier {
                Some(row)
                    if matches!(row.state.as_str(), "done" | "not_relevant" | "left_as_is") =>
                {
                    named.push(row.item.clone());
                    continue;
                }
                Some(row) => row.item.clone(),
                None => {
                    count += 1;
                    let id = format!("{}-f{count}", key.replace('#', "-"));
                    PrItem::of(key, &id).of_kind(Some("finding")).advance(
                        ctx,
                        ItemEvent::Found,
                        by,
                        &owner,
                    )?;
                    pass.new.push(id.clone());
                    id
                }
            };
            let text = serde_json::to_string(one).unwrap_or_default();
            PrItem::of(key, &id).set_detail(ctx.conn, &text)?;
            named.push(id);
        }
        if read == Read::References {
            return Ok(pass);
        }
        let waits = ctx.picture(key)?.staged.fixes || Self::worked_on(ctx, key)?;
        for row in rows.iter().filter(|row| !named.contains(&row.item)) {
            if read == Read::Text && Self::detail(ctx, key, &row.item)?.area.is_empty() {
                continue;
            }
            let event = match row.state.as_str() {
                "open" | "asked" | "debating" | "agreed" => ItemEvent::NotFound,
                "fixed_locally" if !waits => ItemEvent::NotFound,
                "pushed" => ItemEvent::Read,
                _ => continue,
            };
            PrItem::of(key, &row.item).advance(ctx, event, by, &owner)?;
            pass.fixed.push(row.item.clone());
        }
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

    const MARKS: [(&'static str, ItemEvent); 6] = [
        ("done", ItemEvent::MarkDone),
        ("not relevant", ItemEvent::NotRelevant),
        ("left as is", ItemEvent::Leave),
        ("pick:review", ItemEvent::Pick),
        ("pick:session", ItemEvent::Pick),
        ("", ItemEvent::Reopen),
    ];

    fn marks_said() -> String {
        Self::MARKS
            .iter()
            .filter(|(mark, _)| !mark.is_empty())
            .map(|(mark, _)| format!("{mark:?}"))
            .collect::<Vec<_>>()
            .join(", ")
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
        let (key, toast) = match Press::named(state_dir, pr) {
            Ok(named) => named,
            Err(said) => return said,
        };
        let Some((_, event)) = Self::MARKS.iter().find(|(known, _)| *known == mark) else {
            return Said::no(format!(
                "{toast}: {mark:?} is not a mark, the marks are {}, or \"\" to open it again",
                Self::marks_said()
            ));
        };
        let event = *event;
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
            if !yours {
                return Err(Said::no(format!("{toast_s} is not one of your open PRs")));
            }
            if keep::Keep::on(ctx.conn)
                .note_get(DETAIL, &format!("{key_s}/{id_s}"))
                .is_ok_and(|found| found.is_none())
            {
                return Err(Said::no(format!("{toast_s}: no finding {id_s}")));
            }
            if let Err(why) = PrItem::of(&key_s, &id_s).advance(ctx, event, Who::You, "") {
                return Err(Said::no(format!("{toast_s}: {}", why.line)));
            }
            let kept = match (mark_s.strip_prefix("pick:"), why_s.as_str()) {
                (Some(side), _) => {
                    keep::Keep::on(ctx.conn).note_put("picked", &format!("{key_s}/{id_s}"), side)
                }
                (None, "") => Ok(()),
                (None, why) => PrItem::of(&key_s, &id_s).set_said(ctx.conn, why),
            };
            if let Err(why) = kept {
                return Err(Said::no(format!("{toast_s}: {}", why.line)));
            }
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
