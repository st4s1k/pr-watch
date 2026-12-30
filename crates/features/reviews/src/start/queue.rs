use std::collections::HashMap;

use prw_core::log::OrLog;
use prw_core::table::Who;
use prw_errors::Report;
use prw_pr::engine::{Ctx, PrGate};
use prw_pr::lane::CtxLane;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_store::keep;
use prw_store::prjob::{Enqueued, PrWork};
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::CommitSha;

use super::holds::RoundHolds;
use super::{Start, MINE, PRS, REVIEW_GATE};
use crate::act::Act;
use crate::closes::Workers;
use crate::holds::{Hold, Reason};
use crate::pass::ReviewPass;
use crate::queue::Entry;
use crate::reviewrules::Rules;
use crate::rules::start::StartRule;
use crate::startfault::StartFault;

pub(super) struct Due {
    key: String,
    resuming: bool,
    has: bool,
    counted: bool,
}

pub(super) struct StartQueue<'a> {
    start: &'a Start<'a>,
}

impl<'a> StartQueue<'a> {
    pub(super) fn of(start: &'a Start<'a>) -> Self {
        Self { start }
    }

    pub(super) fn next_in(&self, lane: &impl CtxLane) -> Result<(), Failure> {
        self.start.send_held_in(lane);
        let rules = Rules::read(self.start.parts.state_dir);
        let round_holds = self.round_holds_if_due_in(lane, &rules)?;
        let span = tracing::info_span!(target: "spans", "queue.step", ok = tracing::field::Empty)
            .entered();
        let planned = self.plan_with_in(lane, &rules, round_holds);
        span.record("ok", planned.is_ok());
        drop(span);
        let (mut free, due) = planned?;
        for step in due {
            self.start_due_in(lane, &mut free, step);
        }
        Ok(())
    }

    pub(super) fn round_holds_if_due_in(
        &self,
        lane: &impl CtxLane,
        rules: &Rules,
    ) -> Result<Option<RoundHolds>, Failure> {
        let any_eligible = lane.read(|ctx| {
            let queued = ReviewPass::free_in(ctx, "queued")?;
            Ok::<_, Failure>(
                Entry::all(ctx.conn)?
                    .into_iter()
                    .any(|(key, entry)| queued.contains(&key) && entry.may_start(rules.background)),
            )
        })??;
        if any_eligible {
            Ok(Some(RoundHolds::of_in(self.start, lane, rules)?))
        } else {
            Ok(None)
        }
    }

    pub(super) fn plan_with_in(
        &self,
        lane: &impl CtxLane,
        rules: &Rules,
        mut round_holds: Option<RoundHolds>,
    ) -> Result<(HashMap<&'static str, usize>, Vec<Due>), Failure> {
        let close = self.start.close();
        let mut workers = close.workers_in_lane(lane)?;
        let (mut free, paused_due) = lane.read(|ctx| {
            let running = ctx.reg.running();
            for key in ReviewPass::keys_in(ctx, "queued")? {
                if running.contains(&key) {
                    workers.add(key);
                }
            }
            let mut free = HashMap::new();
            for queue in [PRS, MINE] {
                let busy = workers
                    .prs
                    .iter()
                    .filter(|key| Start::queue_of(ctx, key) == queue)
                    .count();
                free.insert(
                    queue,
                    Rules::at_once(self.start.parts.state_dir, queue).saturating_sub(busy),
                );
            }
            let mut paused_due = Vec::new();
            for key in ReviewPass::free_in(ctx, "paused")? {
                if self.waits_for_network(ctx, &key) || !Act::pr_reads(ctx, &key) {
                    continue;
                }
                let queue = Start::queue_of(ctx, &key);
                if free.get(queue).copied().unwrap_or(0) > 0
                    && ReviewPass::of(&key).resumes_next(ctx, rules.background)?
                {
                    paused_due.push((key, queue));
                }
            }
            Ok::<_, Failure>((free, paused_due))
        })??;
        for (key, queue) in paused_due {
            let workers = free.entry(queue).or_default();
            if *workers > 0 {
                self.start.resume_in(lane, &key, None)?;
                *workers -= 1;
            }
        }
        self.due_entries_in(lane, rules, &workers, &mut round_holds)
            .map(|due| (free, due))
    }

