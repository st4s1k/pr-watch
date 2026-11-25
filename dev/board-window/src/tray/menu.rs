// The menu bar icon's words and presses, with no window or AppKit in them (the tests use this file). `Shown::of` is what the
// icon and its rows say; when it changes, the menu is made again. The words are the Runners card's and the lanes' own.
use crate::lanehead::LaneHead;
use crate::read::{holds, lanes};
use crate::rowstate::{RowState, LANES};
use serde_json::Value;

/// How the icon looks: lit while runners run, paused while all are paused by you, dim when none runs
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Lit,
    Paused,
    Dim,
}

/// What a menu item does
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
    /// The item's id in the menu, and back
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

    /// The `prw-dev run` calls of the press: the Runners card's own
    pub fn calls(&self, r: &Value) -> Vec<Vec<String>> {
        match self {
            Press::PauseAll => crate::run::cmd(&["pause"]),
            Press::ResumeAll => crate::runners::resume_calls(r),
            Press::StopAfter => crate::run::cmd(&["stop-all", "after"]),
            Press::StartAll => crate::run::cmd(&["start"]),
            _ => vec![],
        }
    }
}

/// One line of the menu, top to bottom
#[derive(Debug, PartialEq)]
pub enum Entry {
    Row(String),
    Separator,
    Item(Press, &'static str, bool), // the press, its words, whether it is on
    Sub(&'static str, Vec<(Press, &'static str)>),
}

/// What the icon and its menu show now
#[derive(Debug, PartialEq)]
pub struct Shown {
    pub look: Look,
    pub rows: Vec<String>,
    pub runs: bool,
    pub all_paused: bool,
}

impl Shown {
    pub fn of(r: &Value) -> Shown {
        let runs = holds(r).stop.is_none(); // the Runners card's own test: Stop all until a Stop holds
        let all_paused = RowState::all_paused(r);
        let look = if !runs {
            Look::Dim
        } else if all_paused {
            Look::Paused
        } else {
            Look::Lit
        };
        let rows = lanes(r)
            .iter()
            .map(|l| {
                let down = l.runner.as_ref().map_or(true, |x| !x.running);
                let words = if down {
                    RowState::of(r, l.key, &l.runner).0
                } else {
                    LaneHead::of(l, r).pill.map(|p| p.0).unwrap_or_default()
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

    /// The menu: the rows, greyed; Open; Pause or Resume all; Stop all or Start all; Quit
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
