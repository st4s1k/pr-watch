use crate::holds::Reason;
use crate::press::Said;

pub struct TargetSnap {
    pub repo_and_number_ok: bool,
    pub open: bool,
    pub draft: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BusyFrontChoice {
    StartBusyAction(String),
    ReturnWaitingWithQuestion { add_kept: bool },
}

pub struct PressRule;

impl PressRule {
    pub fn decide_target(snap: &TargetSnap, mine: bool, toast: &str) -> Result<(), Said> {
        if !snap.repo_and_number_ok {
            return Err(Said::no("which PR?"));
        }
        if !snap.open {
            return Err(Said::no(format!("{toast} is not an open PR")));
        }
        if snap.draft && !mine {
            return Err(Said::no(format!(
                "{toast} is a draft: nothing to review yet"
            )));
        }
        Ok(())
    }

    pub fn auto_message(on: bool) -> &'static str {
        if on {
            "Auto review on: a push or a reply starts its next review by itself"
        } else {
            "Auto review off: a new push waits for you"
        }
    }

    pub fn front_early(
        toast: &str,
        state: &str,
        latest_hold: Option<Reason>,
        holder_session: Option<&str>,
        free_workers: usize,
    ) -> Option<Said> {
        if state == "running" {
            return Some(Said::new(true, format!("{toast}: review started")));
        }
        if let Some(reason) = latest_hold {
            return Some(Said::new(
                true,
                format!("{toast}: queued, held by {}", reason.as_str()),
            ));
        }
        if let Some(id) = holder_session {
            return Some(Said::new(
                true,
                format!("{toast}: queued, waits for {id} to close"),
            ));
        }
        if free_workers > 0 {
            return Some(Said::new(true, format!("{toast}: waits at the front")));
        }
        None
    }

    pub fn decide_busy_front(
        how: &str,
        asked_how_is_null: bool,
        asked_add_is_null: bool,
        now_workers: u64,
        always_past: u64,
    ) -> BusyFrontChoice {
        if how == "wait"
            || (how != "ask" && !asked_how_is_null && !(how == "add" && now_workers >= always_past))
        {
            BusyFrontChoice::StartBusyAction(how.to_string())
        } else {
            BusyFrontChoice::ReturnWaitingWithQuestion {
                add_kept: how == "add" && !asked_add_is_null,
            }
        }
    }

    pub fn decide_stop(state: &str, toast: &str) -> Result<bool, Said> {
        match state {
            "queued" => Ok(true),
            "running" | "paused" | "ending" => Ok(false),
            _ => Err(Said::no(format!("{toast}: no review to stop"))),
        }
    }
}

#[cfg(test)]
#[path = "tests/press.rs"]
mod tests;