    pub(super) fn next_due_in(
        &self,
        lane: &impl CtxLane,
        queue: &str,
    ) -> Result<Option<String>, Failure> {
        let rules = Rules::read(self.start.parts.state_dir);
        let workers = self.start.close().workers_in_lane(lane)?;
        let due = self.due_entries_in(lane, &rules, &workers, &mut None)?;
        lane.read(|ctx| {
            for Due { key, .. } in due {
                if Start::queue_of(ctx, &key) == queue
                    && ReviewPass::of(&key).can_start(ctx, rules.background)?
                {
                    return Ok(Some(key));
                }
            }
            Ok(None)
        })?
    }

    fn due_entries_in(
        &self,
        lane: &impl CtxLane,
        rules: &Rules,
        workers: &Workers,
        round_holds: &mut Option<RoundHolds>,
    ) -> Result<Vec<Due>, Failure> {
        let (ordered, entries, heads) = lane.read(|ctx| {
            let queued = ReviewPass::free_in(ctx, "queued")?;
            let entries: Vec<_> = Entry::all(ctx.conn)?
                .into_iter()
                .filter(|(key, _)| queued.contains(key) && Act::pr_reads(ctx, key))
                .collect();
            let ordered = Entry::in_order(entries.clone(), rules, ctx.now);
            let heads: HashMap<String, CommitSha> = ordered
                .iter()
                .filter_map(|key| {
                    let head = ctx.shared_picture(key).ok()?.head.clone()?;
                    Some((key.clone(), head))
                })
                .collect();
            Ok::<_, Failure>((ordered, entries, heads))
        })??;
        let mut held_updates = Vec::new();
        let mut due = Vec::new();
        for key in ordered {
            let Some((_, entry)) = entries.iter().find(|(name, _)| *name == key) else {
                continue;
            };
            if !entry.may_start(rules.background) {
                continue;
            }
            let cached = match round_holds {
                Some(cached) => cached,
                None => round_holds.insert(RoundHolds::of_in(self.start, lane, rules)?),
            };
            let holds = cached.for_entry(rules, entry);
            let empty = holds.is_empty();
            held_updates.push((key.clone(), holds));
            if !empty {
                continue;
            }
            let resuming = heads
                .get(&key)
                .is_some_and(|head| StartRule::is_resuming(&entry.resume_head, head));
            due.push(Due {
                has: workers.read.contains(&key),
                counted: workers.prs.contains(&key),
                key,
                resuming,
            });
        }
        if !held_updates.is_empty() {
            lane.write(move |ctx| {
                for (key, holds) in held_updates {
                    let usage_hold = holds
                        .iter()
                        .find(|hold| hold.reason == Reason::Usage)
                        .cloned();
                    Hold::put(ctx.conn, &key, holds)?;
                    Self::sync_gate(ctx, &key, usage_hold.as_ref())?;
                }
                Ok::<_, Failure>(())
            })??;
        }
        Ok(due)
    }

    fn sync_gate(ctx: &mut Ctx, key: &str, usage_hold: Option<&Hold>) -> Result<(), Failure> {
        let mine = ctx.shared_picture(key).is_ok_and(|picture| picture.mine);
        if let Some(hold) = usage_hold {
            let limit = hold.limit.as_deref().unwrap_or("usage gate");
            let until = hold.until.unwrap_or(ctx.now);
            if mine {
                if let Some(pr) = PullRequest::read(ctx, key)? {
                    let for_review = pr.is_in_review()
                        || (pr.is_waiting_for_gate()
                            && pr.gate(ctx)?.and_then(|gate| gate.resume_state())
                                == Some(Pr::InReview));
                    if for_review {
                        pr.hold_for_gate(ctx, Pr::InReview, limit, until)?;
                    }
                }
            } else {
                let note = serde_json::json!({
                    "resume_to": "reviewing_now",
                    "limit": limit,
                    "until": until,
                });
                keep::Keep::on(ctx.conn).note_put(REVIEW_GATE, key, &note.to_string())?;
            }
        } else {
            keep::Keep::on(ctx.conn).note_del(REVIEW_GATE, key)?;
            if mine {
                if let Some(pr) =
                    PullRequest::read(ctx, key)?.filter(PullRequest::is_waiting_for_gate)
                {
                    if pr.gate(ctx)?.and_then(|gate| gate.resume_state()) == Some(Pr::InReview) {
                        pr.enter(ctx, Pr::InReview, Who::App, "usage gate reopened")?;
                    }
                }
            }
        }
        Ok(())
    }

