// The Waiting card's two rows, read from files (the item "The devboard reads Parked, Later and the Waiting card itself
// in Rust", the read in Rust, part 2): the inbox's items to apply (dev/inbox/*.item). A row that cannot be read is an Err with its reason, drawn in red
// and counted in the header. And `needs`, "Needs your answer" (part 3; the list /progress prints): what is parked and waits
// on you. The groom asks nothing (the maintainer, 2026-11-08), so it has no row here.
use crate::error::IoAt;
use crate::Error;
use super::items::Listed;
use super::parked::{waits_on_you, ParkedRow};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

/// One line of "Needs your answer": a parked item, its lane, title and why
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Need {
    pub lane: String,
    pub title: String,
    pub why: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Waiting {
    pub inbox: Result<usize, String>,
    pub needs: Result<Vec<Need>, String>,
}

impl Default for Waiting {
    fn default() -> Self {
        Waiting { inbox: Ok(0), needs: Ok(vec![]) }
    }
}

impl Waiting {
    /// The lines for the header's "N not read": each row that failed
    pub fn unread(&self) -> Vec<String> {
        let rows = [
            ("Inbox", self.inbox.as_ref().err()),
            ("Needs", self.needs.as_ref().err()),
        ];
        rows.into_iter().filter_map(|(name, why)| Some(format!("Waiting's {name}: {why}", why = why?))).collect()
    }
}

/// How many *.item files wait in dev/inbox (a missing folder is none)
fn inbox(tools: &Path) -> Result<usize, Error> {
    match fs::read_dir(tools.join("inbox")) {
        Ok(entries) => {
            let names = entries.filter_map(|e| e.ok()?.file_name().into_string().ok());
            Ok(names.filter(|n| n.ends_with(".item") && !n.starts_with('.')).count())
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(0),
        Err(e) => Err(e).at("inbox: cannot list"),
    }
}

/// "Needs your answer": each lane's parked rows (the lanes' order, newest first) that wait on you: not a cut item, not one
/// that waits for the switch or for another item
fn needs(parked: &[(&str, Listed<ParkedRow>)]) -> Vec<Need> {
    let mut out = vec![];
    for (lane, listed) in parked {
        for row in listed.rows.iter().filter(|r| !r.why.starts_with("cut:") && waits_on_you(&r.why)) {
            out.push(Need { lane: (*lane).to_string(), title: row.title.clone(), why: row.why.clone() });
        }
    }
    out
}

/// The Waiting card's rows; `parked` is every lane's Parked rows (parked::read)
pub fn read(tools: &Path, parked: &[(&str, Listed<ParkedRow>)]) -> Waiting {
    Waiting { inbox: inbox(tools).map_err(|why| why.to_string()), needs: Ok(needs(parked)) }
}
