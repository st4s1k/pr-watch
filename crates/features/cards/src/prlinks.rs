use prw_core::jira::ticket::Sprint;
use prw_store::store::{params, AsRx, Db};
use prw_types::failure::Failure;
use serde_json::{json, Value};

pub const NO_SPRINT: &str = "none";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Link {
    pub pr: String,
    pub ticket: String,
    pub story: String,
    pub sprint: String,
}

pub struct SprintPick;

impl SprintPick {
    pub fn of(row: &Value) -> Option<Value> {
        if row["sprint"].is_object() && row["sprint"]["state"].as_str() == Some("active") {
            Some(row["sprint"].clone())
        } else if row["past"].is_object() {
            Some(row["past"].clone())
        } else {
            None
        }
    }

    pub fn from_sprints(sprints: &[Sprint]) -> Option<Value> {
        let mut active: Vec<&Sprint> = sprints.iter().filter(|one| one.state == "active").collect();
        active.sort_by_key(|one| one.end_date.as_deref().unwrap_or("9999").to_string());
        if let Some(first) = active.first() {
            return Some(Self::shaped(first, "active"));
        }
        sprints
            .iter()
            .filter(|one| one.state == "closed")
            .map(|one| Self::shaped(one, "closed"))
            .max_by_key(|one| one["end"].as_str().unwrap_or("").to_string())
    }

    fn shaped(sprint: &Sprint, state: &str) -> Value {
        let end = if state == "closed" {
            sprint
                .complete_date
                .as_deref()
                .or(sprint.end_date.as_deref())
        } else {
            sprint.end_date.as_deref()
        };
        json!({
            "id": sprint.id,
            "name": sprint.name,
            "state": state,
            "start": sprint.start_date,
            "end": end,
        })
    }
}

pub struct PrLinks<'a>(pub &'a Db);

impl PrLinks<'_> {
    pub fn get(&self, pr: &str) -> Result<Option<Link>, Failure> {
        self.0
            .as_rx()
            .query_opt(
                "SELECT pr, ticket, story, sprint FROM pr_links WHERE pr = ?1",
                [pr],
                |row| {
                    Ok(Link {
                        pr: row.get(0)?,
                        ticket: row.get(1)?,
                        story: row.get(2)?,
                        sprint: row.get(3)?,
                    })
                },
            )
            .map_err(Failure::from)
    }

    pub fn all(&self) -> Result<Vec<Link>, Failure> {
        self.0
            .as_rx()
            .query_map(
                "SELECT pr, ticket, story, sprint FROM pr_links ORDER BY pr",
                [],
                |row| {
                    Ok(Link {
                        pr: row.get(0)?,
                        ticket: row.get(1)?,
                        story: row.get(2)?,
                        sprint: row.get(3)?,
                    })
                },
            )
            .map_err(Failure::from)
    }

    pub fn put(&self, link: &Link) -> Result<(), Failure> {
        self.0
            .write(|tx| {
                tx.exec(
                    "INSERT OR IGNORE INTO pr_links (pr, ticket, story, sprint) VALUES (?1, ?2, ?3, ?4)",
                    params![link.pr, link.ticket, link.story, link.sprint],
                )
            })
            .map(drop)
            .map_err(Failure::from)
    }

    pub fn fill(&self, pr: &str, story: &str, sprint: &str) -> Result<(), Failure> {
        self.0
            .write(|tx| {
                tx.exec(
                    "UPDATE pr_links
                     SET story = CASE WHEN story = '' THEN ?2 ELSE story END, sprint = ?3
                     WHERE pr = ?1 AND sprint = ''",
                    params![pr, story, sprint],
                )
            })
            .map(drop)
            .map_err(Failure::from)
    }
}

#[cfg(test)]
#[path = "tests/prlinks.rs"]
mod tests;
