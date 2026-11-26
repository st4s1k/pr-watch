use super::items::Listed;
use super::parked::{waits_on_you, ParkedRow};
use serde::{Deserialize, Serialize};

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
    pub fn unread(&self) -> Vec<String> {
        self.needs
            .as_ref()
            .err()
            .map(|why| format!("Waiting's Needs: {why}"))
            .into_iter()
            .collect()
    }
}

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

pub fn read(parked: &[(&str, Listed<ParkedRow>)]) -> Waiting {
    Waiting {
        needs: Ok(needs(parked)),
    }
}
