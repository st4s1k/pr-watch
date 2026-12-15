use crate::digscard::DigsCard;
use crate::notes;
use crate::panes::DevCard;
use crate::read;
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
        let open_errors = read::errors(&board.read).ok().map_or(0, |errors| {
            errors
                .rows
                .iter()
                .filter(|row| !row.status.finished() && row.status != Status::Watching)
                .count()
                + errors.bad.len()
        });
        if open_errors > 0 {
            return Self::new(open_errors, Tone::Red, "Build alerts".into());
        }
        let unread = notes::unread_count(board);
        Self::new(unread, Tone::Amber, "Build alerts".into())
    }

    fn activity(board: &Board) -> Option<Self> {
        let stopped_runners = read::lanes(&board.read)
            .into_iter()
            .filter(|lane| {
                lane.runner
                    .as_ref()
                    .is_ok_and(|runner| !runner.running && runner.stopped.is_some())
            })
            .count();
        let jobs = read::jobs(&board.read);
        let failed_jobs = jobs
            .iter()
            .filter(|job| job.last_tone == LastTone::Bad)
            .count();
        let sessions = read::sessions(&board.read);
        let bad_sessions = sessions.cleanup.len() + sessions.bad.len();
        let faults = stopped_runners + failed_jobs + bad_sessions;
        if faults > 0 {
            return Self::new(faults, Tone::Red, "Build activity".into());
        }
        if !sessions.runner.is_empty() {
            return Self::new(sessions.runner.len(), Tone::Muted, "Build activity".into());
        }
        let running_jobs = jobs.iter().filter(|job| job.running).count();
        Self::new(running_jobs, Tone::Muted, "Build activity".into())
    }

    fn lanes(board: &Board) -> Option<Self> {
        let count: usize = read::lanes(&board.read)
            .into_iter()
            .map(|lane| lane.parked.rows.len())
            .sum();
        Self::new(count, Tone::Red, "Lanes parked".into())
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
            return Self::new(waiting, Tone::Amber, "Topics waiting".into());
        }
        let digs = DigsCard::running_count(board);
        Self::new(digs, Tone::Muted, "Digs running".into())
    }
}

#[cfg(test)]
#[path = "tests/badges.rs"]
mod tests;
