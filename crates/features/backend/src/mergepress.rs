use prw_answers::actions::WaitSet;
use prw_answers::merged::{
    MergedBranchResult, MergedBranchesDone, MergedBranchesRefused, MergedPr, MergedPress,
};
use prw_answers::refusal::Refusal;
use prw_merge::branch::{Branch, Verdict};
use prw_merge::hand::Hand;
use prw_merge::waits::Waits;
use prw_pr::lane::CtxLane;
use prw_reviews::Approve;
use prw_types::prkey::PrKey;
use prw_types::PrNumber;
use serde_json::{json, Value};

use crate::presslane::PressLane;
use crate::runtime::AppRuntime;

pub struct MergePress;

impl MergePress {
    pub(crate) fn from_reply(status: u16, body: &Value) -> Result<String, Refusal> {
        let words = body["message"].as_str().unwrap_or_default().to_string();
        if status < 400 && body["ok"] == true {
            return Ok(words);
        }
        Err(match status {
            400 => Refusal::bad_input(words),
            403 => Refusal::forbidden(words),
            404 => Refusal::not_found(words),
            409 => Refusal::conflict(words),
            502 => Refusal::upstream(words),
            _ => Refusal::failed(words),
        })
    }

    fn key_of(one: &MergedPr) -> PrKey {
        one.repo
            .parse()
            .map_or_else(|_| PrKey::empty(one.pr), |repo| PrKey::new(repo, one.pr))
    }

    fn pr_json(one: &MergedPr) -> Value {
        let pr = (one.pr.get() != 0).then_some(one.pr.get());
        json!({"repo": one.repo, "pr": pr})
    }

    fn list_guard_key(list: &[MergedPr]) -> PrKey {
        list.first()
            .map_or_else(|| PrKey::empty(PrNumber::new(0)), Self::key_of)
    }

    pub fn approve_typed(runtime: &AppRuntime, pr: &PrKey, head: &str) -> Result<String, Refusal> {
        let request = json!({"repo": pr.repo(), "pr": pr.number().get(), "head": head});
        let lane = PressLane::on(runtime);
        let reply = lane.guarded(pr, || Self::approve(&lane, &request));
        let message = Self::from_reply(reply.0, &reply.1)?;
        runtime.nudge();
        Ok(message)
    }

    pub fn wait_set_typed(runtime: &AppRuntime, wait: &WaitSet) -> Result<String, Refusal> {
        let pr = (wait.pr.number().get() != 0).then_some(wait.pr.number().get());
        let request = json!({
            "repo": wait.pr.repo(),
            "pr": pr,
            "who": wait.who,
            "what": wait.what,
            "link": wait.link,
            "story": wait.story,
        });
        let lane = PressLane::on(runtime);
        let reply = lane.guarded(&wait.pr, || {
            lane.write(move |ctx| Waits::press_set(ctx, &request))
                .unwrap_or_else(PressLane::crashed)
        });
        let message = Self::from_reply(reply.0, &reply.1)?;
        runtime.nudge();
        Ok(message)
    }

    pub fn wait_clear_typed(
        runtime: &AppRuntime,
        pr: &PrKey,
        ticket: &str,
    ) -> Result<String, Refusal> {
        let request = json!({"repo": pr.repo(), "pr": pr.number().get(), "ticket": ticket});
        let lane = PressLane::on(runtime);
        let reply = lane.guarded(pr, || {
            lane.write(move |ctx| Waits::press_clear(ctx, &request))
                .unwrap_or_else(PressLane::crashed)
        });
        let message = Self::from_reply(reply.0, &reply.1)?;
        runtime.wake_watcher();
        runtime.nudge();
        Ok(message)
    }

    pub fn wait_after_clear_typed(runtime: &AppRuntime, pr: &PrKey) -> Result<String, Refusal> {
        let request = json!({"repo": pr.repo(), "pr": pr.number().get()});
        let lane = PressLane::on(runtime);
        let reply = lane.guarded(pr, || {
            lane.write(move |ctx| Waits::press_after_clear(ctx, &request))
                .unwrap_or_else(PressLane::crashed)
        });
        let message = Self::from_reply(reply.0, &reply.1)?;
        runtime.nudge();
        Ok(message)
    }

    pub fn wait_met_typed(runtime: &AppRuntime, pr: &PrKey, n: usize) -> Result<String, Refusal> {
        let request = json!({"repo": pr.repo(), "pr": pr.number().get(), "n": n});
        let lane = PressLane::on(runtime);
        let reply = lane.guarded(pr, || {
            lane.write(move |ctx| Waits::press_met(ctx, &request))
                .unwrap_or_else(PressLane::crashed)
        });
        let message = Self::from_reply(reply.0, &reply.1)?;
        runtime.nudge();
        Ok(message)
    }