    fn start_due_in(
        &self,
        lane: &impl CtxLane,
        free: &mut HashMap<&'static str, usize>,
        step: Due,
    ) {
        let Due {
            key,
            resuming,
            has,
            counted,
        } = step;
        let Ok(queue) = lane.read(|ctx| Start::queue_of(ctx, &key)) else {
            return;
        };
        if *free.entry(queue).or_default() == 0 && !has {
            return;
        }
        let key_s = key.clone();
        let Ok(handed_over) = lane
            .write(move |ctx| PullRequest::handed_over(ctx, &key_s, PrWork::Review { resuming }))
        else {
            return;
        };
        let started = match handed_over {
            Some(handed) => handed == Enqueued::Started,
            None => self.start_one_in(lane, &key, resuming),
        };
        if started && !counted {
            *free.entry(queue).or_default() -= 1;
        }
    }

    pub(super) fn start_one_in(&self, lane: &impl CtxLane, key: &str, resuming: bool) -> bool {
        if let Err(why) = lane.read(|ctx| ctx.conn.end_read()) {
            tracing::debug!(
                key,
                why = %why.line,
                "could not end read transaction before starting review"
            );
        }
        let started = if resuming {
            self.start.begin_resuming_in(lane, key)
        } else {
            self.start.begin_in(lane, key)
        };
        match started {
            Ok(None) => false,
            Ok(Some(id)) => {
                prw_core::log::action(&format!("{key}: the review session {id} started"));
                true
            }
            Err(why) => {
                if let Some(held) = why.gate_hold().cloned() {
                    let key_s = key.to_string();
                    lane.write(move |ctx| -> Result<(), Failure> {
                        let hold = Hold {
                            reason: Reason::Usage,
                            since: ctx.now,
                            until: Some(held.until),
                            limit: Some(held.limit.to_string()),
                        };
                        Hold::upsert(ctx.conn, &key_s, hold.clone())?;
                        Self::sync_gate(ctx, &key_s, Some(&hold))
                    })
                    .flatten()
                    .or_log("hold review for gate");
                    prw_core::log::action(&format!(
                        "{key}: {}",
                        PrGate::row_words(held.until, clock::now())
                    ));
                    return false;
                }
                prw_core::log::action(&format!("{key}: the review did not start: {why}"));
                self.note_fault_in(lane, key, &why.to_string());
                false
            }
        }
    }

    fn note_fault_in(&self, lane: &impl CtxLane, key: &str, why: &str) {
        let read = lane.read(|ctx| {
            Ok::<_, Failure>(StartFault::read(ctx, key)?.filter(|fault| fault.is_due(ctx.now)))
        });
        let fault = match read.flatten() {
            Ok(Some(fault)) => fault,
            Ok(None) => return,
            Err(unread) => return Err::<(), _>(unread).or_log("review fault note"),
        };
        let mut error = Report::new(
            &format!("review-start:{key}"),
            "error",
            &format!("{key}: the review has not started for 10 minutes"),
        );
        error.detail = Some(why.to_string());
        error.send(self.start.parts.state_dir);
        let key_s = key.to_string();
        lane.write(move |ctx| {
            fault.tell(ctx.conn, &key_s).or_log("review fault note");
        })
        .or_log("review fault note");
    }

    fn waits_for_network(&self, ctx: &Ctx, key: &str) -> bool {
        let repo = key.rsplit_once('#').map_or(key, |(repo, _)| repo);
        self.start.unread.iter().any(|name| name == repo)
            && Hold::kept(ctx.conn, key)
                .unwrap_or_default()
                .iter()
                .any(|hold| hold.reason == Reason::Network)
    }
}
