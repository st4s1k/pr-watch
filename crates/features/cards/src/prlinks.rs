use prw_store::store::{params, AsRx, Db};
use prw_types::failure::Failure;
use serde_json::Value;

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
