use prw_core::config::Settings;
use prw_pr::condition::Condition;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_pr::pictureshelf::PictureShelf;
use prw_pr::waits::Held;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::prkey::PrKey;
use serde_json::{json, Value};

pub(crate) struct HoldConditions;

impl HoldConditions {
    pub(crate) fn of(conn: &Db, held: &Held, shelf: &PictureShelf) -> Vec<Value> {
        let Some(mark) = &held.mark else {
            return Vec::new();
        };
        mark.conditions()
            .iter()
            .map(|condition| Self::one(conn, held, shelf, condition))
            .collect()
    }

    fn one(conn: &Db, held: &Held, shelf: &PictureShelf, condition: &Condition) -> Value {
        let check = match (condition.check.is_empty(), condition.is_link()) {
            (true, _) => Value::Null,
            (false, true) => json!({"kind": "link", "text": condition.check}),
            (false, false) => json!({"kind": "command", "text": condition.check}),
        };
        let names: Vec<Value> = condition
            .named()
            .iter()
            .map(|key| Self::pr(conn, key, Self::picture(conn, shelf, key).as_ref()))
            .collect();
        let mut said = json!({"text": condition.text, "check": check, "names": names,
            "status": "you check", "by": "", "at": "", "gone": false, "pr": null});
        if let Some(key) = &condition.pr {
            let picture = Self::picture(conn, shelf, key);
            said["pr"] = Self::pr(conn, key, picture.as_ref());
            if let Some(pr) = picture {
                said["status"] = json!(if pr.merged { "met" } else { "not met" });
                said["gone"] = json!(!pr.merged && pr.closed);
                return said;
            }
        }
        if let Some(met) = held.met.iter().find(|met| met.text == condition.text) {
            said["status"] = json!("met");
            said["by"] = json!(met.by);
            said["at"] = json!(met.at);
        }
        said
    }

    fn picture(conn: &Db, shelf: &PictureShelf, key: &str) -> Option<Picture> {
        let mut picture = Picture::kept_on(conn, shelf, key)?;
        picture.same_heads = Picture::same_heads_of(conn, key, picture.head_str()).ok()?;
        Some(picture)
    }

    fn pr(conn: &Db, key: &str, picture: Option<&Picture>) -> Value {
        let read_at = keep::Keep::on(conn).picture_at(PR, key).ok().flatten();
        json!({
            "key": key,
            "state": picture.map_or("", Self::state),
            "readAt": read_at.map(clock::stamp),
            "mine": picture.is_some_and(|pr| pr.mine),
            "url": "",
        })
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

    pub(crate) fn link(list: &mut [Value], settings: &Settings) {
        let watched = settings.watched();
        let url = |pr: &mut Value| {
            let found = pr["key"].as_str().and_then(|key| {
                let key = key.parse::<PrKey>().ok()?;
                let repo = watched.iter().find(|one| one.name.as_str() == key.repo())?;
                Some(repo.pr_url(key.number()))
            });
            pr["url"] = json!(found.unwrap_or_default());
        };
        for condition in list {
            if condition["pr"].is_object() {
                url(&mut condition["pr"]);
            }
            for named in condition["names"].as_array_mut().into_iter().flatten() {
                url(named);
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/holdconditions.rs"]
mod tests;
