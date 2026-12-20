use std::collections::HashMap;

use prw_core::config::Settings;
use prw_pr::mainred::Main;
use prw_pr::picture::Picture;
use prw_pr::pictures::MERGED_NOTE;
use prw_store::claimed::story_in;
use prw_store::door::LEFT_BY_HAND;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::lefthand::LeftByHand;
use crate::localwork::LocalWork;
use crate::mover::REOPENED;
use crate::moves::Moves;
use crate::path;
use crate::points;
use crate::prs::Pr;
use crate::read;
use crate::rules::dev::Dev;
use crate::rules::known::Known;
use crate::rules::part::Part;
use crate::rules::partreading::{Ended, Hand, PartReading};
use crate::rules::pull::Pull;
use crate::rules::pullstate::PullState;
use crate::rules::storyfacts::StoryFacts;
use crate::step::Step;
use crate::steps::Steps;
use crate::testing::Testing;
use crate::ticket::Ticket;

const SETTLE: i64 = 60;

pub(crate) struct FactsOf<'a> {
    pub state_dir: &'a StateDir,
    pub conn: &'a Db,
    pub data: &'a Value,
    pub prs: &'a HashMap<String, Vec<Pr>>,
    pub before: Option<&'a StoryFacts>,
    pub named: &'a [String],
}

fn short(sha: &str) -> String {
    sha.chars().take(7).collect()
}

