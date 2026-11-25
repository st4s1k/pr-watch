// "Needs your answer" (the list /progress prints): what is parked and waits on you. A list that cannot be read is an
// Err with its reason, counted in the header. The groom asks nothing (the maintainer, 2026-11-08), so it has no row here.
use super::items::Listed;
use super::parked::{waits_on_you, ParkedRow};
use serde::{Deserialize, Serialize};

/// One line of "Needs your answer": a parked item, its lane, title and why
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Need {
    pub lane: String,
    pub title: String,
    pub why: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Waiting {
    pub needs: Result<Vec<Need>, String>,
}

impl Default for Waiting {
    fn default() -> Self {
        Waiting { needs: Ok(vec![]) }
    }
}

impl Waiting {
    /// The lines for the header's "N not read": each row that failed
    pub fn unread(&self) -> Vec<String> {
        self.needs
            .as_ref()
            .err()
            .map(|why| format!("Waiting's Needs: {why}"))
            .into_iter()
            .collect()
    }
}

/// "Needs your answer": each lane's parked rows (the lanes' order, newest first) that wait on you: not a cut item, not one
/// that waits for the switch or for another item
fn needs(parked: &[(&str, Listed<ParkedRow>)]) -> Vec<Need> {
    let mut out = vec![];
    for (lane, listed) in parked {
        for row in listed
            .rows
            .iter()
            .filter(|r| !r.why.starts_with("cut:") && waits_on_you(&r.why))
        {
            out.push(Need {
                lane: (*lane).to_string(),
                title: row.title.clone(),
                why: row.why.clone(),
            });
        }
    }
    out
}

/// The rows of what needs the maintainer's answer; `parked` is every lane's Parked rows (parked::read)
pub fn read(parked: &[(&str, Listed<ParkedRow>)]) -> Waiting {
    Waiting {
        needs: Ok(needs(parked)),
    }
}
