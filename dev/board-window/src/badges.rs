use crate::digscard::DigsCard;
use crate::notes;
use crate::panes::DevCard;
use crate::reader::errors::Status;
use crate::reader::jobclock::LastTone;
use crate::topics;
use crate::Board;
use prw_ui::theme::Tone;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabBadge {
    pub count: usize,
    pub tone: Tone,
    pub label: String,
}

impl TabBadge {
    fn new(count: usize, tone: Tone, label: String) -> Option<Self> {
        (count > 0).then_some(Self { count, tone, label })
    }

    fn count_word(count: usize, singular: &str, plural: &str) -> String {
        let word = if count == 1 { singular } else { plural };
        format!("{count} {word}")
    }

    pub fn of(card: DevCard, board: &Board) -> Option<Self> {
        match card {
            DevCard::BuildAlerts => Self::alerts(board),
            DevCard::BuildActivity => Self::activity(board),
            DevCard::Topics => Self::topics(board),
            DevCard::Lanes => Self::lanes(board),
            DevCard::BuildUsage | DevCard::BuildSettings => None,
        }
    }

    fn alerts(board: &Board) -> Option<Self> {
        let open_errors = board
            .snap
            .errors
            .as_ref()
            .as_ref()
            .ok()
            .map_or(0, |errors| {
                errors
                    .rows
                    .iter()
                    .filter(|row| !row.status.finished() && row.status != Status::Watching)
                    .count()
                    + errors.bad.len()
            });
        if open_errors > 0 {
            return Self::new(
                open_errors,
                Tone::Red,
                format!(
                    "Build alerts: {}",
                    Self::count_word(open_errors, "open error", "open errors")
                ),
            );
        }
        let unread = notes::unread_count(board);
        Self::new(
            unread,
            Tone::Amber,
            format!(
                "Build alerts: {}",
                Self::count_word(unread, "unread notification", "unread notifications")
            ),
        )
    }

    fn activity(board: &Board) -> Option<Self> {
        let stopped_runners = board
            .snap
            .lanes
            .iter()
            .filter(|lane| {
                lane.runner
                    .as_ref()
                    .is_ok_and(|runner| !runner.running && runner.stopped.is_some())
            })
            .count();
        let jobs = &board.snap.jobs;
        let failed_jobs = jobs
            .iter()
            .filter(|job| job.last_tone == LastTone::Bad)
            .count();
        let sessions = &board.snap.sessions;
        let bad_sessions = sessions.cleanup.len() + sessions.bad.len();
        let faults = stopped_runners + failed_jobs + bad_sessions;
        if faults > 0 {
            return Self::new(
                faults,
                Tone::Red,
                format!(
                    "Build activity: {}",
                    Self::count_word(faults, "fault", "faults")
                ),
            );
        }
        if !sessions.runner.is_empty() {
            let count = sessions.runner.len();
            return Self::new(
                count,
                Tone::Muted,
                format!(
                    "Build activity: {}",
                    Self::count_word(count, "runner session", "runner sessions")
                ),
            );
        }
        let running_jobs = jobs.iter().filter(|job| job.running).count();
        Self::new(
            running_jobs,
            Tone::Muted,
            format!(
                "Build activity: {}",
                Self::count_word(running_jobs, "running job", "running jobs")
            ),
        )
    }

    fn lanes(board: &Board) -> Option<Self> {
        let count: usize = board
            .snap
            .lanes
            .iter()
            .map(|lane| lane.parked.rows.len())
            .sum();
        Self::new(count, Tone::Red, format!("Lanes: {count} parked"))
    }

    fn topics(board: &Board) -> Option<Self> {
        let waiting = board
            .topics
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .filter(|topic| matches!(topics::state_word(&topic.state), "asking" | "waiting"))
            .count();
        if waiting > 0 {
            return Self::new(waiting, Tone::Amber, format!("Topics: {waiting} waiting"));
        }
        let digs = DigsCard::running_count(board);
        Self::new(
            digs,
            Tone::Muted,
            format!("Topics: {} running", Self::count_word(digs, "dig", "digs")),
        )
    }
}

#[cfg(test)]
#[path = "tests/badges.rs"]
mod tests;
