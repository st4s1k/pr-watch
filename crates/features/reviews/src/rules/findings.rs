use prw_core::state::Event;
use prw_core::table::Who;
use prw_pr::item::ItemEvent;
use prw_pr::items::{DETAIL, ITEM, SAID};
use prw_pr::lastpass::LastPass;
use prw_pr::rules::items::{ItemsRule, OwnerSnap};
use prw_store::decision::{Change, Decision, Move};
use prw_types::failure::{refused, Failure};

use crate::findings::{Found, Read};
use crate::press::Said;
use crate::textpass::ONLY_TEXT;

const NARROWS: &str = "a fix that only narrows the problem is not the fix: write the one that closes it in \"fix\" (a smaller one may go in \"fallback\", with what it leaves open in \"stays\")";
const NO_STAYS: &str = "a \"fallback\" needs \"stays\": what it leaves open";
const ALONE: &str = "a \"fallback\" goes only beside the full fix: write that in \"fix\"";

const MARKS: [(&str, ItemEvent); 6] = [
    ("done", ItemEvent::MarkDone),
    ("not relevant", ItemEvent::NotRelevant),
    ("left as is", ItemEvent::Leave),
    ("pick:review", ItemEvent::Pick),
    ("pick:session", ItemEvent::Pick),
    ("", ItemEvent::Reopen),
];

pub struct FindingRowSnap {
    pub item: String,
    pub state: String,
    pub version: i64,
    pub detail_has_area: bool,
    pub owners: Vec<String>,
}

pub struct FindingsSnap {
    pub key: String,
    pub state_word: String,
    pub job: String,
    pub owner: String,
    pub read: Read,
    pub waits: bool,
    pub rows: Vec<FindingRowSnap>,
    pub found: Vec<Found>,
}

pub struct MarkSnap {
    pub key: String,
    pub toast: String,
    pub id: String,
    pub mark: String,
    pub why: String,
    pub yours: bool,
    pub has_detail: bool,
    pub item_version: i64,
    pub item_owners: Vec<String>,
    pub state_word: String,
    pub kept_job: String,
}

pub struct FindingsRule;

impl FindingsRule {
    pub fn check_finding(one: &Found, at: usize) -> Result<(), Failure> {
        let which = at + 1;
        if one.title.trim().is_empty() || one.problem.trim().is_empty() {
            return Err(refused(format!(
                "finding {which}: it needs a title and a problem"
            )));
        }
        if !["critical", "minor"].contains(&one.severity.as_str()) {
            return Err(refused(format!(
                "finding {which}: its severity is critical or minor"
            )));
        }
        if let Some(problem) = Self::fix_problem(one) {
            return Err(refused(format!("finding {which}: {problem}")));
        }
        Ok(())
    }

