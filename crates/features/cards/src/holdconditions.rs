use prw_pr::condition::Condition;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_pr::pictureshelf::PictureShelf;
use prw_pr::waits::Held;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldCheckKind {
    Link,
    Command,
}

impl HoldCheckKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            HoldCheckKind::Link => "link",
            HoldCheckKind::Command => "command",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HoldCheckState {
    pub kind: HoldCheckKind,
    pub text: String,
}

impl HoldCheckState {
    pub fn json(&self) -> Value {
        json!({"kind": self.kind.as_str(), "text": self.text})
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HoldPrState {
    pub key: String,
    pub state: String,
    pub read_at: Option<String>,
    pub mine: bool,
    pub url: String,
}

impl HoldPrState {
    pub fn json(&self) -> Value {
        json!({
            "key": self.key,
            "state": self.state,
            "readAt": self.read_at,
            "mine": self.mine,
            "url": self.url,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HoldConditionStatus {
    #[default]
    YouCheck,
    Met,
    NotMet,
}

impl HoldConditionStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            HoldConditionStatus::YouCheck => "you check",
            HoldConditionStatus::Met => "met",
            HoldConditionStatus::NotMet => "not met",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HoldConditionState {
    pub text: String,
    pub check: Option<HoldCheckState>,
    pub names: Vec<HoldPrState>,
    pub status: HoldConditionStatus,
    pub by: String,
    pub at: String,
    pub gone: bool,
    pub pr: Option<HoldPrState>,
}

impl HoldConditionState {
    pub fn json(&self) -> Value {
        json!({
            "text": self.text,
            "check": self.check.as_ref().map(HoldCheckState::json),
            "names": self.names.iter().map(HoldPrState::json).collect::<Vec<_>>(),
            "status": self.status.as_str(),
            "by": self.by,
            "at": self.at,
            "gone": self.gone,
            "pr": self.pr.as_ref().map(HoldPrState::json),
        })
    }
}

pub(crate) struct HoldConditions;

impl HoldConditions {
    pub(crate) fn of(conn: &Db, held: &Held, shelf: &PictureShelf) -> Vec<HoldConditionState> {
        let Some(mark) = &held.mark else {
            return Vec::new();
        };
        mark.conditions()
            .iter()
            .map(|condition| Self::one(conn, held, shelf, condition))
            .collect()
    }

    fn one(
        conn: &Db,
        held: &Held,
        shelf: &PictureShelf,
        condition: &Condition,
    ) -> HoldConditionState {
        let check = match (condition.check.is_empty(), condition.is_link()) {
            (true, _) => None,
            (false, true) => Some(HoldCheckState {
                kind: HoldCheckKind::Link,
                text: condition.check.clone(),
            }),
            (false, false) => Some(HoldCheckState {
                kind: HoldCheckKind::Command,
                text: condition.check.clone(),
            }),
        };
        let names: Vec<HoldPrState> = condition
            .named()
            .iter()
            .map(|key| Self::pr(conn, key, Self::picture(conn, shelf, key).as_ref()))
            .collect();
        let mut said = HoldConditionState {
            text: condition.text.clone(),
            check,
            names,
            status: HoldConditionStatus::YouCheck,
            by: String::new(),
            at: String::new(),
            gone: false,
            pr: None,
        };
        if let Some(key) = &condition.pr {
            let picture = Self::picture(conn, shelf, key);
            said.pr = Some(Self::pr(conn, key, picture.as_ref()));
            if let Some(pr) = picture {
                said.status = if pr.merged {
                    HoldConditionStatus::Met
                } else {
                    HoldConditionStatus::NotMet
                };
                said.gone = !pr.merged && pr.closed;
                return said;
            }
        }
        if let Some(met) = held.met.iter().find(|met| met.text == condition.text) {
            said.status = HoldConditionStatus::Met;
            said.by.clone_from(&met.by);
            said.at.clone_from(&met.at);
        }
        said
    }

    fn picture(conn: &Db, shelf: &PictureShelf, key: &str) -> Option<Picture> {
        let mut picture = Picture::kept_on(conn, shelf, key)?;
        picture.same_heads = Picture::same_heads_of(conn, key, picture.head_str()).ok()?;
        Some(picture)
    }

    fn pr(conn: &Db, key: &str, picture: Option<&Picture>) -> HoldPrState {
        let read_at = keep::Keep::on(conn).picture_at(PR, key).ok().flatten();
        HoldPrState {
            key: key.to_string(),
            state: picture.map_or("", Self::state).to_string(),
            read_at: read_at.map(clock::stamp),
            mine: picture.is_some_and(|pr| pr.mine),
            url: String::new(),
        }
    }

    fn state(picture: &Picture) -> &'static str {
        if picture.merged {
            "merged"
        } else if picture.closed {
            "closed"
        } else if picture.approved() {
            "approved"
        } else if !picture.requested.is_empty() {
            "review needed"
        } else {
            "open"
        }
    }

    pub(crate) fn link(list: &mut [HoldConditionState], watched: &[Repo]) {
        let url = |pr: &mut HoldPrState| {
            let found = pr.key.parse::<PrKey>().ok().and_then(|key| {
                let repo = watched.iter().find(|one| one.name.as_str() == key.repo())?;
                Some(repo.pr_url(key.number()))
            });
            pr.url = found.unwrap_or_default();
        };
        for condition in list {
            if let Some(pr) = condition.pr.as_mut() {
                url(pr);
            }
            for named in &mut condition.names {
                url(named);
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/holdconditions.rs"]
mod tests;