    pub fn merged_branches_typed(
        runtime: &AppRuntime,
        list: &[MergedPr],
    ) -> Result<MergedBranchesDone, MergedBranchesRefused> {
        let lane = PressLane::on(runtime);
        let prs: Vec<Value> = list.iter().map(Self::pr_json).collect();
        let request = json!({"prs": prs});
        let reply = lane.guarded(&Self::list_guard_key(list), || {
            let parts = &*lane.runtime.parts;
            Branch::branches_with(&request, parts.host_or(), &mut |branch, key| {
                Self::delete(&lane, branch, key)
            })
        });
        let results: Vec<MergedBranchResult> =
            serde_json::from_value(reply.1["results"].clone()).unwrap_or_default();
        match Self::from_reply(reply.0, &reply.1) {
            Ok(message) => {
                runtime.nudge();
                Ok(MergedBranchesDone { message, results })
            }
            Err(refusal) => Err(MergedBranchesRefused { refusal, results }),
        }
    }

    pub fn merged_press_typed(
        runtime: &AppRuntime,
        press: &MergedPress,
    ) -> Result<String, Refusal> {
        let lane = PressLane::on(runtime);
        if let MergedPress::Branches(list) = press {
            return Self::merged_branches_typed(runtime, list)
                .map(|done| done.message)
                .map_err(|err| err.refusal);
        }
        let reply = match press {
            MergedPress::Remove(one) => {
                let request = Self::pr_json(one);
                lane.guarded(&Self::key_of(one), || {
                    lane.write(move |ctx| Branch::remove(ctx, &request))
                        .unwrap_or_else(PressLane::crashed)
                })
            }
            MergedPress::Branch(one) => {
                let request = Self::pr_json(one);
                lane.guarded(&Self::key_of(one), || {
                    let parts = &*lane.runtime.parts;
                    Branch::branch_with(&request, parts.host_or(), &mut |branch, key| {
                        Self::delete(&lane, branch, key)
                    })
                })
            }
            MergedPress::Clear(list) => {
                let prs: Vec<Value> = list.iter().map(Self::pr_json).collect();
                let request = json!({"prs": prs});
                lane.guarded(&Self::list_guard_key(list), || {
                    lane.write(move |ctx| Branch::clear(ctx, &request))
                        .unwrap_or_else(PressLane::crashed)
                })
            }
            MergedPress::Branches(_) => unreachable!(),
            MergedPress::Hand(one, step, ticked) => {
                let request =
                    json!({"repo": one.repo, "pr": one.pr, "step": step, "ticked": ticked});
                lane.guarded(&Self::key_of(one), || {
                    lane.write(move |ctx| Hand::tick(ctx, &request))
                        .unwrap_or_else(PressLane::crashed)
                })
            }
        };
        let message = Self::from_reply(reply.0, &reply.1)?;
        runtime.nudge();
        Ok(message)
    }

    fn approve(lane: &PressLane, request: &Value) -> (u16, Value) {
        let runtime = lane.runtime;
        let parts = &*runtime.parts;
        let approve = Approve::of(&runtime.state_dir, parts.host_or())
            .with_resolve_login(parts.host().is_some());
        let asked = match lane.read(|ctx| approve.ask(ctx, request)) {
            Ok(Ok(asked)) => asked,
            Ok(Err(answer)) => return answer,
            Err(why) => return PressLane::crashed(why),
        };
        let taken = lane.write(move |ctx| Approve::take(ctx, &asked).map(|taken| (asked, taken)));
        let (asked, taken) = match taken {
            Ok(Ok(both)) => both,
            Ok(Err(answer)) => return answer,
            Err(why) => return PressLane::crashed(why),
        };
        match approve.land(&asked) {
            None => Approve::approved(&asked),
            Some(refused) => lane
                .write(move |ctx| Approve::put_back(ctx, &asked, &taken, &refused))
                .unwrap_or_else(PressLane::crashed),
        }
    }

    fn delete(lane: &PressLane, branch: &Branch, key: &str) -> (u16, Value) {
        let asked = key.to_string();
        let deleting = match lane.read(|ctx| Branch::plan(ctx, &asked)) {
            Ok(Ok(deleting)) => deleting,
            Ok(Err(answer)) => return answer,
            Err(why) => return PressLane::crashed(why),
        };
        let verdict = match branch.call(&deleting) {
            Verdict::Stop(answer) => return answer,
            verdict => verdict,
        };
        lane.write(move |ctx| Branch::keep_deleted(ctx, &deleting, verdict))
            .unwrap_or_else(PressLane::crashed)
    }
}