    pub fn fix_problem(one: &Found) -> Option<&'static str> {
        let (fallback, fix) = (!one.fallback.trim().is_empty(), !one.fix.trim().is_empty());
        if one.closes == Some(false) {
            Some(NARROWS)
        } else if fallback && !fix {
            Some(ALONE)
        } else if fallback && one.stays.trim().is_empty() {
            Some(NO_STAYS)
        } else {
            None
        }
    }

    pub fn check_text_pass(found: &[Found]) -> Result<(), Failure> {
        if found
            .iter()
            .any(|one| !one.file.is_empty() || one.area.is_empty())
        {
            return Err(refused(ONLY_TEXT));
        }
        Ok(())
    }

    fn add_finding(
        snap: &FindingsSnap,
        count: usize,
        pass: &mut LastPass,
        changes: &mut Vec<Change>,
    ) -> Result<String, Failure> {
        let id = format!("{}-f{count}", snap.key.replace('#', "-"));
        ItemsRule::refuse_another_owner(&OwnerSnap {
            pr: &snap.key,
            item: &id,
            state_word: &snap.state_word,
            kept_job: &snap.owner,
            yours: false,
            job: &snap.owner,
            item_owners: &[],
        })?;
        pass.new.push(id.clone());
        changes.push(Change::PutItem {
            pr: snap.key.clone(),
            item: id.clone(),
            kind: "finding",
        });
        changes.push(Change::MoveSession(
            Move {
                tbl: ITEM,
                key: format!("{}/{}", snap.key, id),
                event: ItemEvent::Found.word(),
                by: Who::ANY_SESSION,
                why: String::new(),
                job_kind: None,
                read: 0,
            },
            snap.job.clone(),
        ));
        Ok(id)
    }

    pub fn decide_keep_all(snap: &FindingsSnap) -> Result<(Decision<()>, LastPass), Failure> {
        for (at, one) in snap.found.iter().enumerate() {
            Self::check_finding(one, at)?;
        }
        if snap.read == Read::Text {
            Self::check_text_pass(&snap.found)?;
        }
        let mut named = Vec::new();
        let mut count = snap.rows.len();
        let mut pass = LastPass::default();
        let mut changes = Vec::new();
        for one in &snap.found {
            let earlier = snap.rows.iter().find(|row| row.item == one.earlier);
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
                    Self::add_finding(snap, count, &mut pass, &mut changes)?
                }
            };
            changes.push(Change::NoteText {
                kind: DETAIL,
                key: format!("{}/{}", snap.key, id),
                value: serde_json::to_string(one).unwrap_or_default(),
            });
            named.push(id);
        }
        if snap.read != Read::References {
            Self::sweep_fixed(snap, &named, &mut pass, &mut changes)?;
        }
        Ok((
            Decision {
                changes,
                actions: Vec::new(),
            },
            pass,
        ))
    }

    fn sweep_fixed(
        snap: &FindingsSnap,
        named: &[String],
        pass: &mut LastPass,
        changes: &mut Vec<Change>,
    ) -> Result<(), Failure> {
        for row in snap.rows.iter().filter(|row| !named.contains(&row.item)) {
            if snap.read == Read::Text && !row.detail_has_area {
                continue;
            }
            let event = match row.state.as_str() {
                "open" | "asked" | "debating" | "agreed" => ItemEvent::NotFound,
                "fixed_locally" if !snap.waits => ItemEvent::NotFound,
                "pushed" => ItemEvent::Read,
                _ => continue,
            };
            ItemsRule::refuse_another_owner(&OwnerSnap {
                pr: &snap.key,
                item: &row.item,
                state_word: &snap.state_word,
                kept_job: &snap.owner,
                yours: false,
                job: &snap.owner,
                item_owners: &row.owners,
            })?;
            changes.push(Change::MoveSession(
                Move {
                    tbl: ITEM,
                    key: format!("{}/{}", snap.key, row.item),
                    event: event.word(),
                    by: Who::ANY_SESSION,
                    why: String::new(),
                    job_kind: None,
                    read: row.version,
                },
                snap.job.clone(),
            ));
            pass.fixed.push(row.item.clone());
        }
        Ok(())
    }

    pub fn decide_mark(snap: &MarkSnap) -> Result<Decision<()>, Said> {
        let Some((_, event)) = MARKS.iter().find(|(known, _)| *known == snap.mark) else {
            let names: Vec<String> = MARKS
                .iter()
                .filter(|(mark, _)| !mark.is_empty())
                .map(|(mark, _)| format!("{mark:?}"))
                .collect();
            return Err(Said::no(format!(
                "{}: {:?} is not a mark, the marks are {}, or \"\" to open it again",
                snap.toast,
                snap.mark,
                names.join(", ")
            )));
        };
        if !snap.yours {
            return Err(Said::no(format!(
                "{} is not one of your open PRs",
                snap.toast
            )));
        }
        if !snap.has_detail {
            return Err(Said::no(format!("{}: no finding {}", snap.toast, snap.id)));
        }
        if let Err(why) = ItemsRule::refuse_another_owner(&OwnerSnap {
            pr: &snap.key,
            item: &snap.id,
            state_word: &snap.state_word,
            kept_job: &snap.kept_job,
            yours: true,
            job: "",
            item_owners: &snap.item_owners,
        }) {
            return Err(Said::no(format!("{}: {}", snap.toast, why.line)));
        }
        let item_key = format!("{}/{}", snap.key, snap.id);
        let mut changes = vec![Change::Move(Move {
            tbl: ITEM,
            key: item_key.clone(),
            event: event.word(),
            by: Who::You,
            why: String::new(),
            job_kind: None,
            read: snap.item_version,
        })];
        match (snap.mark.strip_prefix("pick:"), snap.why.as_str()) {
            (Some(side), _) => changes.push(Change::NoteText {
                kind: "picked",
                key: item_key,
                value: side.into(),
            }),
            (None, "") => {}
            (None, why) => changes.push(Change::NoteText {
                kind: SAID,
                key: item_key,
                value: why.into(),
            }),
        }
        Ok(Decision {
            changes,
            actions: Vec::new(),
        })
    }
}

#[cfg(test)]
#[path = "tests/findings.rs"]
mod tests;
