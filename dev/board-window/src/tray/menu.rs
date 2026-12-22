use crate::lanehead::LaneHead;
use crate::rowstate::RowState;
use crate::snapshot::Snapshot;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Lit,
    Paused,
    Dim,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Open,
    PauseAll,
    ResumeAll,
    StopNow,
    StopAfter,
    StartAll,
    Quit,
}

impl Press {
    pub fn id(self) -> &'static str {
        match self {
            Press::Open => "open",
            Press::PauseAll => "pause-all",
            Press::ResumeAll => "resume-all",
            Press::StopNow => "stop-now",
            Press::StopAfter => "stop-after",
            Press::StartAll => "start-all",
            Press::Quit => "quit",
        }
    }

    pub fn from_id(id: &str) -> Option<Press> {
        [
            Press::Open,
            Press::PauseAll,
            Press::ResumeAll,
            Press::StopNow,
            Press::StopAfter,
            Press::StartAll,
            Press::Quit,
        ]
        .into_iter()
        .find(|p| p.id() == id)
    }

    pub fn calls(&self, snap: &Snapshot) -> Vec<Vec<String>> {
        match self {
            Press::PauseAll => crate::run::cmd(&["pause"]),
            Press::ResumeAll => crate::runners::resume_calls(snap),
            Press::StopAfter => crate::run::cmd(&["stop-all", "after"]),
            Press::StartAll => crate::run::cmd(&["start"]),
            _ => vec![],
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Entry {
    Row(String),
    Separator,
    Item(Press, &'static str, bool),
    Sub(&'static str, Vec<(Press, &'static str)>),
}

#[derive(Debug, PartialEq)]
pub struct Shown {
    pub look: Look,
    pub rows: Vec<String>,
    pub runs: bool,
    pub all_paused: bool,
}

impl Shown {
    pub fn of(snap: &Snapshot) -> Shown {
        let runs = snap.holds.stop.is_none();
        let all_paused = RowState::all_paused(snap);
        let look = if !runs {
            Look::Dim
        } else if all_paused {
            Look::Paused
        } else {
            Look::Lit
        };
        let rows = snap
            .lanes
            .iter()
            .map(|l| {
                let down = l.runner.as_ref().map_or(true, |x| !x.running);
                let words = if down {
                    RowState::of(snap, l.key, &l.runner).0.words
                } else {
                    LaneHead::of(l, snap).pill.map(|p| p.0).unwrap_or_default()
                };
                format!("{} · {words}", l.name)
            })
            .collect();
        Shown {
            look,
            rows,
            runs,
            all_paused,
        }
    }

    pub fn entries(&self) -> Vec<Entry> {
        let mut out: Vec<Entry> = self.rows.iter().cloned().map(Entry::Row).collect();
        out.push(Entry::Separator);
        out.push(Entry::Item(Press::Open, "Open the devboard", true));
        out.push(if self.all_paused {
            Entry::Item(Press::ResumeAll, "Resume all", self.runs)
        } else {
            Entry::Item(Press::PauseAll, "Pause all", self.runs)
        });
        out.push(if self.runs {
            Entry::Sub(
                "Stop all",
                vec![
                    (Press::StopNow, "Stop now"),
                    (Press::StopAfter, "After the current items"),
                ],
            )
        } else {
            Entry::Item(Press::StartAll, "Start all", true)
        });
        out.push(Entry::Separator);
        out.push(Entry::Item(
            Press::Quit,
            if self.runs {
                "Stop all and quit"
            } else {
                "Quit"
            },
            true,
        ));
        out
    }
}
