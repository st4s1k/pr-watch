use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use prw_answers::history::{HistoryAnswer, HistoryPr, HistorySprint, HistoryStory, HistoryTicket};
use prw_store::claimed;
use prw_types::clock;
use prw_types::prkey::PrKey;
use serde_json::Value;

use crate::prlinks::{Link, SprintPick, NO_SPRINT};

struct KnownSprint {
    id: String,
    name: String,
    start: String,
    end: String,
    end_raw: String,
}

struct SprintPlace {
    id: String,
    name: String,
    end: String,
}

struct TicketMeta {
    title: String,
    url: String,
}

#[derive(Clone)]
struct PrEntry {
    raw_day: String,
    pr: HistoryPr,
}

#[derive(Default)]
struct TicketBucket {
    key: String,
    prs: Vec<PrEntry>,
}

impl TicketBucket {
    fn newest(&self) -> &str {
        self.prs
            .iter()
            .map(|pr| pr.raw_day.as_str())
            .max()
            .unwrap_or("")
    }

    fn sort_prs(&mut self) {
        self.prs.sort_by(|a, b| {
            b.raw_day
                .cmp(&a.raw_day)
                .then_with(|| b.pr.key.cmp(&a.pr.key))
        });
    }

    fn typed(&self, meta: &HashMap<String, TicketMeta>) -> HistoryTicket {
        let info = meta.get(&self.key);
        let prs: Vec<HistoryPr> = self.prs.iter().map(|pr| pr.pr.clone()).collect();
        HistoryTicket {
            key: self.key.clone(),
            title: info.map_or(String::new(), |one| one.title.clone()),
            url: info.map_or(String::new(), |one| one.url.clone()),
            prs,
        }
    }
}

#[derive(Default)]
struct StoryBucket {
    key: String,
    tickets: HashMap<String, TicketBucket>,
}

impl StoryBucket {
    fn count(&self) -> usize {
        self.tickets.values().map(|ticket| ticket.prs.len()).sum()
    }

    fn newest(&self) -> &str {
        self.tickets
            .values()
            .map(TicketBucket::newest)
            .max()
            .unwrap_or("")
    }

    fn typed(&mut self, meta: &HashMap<String, TicketMeta>) -> HistoryStory {
        let mut tickets: Vec<&mut TicketBucket> = self.tickets.values_mut().collect();
        for ticket in &mut tickets {
            ticket.sort_prs();
        }
        tickets.sort_by(|a, b| b.newest().cmp(a.newest()).then_with(|| a.key.cmp(&b.key)));
        let info = meta.get(&self.key);
        let count = tickets.iter().map(|ticket| ticket.prs.len()).sum::<usize>();
        let tickets: Vec<HistoryTicket> = tickets
            .into_iter()
            .map(|ticket| ticket.typed(meta))
            .collect();
        HistoryStory {
            key: self.key.clone(),
            title: info.map_or(String::new(), |one| one.title.clone()),
            url: info.map_or(String::new(), |one| one.url.clone()),
            count,
            tickets,
        }
    }
}

struct SprintBucket {
    id: String,
    name: String,
    end: String,
    active: bool,
    items: Vec<(String, String, PrEntry)>,
}

impl SprintBucket {
    fn order(&self, other: &Self) -> Ordering {
        let rank = |one: &Self| {
            if one.active {
                0
            } else if one.id == "none" {
                2
            } else {
                1
            }
        };
        rank(self).cmp(&rank(other)).then_with(|| {
            if self.active {
                self.end
                    .cmp(&other.end)
                    .then_with(|| self.id.cmp(&other.id))
            } else if self.id == "none" {
                Ordering::Equal
            } else {
                other
                    .end
                    .cmp(&self.end)
                    .then_with(|| other.name.cmp(&self.name))
                    .then_with(|| self.id.cmp(&other.id))
            }
        })
    }

    fn when(&self) -> String {
        if self.id == "none" {
            return String::new();
        }
        let prefix = if self.active { "ends" } else { "ended" };
        clock::weekday(&self.end).map_or_else(String::new, |day| format!("{prefix} {day}"))
    }

