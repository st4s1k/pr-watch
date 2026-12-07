use crate::loops::digs::Dig;
use crate::notes;
use crate::panes::DevCard;
use crate::read;
use crate::reader::errors::{ErrorRow, Status};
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
            DevCard::BuildErrors => Self::errors(board),
            DevCard::Runners => Self::runners(board),
            DevCard::Lanes => Self::lanes(board),
            DevCard::Topics => Self::topics(board),
            DevCard::Digs => Self::digs(board),
            DevCard::BuildSessions => Self::sessions(board),
            DevCard::BuildNotifications => Self::notifications(board),
            DevCard::Jobs => Self::jobs(board),
            DevCard::BuildUsage | DevCard::BuildSettings | DevCard::Sources | DevCard::Released => {
                None
            }
        }
    }

    fn errors(board: &Board) -> Option<Self> {
        let errors = read::errors(&board.read).ok()?;
        let mut count = 0usize;
        let mut worst = 0u8;
        for row in &errors.rows {
            if !row.status.finished() && row.status != Status::Watching {
                count += 1;
                worst = worst.max(Self::severity_rank(row));
            }
        }
        let tone = match worst {
            3 => Tone::Red,
            2 => Tone::Amber,
            _ => Tone::Muted,
        };
        Self::new(count, tone, format!("Build errors: {count} open"))
    }

    fn severity_rank(row: &ErrorRow) -> u8 {
        match row.severity.to_ascii_lowercase().as_str() {
            "critical" | "error" => 3,
            "warning" => 2,
            _ => 1,
        }
    }

    fn runners(board: &Board) -> Option<Self> {
        let count = read::lanes(&board.read)
            .into_iter()
            .filter(|lane| {
                lane.runner
                    .as_ref()
                    .is_ok_and(|runner| !runner.running && runner.stopped.is_some())
            })
            .count();
        Self::new(count, Tone::Red, format!("Runners: {count} stopped"))
    }

    fn lanes(board: &Board) -> Option<Self> {
        let count: usize = read::lanes(&board.read)
            .into_iter()
            .map(|lane| lane.parked.rows.len())
            .sum();
        Self::new(count, Tone::Red, format!("Lanes: {count} parked"))
    }

    fn topics(board: &Board) -> Option<Self> {
        let count = board
            .topics
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .filter(|topic| topics::state_word(&topic.state) == "waiting")
            .count();
        Self::new(count, Tone::Amber, format!("Topics: {count} waiting"))
    }

    fn digs(board: &Board) -> Option<Self> {
        let count = board
            .digs
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .filter(|dig| dig.state == Dig::RUNNING)
            .count();
        Self::new(count, Tone::Muted, format!("Digs: {count} running"))
    }

    fn sessions(board: &Board) -> Option<Self> {
        let sessions = read::sessions(&board.read);
        let bad = sessions.cleanup.len() + sessions.bad.len();
        if bad > 0 {
            return Self::new(bad, Tone::Red, format!("Build sessions: {bad}"));
        }
        let running = sessions.runner.len();
        Self::new(running, Tone::Muted, format!("Build sessions: {running}"))
    }

    fn notifications(board: &Board) -> Option<Self> {
        let count = notes::unread_count(board);
        Self::new(
            count,
            Tone::Amber,
            format!("Build notifications: {count} unread"),
        )
    }

    fn jobs(board: &Board) -> Option<Self> {
        let jobs = read::jobs(&board.read);
        let failed = jobs
            .iter()
            .filter(|job| job.last_tone == LastTone::Bad)
            .count();
        if failed > 0 {
            return Self::new(failed, Tone::Red, format!("Jobs: {failed} failed"));
        }
        let running = jobs.iter().filter(|job| job.running).count();
        Self::new(running, Tone::Muted, format!("Jobs: {running} running"))
    }
}
