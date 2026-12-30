use prw_core::config::Settings;
use prw_core::log::OrLog;
use prw_pr::engine::Ctx;
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use prw_types::AskFor;
use serde_json::json;

use crate::pass::ReviewPass;
use crate::queue::Entry;
use crate::reviewrules::{self, Rules, QUEUES};
use crate::view::View;
use crate::Error;

use super::{Press, Said};

pub(super) struct PressQueue<'a> {
    press: &'a Press<'a>,
}

impl<'a> PressQueue<'a> {
    pub(super) fn of(press: &'a Press<'a>) -> Self {
        Self { press }
    }

    pub(super) fn order(
        &self,
        ctx: &mut Ctx,
        keys: &[&str],
        reset: bool,
        moved: Option<&str>,
    ) -> Said {
        self.order_in(&DirectCtx::on(ctx), keys, reset, moved)
    }

    pub(super) fn order_in(
        &self,
        lane: &impl CtxLane,
        keys: &[&str],
        reset: bool,
        moved: Option<&str>,
    ) -> Said {
        let keys_owned: Vec<String> = keys.iter().map(|s| (*s).to_string()).collect();
        let wanted = lane.write(move |ctx| -> Result<Vec<String>, Said> {
            let unsaved = |why: Failure| {
                let said = Said::no(format!("The queue order was not saved: {why}"));
                Err::<(), _>(why).or_log("review queue order");
                said
            };
            let queued = ReviewPass::keys_in(ctx, "queued").map_err(unsaved)?;
            let wanted: Vec<String> = keys_owned
                .iter()
                .filter(|key| queued.iter().any(|queued| queued == *key))
                .cloned()
                .collect();
            if !reset && wanted.is_empty() {
                return Err(Said::no(if keys_owned.is_empty() {
                    "which order?"
                } else {
                    "Nothing of that is queued now."
                }));
            }
            Db::write_step_in(
                ctx,
                |ctx| ctx.conn,
                |ctx| -> Result<(), Failure> {
                    for key in &queued {
                        let rank = wanted.iter().position(|name| name == key);
                        if let Some(mut entry) = Entry::get(ctx.conn, key)? {
                            entry.placed = rank.and_then(|rank| u32::try_from(rank).ok());
                            entry.put(ctx.conn, key)?;
                        }
                    }
                    Ok(())
                },
            )
            .map_err(unsaved)?;
            Ok(wanted)
        });
        let wanted = match wanted {
            Ok(Ok(wanted)) => wanted,
            Ok(Err(said)) => return said,
            Err(why) => return Said::no(why.line),
        };
        View::write_in(
            lane,
            self.press.start.parts.state_dir,
            &self.press.start.close(),
        )
        .or_log("review view");
        if reset {
            return Said::new(true, "Queue back to the automatic order");
        }
        let named: Vec<String> = wanted.iter().map(|key| PrKey::shown_of(key)).collect();
        let mut answer = Said::new(
            true,
            format!("Queue reordered by you: {}", named.join(", ")),
        );
        let moved = moved
            .filter(|moved| wanted.iter().any(|key| key == moved))
            .and_then(|moved| moved.parse::<PrKey>().ok());
        if let Some(pr) = moved {
            answer.extra = self.press.now_ctl().now_in(lane, &pr, AskFor::First).extra;
        }
        answer
    }

    pub(super) fn listed(&self, ctx: &Ctx) -> Vec<String> {
        Self::in_line(ctx, &Rules::read(self.press.start.parts.state_dir)).unwrap_or_default()
    }

    fn in_line(ctx: &Ctx, rules: &Rules) -> Result<Vec<String>, Failure> {
        let queued = ReviewPass::keys_in(ctx, "queued")?;
        let entries = Entry::all(ctx.conn)?
            .into_iter()
            .filter(|(key, _)| queued.contains(key))
            .collect();
        Ok(Entry::in_order(entries, rules, ctx.now))
    }

    pub(super) fn set_at_once(state_dir: &StateDir, queue: &str, n: u64) -> Result<(), Error> {
        Ok(Settings::put(
            state_dir,
            &["auto_review", "at_once", queue],
            json!(n),
        )?)
    }

    pub(super) fn at_once_in(
        &self,
        lane: &impl CtxLane,
        queue: &str,
        n: Option<u64>,
        ack: bool,
    ) -> Said {
        let Some(worker) = Rules::worker(queue) else {
            return Said::no(format!(
                "which queue? {}",
                QUEUES.map(|(name, _)| name).join(" or ")
            ));
        };
        let Some(n) = n.filter(|n| (1..=reviewrules::MOST).contains(n)) else {
            return Said::no(format!("workers are 1 to {}", reviewrules::MOST));
        };
        let state_dir = self.press.start.parts.state_dir;
        let now = Rules::at_once(state_dir, queue) as u64;
        if n > now && !ack {
            let title = format!("Add another {worker} worker?");
            let sub = format!("{n} reviews would run at the same time, each using your usage.");
            let past = n > reviewrules::ALWAYS_PAST;
            let costs = if past {
                json!([{"reviews": Rules::reviews_in(queue), "mb": null, "of": null}])
            } else {
                json!([])
            };
            return Said {
                ok: false,
                message: title.clone(),
                extra: json!({"ask": {
                    "title": title, "sub": sub, "text": sub,
                    "queue": queue, "n": n, "yes": "Add a worker",
                    "costs": costs, "least": reviewrules::COST_LEAST, "always": past, "past": reviewrules::ALWAYS_PAST,
                }}),
            };
        }
        if let Err(why) = Self::set_at_once(state_dir, queue, n) {
            return Said::no(why);
        }
        self.press.next_and_write_in(lane);
        Said::new(true, format!("{worker} workers: {n}"))
    }
}