    fn typed(&mut self, meta: &HashMap<String, TicketMeta>) -> HistorySprint {
        let mut story_keys: HashSet<String> = HashSet::new();
        for (_, story, _) in &self.items {
            if !story.is_empty() {
                story_keys.insert(story.clone());
            }
        }
        let mut stories: HashMap<String, StoryBucket> = HashMap::new();
        let mut tickets: HashMap<String, TicketBucket> = HashMap::new();
        let mut prs: Vec<PrEntry> = Vec::new();
        for (ticket, story, pr) in self.items.drain(..) {
            if !story.is_empty() {
                let story_bucket = stories.entry(story.clone()).or_insert_with(|| StoryBucket {
                    key: story,
                    tickets: HashMap::new(),
                });
                story_bucket
                    .tickets
                    .entry(ticket.clone())
                    .or_insert_with(|| TicketBucket {
                        key: ticket,
                        prs: Vec::new(),
                    })
                    .prs
                    .push(pr);
            } else if !ticket.is_empty() && story_keys.contains(&ticket) {
                let story_bucket = stories
                    .entry(ticket.clone())
                    .or_insert_with(|| StoryBucket {
                        key: ticket.clone(),
                        tickets: HashMap::new(),
                    });
                story_bucket
                    .tickets
                    .entry(ticket.clone())
                    .or_insert_with(|| TicketBucket {
                        key: ticket,
                        prs: Vec::new(),
                    })
                    .prs
                    .push(pr);
            } else if !ticket.is_empty() {
                tickets
                    .entry(ticket.clone())
                    .or_insert_with(|| TicketBucket {
                        key: ticket,
                        prs: Vec::new(),
                    })
                    .prs
                    .push(pr);
            } else {
                prs.push(pr);
            }
        }
        let mut story_list: Vec<StoryBucket> = stories.into_values().collect();
        story_list.sort_by(|a, b| b.newest().cmp(a.newest()).then_with(|| a.key.cmp(&b.key)));
        let story_count: usize = story_list.iter().map(StoryBucket::count).sum();
        let stories: Vec<HistoryStory> = story_list
            .iter_mut()
            .map(|story| story.typed(meta))
            .collect();

        let mut ticket_list: Vec<TicketBucket> = tickets.into_values().collect();
        for ticket in &mut ticket_list {
            ticket.sort_prs();
        }
        ticket_list.sort_by(|a, b| b.newest().cmp(a.newest()).then_with(|| a.key.cmp(&b.key)));
        let ticket_count: usize = ticket_list.iter().map(|t| t.prs.len()).sum();
        let tickets: Vec<HistoryTicket> = ticket_list.iter().map(|t| t.typed(meta)).collect();

        prs.sort_by(|a, b| {
            b.raw_day
                .cmp(&a.raw_day)
                .then_with(|| b.pr.key.cmp(&a.pr.key))
        });
        let pr_count = prs.len();
        let prs: Vec<HistoryPr> = prs.into_iter().map(|pr| pr.pr).collect();
        let count = story_count + ticket_count + pr_count;
        HistorySprint {
            id: self.id.clone(),
            name: self.name.clone(),
            active: self.active,
            when: self.when(),
            count,
            stories,
            tickets,
            prs,
        }
    }
}

pub struct HistoryGroups;

