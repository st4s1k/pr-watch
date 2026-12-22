use super::view::Fill;
use prw_ui::collision::Collision;
use std::collections::BTreeSet;
use std::fmt;

const SHOWN: usize = 48;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Fault {
    Overlap { first: String, second: String },
    RunsOut { text: String },
    Panicked { why: String },
}

impl Fault {
    pub fn of(collision: &Collision) -> Fault {
        match collision {
            Collision::Overlap { first, second, .. } => Fault::Overlap {
                first: Self::start(&first.text),
                second: Self::start(&second.text),
            },
            Collision::Overflow { item, .. } => Fault::RunsOut {
                text: Self::start(&item.text),
            },
        }
    }

    fn start(text: &str) -> String {
        text.chars().take(SHOWN).collect()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Place {
    pub view: &'static str,
    pub fill: Fill,
    pub width: u16,
}

impl Place {
    fn row(self, kind: &str, rest: &str) -> String {
        let Place { view, fill, width } = self;
        format!("Known::{kind}({view:?}, Fill::{fill:?}, {width}, {rest}),")
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Found {
    pub place: Place,
    pub fault: Fault,
}

impl fmt::Display for Found {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let row = match &self.fault {
            Fault::Overlap { first, second } => {
                self.place.row("overlap", &format!("{first:?}, {second:?}"))
            }
            Fault::RunsOut { text } => self.place.row("runs_out", &format!("{text:?}")),
            Fault::Panicked { why } => {
                let Place { view, fill, width } = self.place;
                format!("{view}, {fill:?}, {width} px panicked: {why}")
            }
        };
        f.write_str(&row)
    }
}

enum Faults {
    Overlap(&'static str, &'static str),
    RunsOut(&'static str),
    ManyOverlap(usize),
    ManyRunOut(usize),
}

pub struct Known {
    pub place: Place,
    faults: Faults,
}

impl fmt::Display for Known {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let row = match &self.faults {
            Faults::Overlap(first, second) => {
                self.place.row("overlap", &format!("{first:?}, {second:?}"))
            }
            Faults::RunsOut(text) => self.place.row("runs_out", &format!("{text:?}")),
            Faults::ManyOverlap(count) => self.place.row("many_overlap", &count.to_string()),
            Faults::ManyRunOut(count) => self.place.row("many_run_out", &count.to_string()),
        };
        f.write_str(&row)
    }
}

impl Known {
    const fn of(view: &'static str, fill: Fill, width: u16, faults: Faults) -> Known {
        let place = Place { view, fill, width };
        Known { place, faults }
    }

    pub const fn overlap(
        view: &'static str,
        fill: Fill,
        width: u16,
        first: &'static str,
        second: &'static str,
    ) -> Known {
        Known::of(view, fill, width, Faults::Overlap(first, second))
    }

    pub const fn runs_out(view: &'static str, fill: Fill, width: u16, text: &'static str) -> Known {
        Known::of(view, fill, width, Faults::RunsOut(text))
    }

    pub const fn many_overlap(view: &'static str, fill: Fill, width: u16, count: usize) -> Known {
        Known::of(view, fill, width, Faults::ManyOverlap(count))
    }

    pub const fn many_run_out(view: &'static str, fill: Fill, width: u16, count: usize) -> Known {
        Known::of(view, fill, width, Faults::ManyRunOut(count))
    }

    fn names(&self, found: &Found) -> bool {
        self.place == found.place
            && match (&self.faults, &found.fault) {
                (Faults::Overlap(one, two), Fault::Overlap { first, second }) => {
                    first == one && second == two
                }
                (Faults::RunsOut(one), Fault::RunsOut { text }) => text == one,
                (Faults::ManyOverlap(_), Fault::Overlap { .. })
                | (Faults::ManyRunOut(_), Fault::RunsOut { .. }) => true,
                _ => false,
            }
    }

    fn recounted(&self, now: usize) -> Option<Known> {
        let faults = match self.faults {
            Faults::ManyOverlap(count) if count != now => Faults::ManyOverlap(now),
            Faults::ManyRunOut(count) if count != now => Faults::ManyRunOut(now),
            _ => return None,
        };
        Some(Known {
            place: self.place,
            faults,
        })
    }

    pub fn compare<'a>(
        known: impl IntoIterator<Item = &'a Known>,
        found: &[Found],
    ) -> Result<(), String> {
        let known: Vec<&Known> = known.into_iter().collect();
        let new: BTreeSet<String> = found
            .iter()
            .filter(|one| !known.iter().any(|row| row.names(one)))
            .map(Found::to_string)
            .collect();
        let mut gone = Vec::new();
        let mut recounted = Vec::new();
        for row in known {
            let now = found.iter().filter(|one| row.names(one)).count();
            if now == 0 {
                gone.push(row.to_string());
            } else if let Some(row) = row.recounted(now) {
                recounted.push(row.to_string());
            }
        }
        let said: Vec<String> = [
            ("new faults, as rows of KNOWN", Vec::from_iter(new)),
            ("rows of KNOWN with another count, as found now", recounted),
            ("rows of KNOWN that no longer happen, delete them", gone),
        ]
        .into_iter()
        .filter(|(_, rows)| !rows.is_empty())
        .map(|(what, rows)| format!("{} {what}:\n{}", rows.len(), rows.join("\n")))
        .collect();
        if said.is_empty() {
            Ok(())
        } else {
            Err(said.join("\n"))
        }
    }
}