impl FactsOf<'_> {
    fn noted(&self, key: &str) -> Option<String> {
        keep::Keep::on(self.conn)
            .note_get(MERGED_NOTE, key)
            .ok()
            .flatten()
    }

    fn left_note(&self, key: &str) -> bool {
        keep::Keep::on(self.conn)
            .note_get(LEFT_BY_HAND, key)
            .ok()
            .flatten()
            .is_some()
    }

    fn handed(&self, status: &str) -> bool {
        let wanted = path::plain(status);
        let story = Moves {
            state_dir: self.state_dir,
        }
        .rows()
        .into_iter()
        .find(|(point, _)| *point == "story")
        .and_then(|(_, (status, _))| status);
        story.is_some_and(|one| path::plain(&one) == wanted)
            || Testing::given(self.state_dir)
                .iter()
                .any(|one| path::plain(one) == wanted)
    }

    fn part(&self, row: &Value, prs: &HashMap<String, Vec<Pr>>) -> Option<Part> {
        let key = row["key"].as_str()?;
        let text = |name: &str| row[name].as_str().unwrap_or_default().to_string();
        let mine = row["mine"] == true;
        let ours = prs.get(key);
        let status = text("status");
        let noted = self.noted(key).is_some();
        let no_pull = !noted && ours.is_none_or(Vec::is_empty);
        let left = mine
            && (LeftByHand::left(self.state_dir, self.conn, key).is_some()
                || LocalWork::of(self.state_dir, key).is_some_and(|local| {
                    local.yours().is_some() && !Steps::pressed(self.conn, key)
                }));
        let step = Ticket::of(self.conn, key).step().filter(|_| mine);
        let (at_hand, moved_on) = match step {
            Some(Step::Local) => (no_pull, false),
            Some(Step::MovingJira | Step::YourCall) => (false, no_pull && !left),
            Some(Step::Done) => (false, true),
            _ => (false, false),
        };
        let hand = Hand {
            kept_note: mine && self.left_note(key),
            left: at_hand || left,
            step_done: moved_on,
        };
        let ended = Ended {
            done: read::done(row),
            finished: ours.is_some_and(|ours| points::finished(ours)),
            noted: !ours.is_some_and(|ours| ours.iter().any(Pr::open)) && noted,
        };
        let reading = PartReading {
            mine,
            reopened: path::plain(&status) == path::plain(REOPENED),
            handed: mine && self.handed(&status),
            hand,
            ended,
        };
        let (by_hand, over) = (reading.by_hand(), reading.over());
        Some(Part {
            key: key.into(),
            url: text("url"),
            title: text("title"),
            assignee: text("assignee"),
            status: text("status"),
            mine,
            over,
            by_hand,
        })
    }

    fn dev(&self, repo: &str, picture: &Picture, before: Option<&Pull>) -> Dev {
        let latched = before.map_or(Dev::Unknown, Pull::dev);
        let (found, _) = self.main(repo, picture);
        match (found, latched) {
            (Dev::In, _) | (Dev::Unknown, Dev::In) => Dev::In,
            (Dev::Unknown, Dev::Waits) => Dev::Waits,
            (found, _) => found,
        }
    }

    pub(crate) fn why_dev(&self, pull: &Pull) -> Option<String> {
        let PullState::Merged { .. } = pull.state else {
            return None;
        };
        let picture = self.picture(&pull.name())?;
        let (dev, why) = self.main(&pull.repo, &picture);
        Some(format!("{}: dev {dev:?}, {why}", pull.name()))
    }

    fn main(&self, repo: &str, picture: &Picture) -> (Dev, String) {
        let Some(ci) = Main::of(repo).ci(self.conn) else {
            return (Dev::Unknown, "no run of main is kept".into());
        };
        let commit = ci["commit"].as_str().unwrap_or_default();
        let merge = picture
            .merge_commit
            .as_ref()
            .map(prw_types::CommitSha::as_str)
            .unwrap_or_default();
        let same = !merge.is_empty() && commit == merge;
        let read_at = ci["readAt"].as_str().and_then(clock::parse);
        let merged_at = clock::parse(&picture.merged_at);
        let later = read_at
            .zip(merged_at)
            .is_some_and(|(read, merged)| read >= merged + SETTLE);
        let state = ci["state"].as_str().unwrap_or_default();
        let seen = format!(
            "main is {state} on {}, read {}, merged {} on {}",
            short(commit),
            ci["readAt"].as_str().unwrap_or("never"),
            picture.merged_at,
            short(merge)
        );
        if state == "green" && same {
            (Dev::In, format!("by the same commit: {seen}"))
        } else if state == "green" && later {
            (Dev::In, format!("by a later green run: {seen}"))
        } else if (state == "running" || state == "red") && same {
            (Dev::Waits, format!("the run of the merge commit: {seen}"))
        } else {
            (Dev::Unknown, format!("no fact: {seen}"))
        }
    }

    fn pull_of(&self, key: &str, ticket: &str, picture: &Picture) -> Option<Pull> {
        let named: PrKey = key.parse().ok()?;
        let repo = Settings::of(self.state_dir).repo(&named.repo_name()?)?;
        let before = self.before.and_then(|facts| {
            facts
                .pulls
                .iter()
                .find(|one| one.is(repo.name.as_str(), named.number().get()))
        });
        let name = repo.name.to_string();
        let state = if picture.merged {
            let sha = picture
                .merge_commit
                .as_ref()
                .map(|sha| short(sha.as_str()))
                .unwrap_or_default();
            PullState::Merged {
                sha,
                dev: self.dev(&name, picture, before),
            }
        } else if picture.closed {
            PullState::Closed
        } else if picture.flags.draft {
            PullState::Draft
        } else {
            PullState::Open
        };
        Some(Pull {
            slug: repo.repo.to_string(),
            url: repo.pr_url(named.number()),
            number: named.number(),
            repo: name,
            ticket: ticket.into(),
            title: picture.title.clone(),
            state,
            mine: picture.mine,
        })
    }

    fn picture(&self, key: &str) -> Option<Picture> {
        let text = keep::Keep::on(self.conn)
            .picture(prw_pr::engine::PR, key)
            .ok()
            .flatten()?;
        serde_json::from_str(&text).ok()
    }

    fn pulls(&self, tickets: &[&str], prs: &HashMap<String, Vec<Pr>>) -> Vec<Pull> {
        let mut found: Vec<Pull> = Vec::new();
        let mut add = |pull: Option<Pull>| {
            if let Some(pull) = pull {
                if !found
                    .iter()
                    .any(|one| one.is(&pull.repo, pull.number.get()))
                {
                    found.push(pull);
                }
            }
        };
        for ticket in tickets {
            for pr in prs.get(*ticket).into_iter().flatten() {
                let key = pr.key();
                add(self
                    .picture(&key)
                    .and_then(|picture| self.pull_of(&key, ticket, &picture)));
            }
            if let Some(key) = self.noted(ticket) {
                let state = PullState::Merged {
                    sha: String::new(),
                    dev: Dev::Unknown,
                };
                let pull = self.pull_of(&key, ticket, &Picture::default());
                add(pull.map(|pull| Pull {
                    title: String::new(),
                    state,
                    mine: true,
                    ..pull
                }));
            }
        }
        for key in self.named {
            let Some(picture) = self.picture(key) else {
                continue;
            };
            let belongs = picture
                .ticket
                .as_ref()
                .is_some_and(|ticket| tickets.iter().any(|one| *one == ticket.as_str()));
            if belongs {
                let ticket = picture.ticket.as_ref().map(ToString::to_string);
                add(self.pull_of(key, &ticket.unwrap_or_default(), &picture));
            }
        }
        found.sort_by(|a, b| (&a.repo, a.number).cmp(&(&b.repo, b.number)));
        found
    }

    pub(crate) fn story(&self, story: &str) -> Option<StoryFacts> {
        let rows = read::all(self.data);
        let site = self.data["site"].as_str().unwrap_or_default();
        let mut subtasks: Vec<&Value> = rows
            .iter()
            .copied()
            .filter(|row| story_in(row) == Some(story))
            .collect();
        subtasks.sort_by_key(|row| row["key"].as_str().unwrap_or_default());
        let own = rows.iter().copied().find(|row| row["key"] == story);
        let parts: Vec<Part> = if subtasks.is_empty() {
            vec![self.part(own?, self.prs)?]
        } else {
            subtasks
                .iter()
                .filter_map(|row| self.part(row, self.prs))
                .collect()
        };
        let title = own
            .and_then(|row| row["title"].as_str())
            .or_else(|| {
                subtasks
                    .iter()
                    .find_map(|row| row["parent"]["title"].as_str())
            })
            .unwrap_or_default();
        let mut tickets: Vec<&str> = parts.iter().map(|part| part.key.as_str()).collect();
        if !tickets.contains(&story) {
            tickets.push(story);
        }
        let pulls = self.pulls(&tickets, self.prs);
        Some(StoryFacts {
            key: story.into(),
            url: format!("{site}/browse/{story}"),
            title: title.into(),
            parts,
            pulls,
        })
    }

    pub(crate) fn known(&self) -> Known {
        let mut statuses: Vec<String> = Testing::kept(self.conn)["names"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|name| name.as_str().map(String::from))
            .collect();
        let mut people: Vec<String> = Vec::new();
        for row in read::all(self.data) {
            statuses.extend(row["status"].as_str().map(String::from));
            people.extend(row["assignee"].as_str().map(String::from));
        }
        for part in self.before.into_iter().flat_map(|facts| &facts.parts) {
            statuses.push(part.status.clone());
            people.push(part.assignee.clone());
        }
        for list in [&mut statuses, &mut people] {
            list.retain(|word| !word.is_empty());
            list.sort();
            list.dedup();
        }
        Known { statuses, people }
    }
}

#[cfg(test)]
#[path = "tests/factsof.rs"]
mod tests;