impl HistoryGroups {
    pub fn typed(
        found: &Value,
        links: &[Link],
        read: Option<&Value>,
        open_keys: &HashSet<String>,
        now: i64,
    ) -> HistoryAnswer {
        let searched = found["at"].as_object().is_some_and(|at| !at.is_empty());
        let link_map: HashMap<&str, &Link> =
            links.iter().map(|link| (link.pr.as_str(), link)).collect();
        let (active_ids, meta, rows) = Self::read_info(read);
        let known = Self::known_sprints(read, links);
        let mut sprints: HashMap<String, SprintBucket> = HashMap::new();
        let mut total = 0usize;

        for pr in found["prs"].as_array().into_iter().flatten() {
            let Some(key) = pr["key"].as_str().filter(|k| !k.is_empty()) else {
                continue;
            };
            if Self::is_open(open_keys, key) {
                continue;
            }
            let link = link_map.get(key).copied();
            let ticket = link.map_or("", |one| one.ticket.as_str());
            let row = (!ticket.is_empty())
                .then(|| rows.get(ticket).copied())
                .flatten();
            let story = link
                .map(|one| one.story.as_str())
                .filter(|s| !s.is_empty())
                .or_else(|| row.and_then(claimed::story_in))
                .unwrap_or("");
            let story_row = (!story.is_empty())
                .then(|| rows.get(story).copied())
                .flatten();
            let sprint_val = link
                .map(|one| one.sprint.as_str())
                .filter(|s| !s.is_empty() && *s != NO_SPRINT)
                .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
                .or_else(|| row.and_then(SprintPick::of))
                .or_else(|| story_row.and_then(SprintPick::of));
            let place = match sprint_val
                .as_ref()
                .map(|sprint| (Self::sprint_id(sprint), sprint))
                .filter(|(id, _)| !id.is_empty())
            {
                Some((id, sprint)) => SprintPlace {
                    name: sprint["name"].as_str().unwrap_or(&id).to_string(),
                    end: sprint["end"].as_str().unwrap_or("").to_string(),
                    id,
                },
                None => match Self::sprint_by_day(&known, pr["day"].as_str().unwrap_or("")) {
                    Some(sprint) => SprintPlace {
                        id: sprint.id.clone(),
                        name: sprint.name.clone(),
                        end: sprint.end_raw.clone(),
                    },
                    None => SprintPlace {
                        id: "none".to_string(),
                        name: "No sprint".to_string(),
                        end: String::new(),
                    },
                },
            };
            let active = place.id != "none" && active_ids.contains(&place.id);
            let entry = Self::pr_entry(key, pr, now);
            total += 1;
            sprints
                .entry(place.id.clone())
                .or_insert_with(|| SprintBucket {
                    id: place.id,
                    name: place.name,
                    end: place.end,
                    active,
                    items: Vec::new(),
                })
                .items
                .push((ticket.to_string(), story.to_string(), entry));
        }

        let mut list: Vec<SprintBucket> = sprints.into_values().collect();
        list.sort_by(SprintBucket::order);
        let sprints: Vec<HistorySprint> = list.iter_mut().map(|s| s.typed(&meta)).collect();
        HistoryAnswer {
            searched,
            count: total,
            sprints,
        }
    }

    pub fn of(
        found: &Value,
        links: &[Link],
        read: Option<&Value>,
        open_keys: &HashSet<String>,
        now: i64,
    ) -> Value {
        serde_json::to_value(Self::typed(found, links, read, open_keys, now)).unwrap_or(Value::Null)
    }

    fn is_open(open_keys: &HashSet<String>, key: &str) -> bool {
        if open_keys.contains(key) {
            return true;
        }
        let (repo, number) = PrKey::parts_of(key);
        let short = format!("{}#{number}", repo.rsplit('/').next().unwrap_or(repo));
        open_keys.contains(&short)
    }

    fn pr_entry(key: &str, pr: &Value, now: i64) -> PrEntry {
        let (repo, number) = PrKey::parts_of(key);
        let place = format!("{} #{number}", repo.rsplit('/').next().unwrap_or(repo));
        let raw_day = pr["day"].as_str().unwrap_or("").to_string();
        let day = clock::short_date(&raw_day, now).unwrap_or_else(|| raw_day.clone());
        PrEntry {
            raw_day,
            pr: HistoryPr {
                key: key.to_string(),
                title: pr["title"].as_str().unwrap_or("").to_string(),
                state: pr["state"].as_str().unwrap_or("").to_string(),
                day,
                place,
                url: pr["url"].as_str().unwrap_or("").to_string(),
            },
        }
    }

