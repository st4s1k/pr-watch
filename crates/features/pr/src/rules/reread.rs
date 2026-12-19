use prw_core::session::Kind;
use prw_core::table::TableDef;

use crate::picture::Picture;
use crate::pr::Pr;
use crate::reread::Found;

pub struct OwnerRead {
    pub kind: Option<Kind>,
    pub alive: bool,
    pub began: bool,
}

pub struct AppRoutes {
    pub pick: bool,
    pub your_call: bool,
}

pub struct RereadSnap {
    pub pr_state: Pr,
    pub owner: OwnerRead,
    pub in_folder: Option<String>,
    pub stopped_from: Option<String>,
    pub folder_head: Option<String>,
    pub unsaved: usize,
    pub picture: Picture,
    pub routes: AppRoutes,
}

pub struct RereadRule;

impl RereadRule {
    fn short(head: &str) -> &str {
        head.get(..7).unwrap_or(head)
    }

    pub fn reread(snap: &RereadSnap, table: &TableDef) -> Found<Pr> {
        let head_full = snap.picture.head_str();
        let head = Self::short(head_full);
        let pick = snap.picture.pick();
        let mut facts = Vec::new();
        if let Some(kind) = snap.owner.kind.filter(|_| !snap.owner.alive) {
            let began = if snap.owner.began {
                ""
            } else {
                " (none started)"
            };
            facts.push(format!("no {} session lives{began}", kind.word()));
        }
        if let Some(who) = &snap.in_folder {
            facts.push(format!("{who} is in its folder"));
        }
        if let Some(from) = &snap.stopped_from {
            facts.push(if from == head_full {
                format!("a rebase is stopped there at GitHub's head {head}")
            } else {
                format!(
                    "a rebase is stopped there from {}, GitHub's head is {head}",
                    Self::short(from)
                )
            });
        }
        if snap.unsaved > 0 {
            let s = if snap.unsaved == 1 { "" } else { "s" };
            facts.push(format!("{} unsaved file{s}", snap.unsaved));
        }
        if let Some(at) = snap
            .folder_head
            .as_ref()
            .filter(|at| at.as_str() != head_full)
        {
            facts.push(format!(
                "its folder is at {}, GitHub's head is {head}",
                Self::short(at),
            ));
        }
        let word = |state: Pr| table.state(state.id()).map_or(state.id(), |def| def.word);
        if !snap.picture.sure() {
            facts.push("GitHub has not answered on conflicts yet".into());
        } else if pick != snap.pr_state {
            facts.push(format!("GitHub says {}", word(pick)));
        } else if snap.owner.kind.is_some() && !snap.owner.alive {
            facts.push(format!("GitHub still says {}", word(pick)));
        }
        let words = if facts.is_empty() {
            "the world agrees".to_string()
        } else {
            facts.join(", ")
        };
        let to = if snap.owner.alive {
            None
        } else if snap.pr_state.lost_its_change(&snap.picture) {
            Some(Pr::YourCall)
        } else if snap.picture.sure() && pick != snap.pr_state && snap.routes.pick {
            Some(pick)
        } else if snap.owner.kind.is_some() && !snap.owner.began && snap.routes.your_call {
            Some(Pr::YourCall)
        } else {
            None
        };
        Found { words, to }
    }

    pub fn before_your_call(snap: &RereadSnap, table: &TableDef) -> Found<Pr> {
        let found = Self::reread(snap, table);
        let to = match found.to {
            None if snap.owner.alive => None,
            None => Some(Pr::YourCall),
            other => other,
        };
        Found { to, ..found }
    }
}

#[cfg(test)]
#[path = "tests/reread.rs"]
mod tests;