    fn read_info(
        read: Option<&Value>,
    ) -> (
        HashSet<String>,
        HashMap<String, TicketMeta>,
        HashMap<&str, &Value>,
    ) {
        let mut active_ids = HashSet::new();
        let mut meta = HashMap::new();
        let mut rows = HashMap::new();
        let Some(read) = read else {
            return (active_ids, meta, rows);
        };
        let site = read["site"].as_str().unwrap_or("").trim_end_matches('/');
        for row in claimed::rows(read) {
            let Some(key) = row["key"].as_str().filter(|k| !k.is_empty()) else {
                continue;
            };
            rows.insert(key, row);
            if row["sprint"]["state"].as_str() == Some("active") {
                let id = Self::sprint_id(&row["sprint"]);
                if !id.is_empty() {
                    active_ids.insert(id);
                }
            }
            meta.insert(
                key.to_string(),
                TicketMeta {
                    title: row["title"].as_str().unwrap_or("").to_string(),
                    url: row["url"].as_str().unwrap_or("").to_string(),
                },
            );
            if let Some(story) = claimed::story_in(row) {
                meta.entry(story.to_string()).or_insert_with(|| {
                    let title = row["parent"]["title"].as_str().unwrap_or("").to_string();
                    let url = if site.is_empty() {
                        row["url"]
                            .as_str()
                            .and_then(|u| u.rsplit_once('/'))
                            .map_or(String::new(), |(base, _)| format!("{base}/{story}"))
                    } else {
                        format!("{site}/browse/{story}")
                    };
                    TicketMeta { title, url }
                });
            }
        }
        (active_ids, meta, rows)
    }

    fn known_sprints(read: Option<&Value>, links: &[Link]) -> Vec<KnownSprint> {
        let mut by_id: HashMap<String, KnownSprint> = HashMap::new();
        let mut record = |sprint: &Value| {
            if !sprint.is_object() {
                return;
            }
            let id = Self::sprint_id(sprint);
            if id.is_empty() || id == "none" {
                return;
            }
            let Some(start) = sprint["start"].as_str().and_then(Self::day_of) else {
                return;
            };
            let Some(end) = sprint["end"].as_str().and_then(Self::day_of) else {
                return;
            };
            if start > end {
                return;
            }
            by_id.entry(id.clone()).or_insert_with(|| KnownSprint {
                name: sprint["name"].as_str().unwrap_or(&id).to_string(),
                id,
                start: start.to_string(),
                end: end.to_string(),
                end_raw: sprint["end"].as_str().unwrap_or("").to_string(),
            });
        };
        if let Some(read) = read {
            for row in claimed::rows(read) {
                record(&row["sprint"]);
                record(&row["past"]);
            }
        }
        for link in links {
            if link.sprint.is_empty() || link.sprint == NO_SPRINT {
                continue;
            }
            if let Ok(sprint) = serde_json::from_str::<Value>(&link.sprint) {
                record(&sprint);
            }
        }
        by_id.into_values().collect()
    }

    fn day_of(raw: &str) -> Option<&str> {
        let bytes = raw.as_bytes();
        if bytes.len() < 10 {
            return None;
        }
        let ok = bytes[0..4].iter().all(u8::is_ascii_digit)
            && bytes[4] == b'-'
            && bytes[5..7].iter().all(u8::is_ascii_digit)
            && bytes[7] == b'-'
            && bytes[8..10].iter().all(u8::is_ascii_digit);
        ok.then(|| &raw[..10])
    }

    fn sprint_by_day<'a>(known: &'a [KnownSprint], pr_day: &str) -> Option<&'a KnownSprint> {
        let day = Self::day_of(pr_day)?;
        known
            .iter()
            .filter(|one| one.start.as_str() <= day && day <= one.end.as_str())
            .max_by(|a, b| {
                a.start
                    .cmp(&b.start)
                    .then_with(|| a.end.cmp(&b.end))
                    .then_with(|| a.id.cmp(&b.id))
            })
    }

    fn sprint_id(sprint: &Value) -> String {
        let id = &sprint["id"];
        if id.is_number() {
            id.to_string()
        } else {
            id.as_str()
                .filter(|s| !s.is_empty())
                .or(sprint["name"].as_str())
                .unwrap_or("")
                .to_string()
        }
    }
}

#[cfg(test)]
#[path = "tests/historygroups.rs"]
mod tests;
