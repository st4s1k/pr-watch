use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, FixedOffset, Utc};
use prw_core::jira::ticket::Person;
use prw_core::ticketboard::{TicketBoard, TicketScope};
use prw_types::failure::{usage, Failure, Reply};
use prw_types::TicketKey;

use crate::issue::moment;
use crate::{failure, Filing, IssueXml, Word};

const TEXT_FIELDS: [&str; 4] = [
    "description",
    "summary",
    "Acceptance Criteria",
    "environment",
];
const MOST: usize = 40;

pub(crate) struct Changes<'a> {
    board: &'a dyn TicketBoard,
    tickets: &'a Path,
    keys: Vec<TicketKey>,
    mark: bool,
}

impl Changes<'_> {
    fn seen_file(tickets: &Path) -> PathBuf {
        tickets.join(".jira-seen.json")
    }

    fn marks(tickets: &Path) -> Result<BTreeMap<String, String>, Failure> {
        let path = Self::seen_file(tickets);
        let read = match fs::read_to_string(&path) {
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
            read => read.map_err(|why| why.to_string()),
        };
        read.and_then(|text| serde_json::from_str(&text).map_err(|why| why.to_string()))
            .map_err(|why| {
                usage(format!(
                    "{} could not be read: {why}: fix it or delete it to start the marks again",
                    path.display()
                ))
            })
    }

    fn export_updated(folder: &Path, key: &str) -> Option<(DateTime<FixedOffset>, String)> {
        for entry in fs::read_dir(folder).ok()?.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Some(found) = Self::export_updated(&path, key) {
                    return Some(found);
                }
            } else if path
                .file_name()
                .is_some_and(|name| name.to_string_lossy() == format!("{key}.xml"))
            {
                let text = fs::read_to_string(&path).unwrap_or_default();
                let it = &text[text.find("<item>").unwrap_or(0)..];
                if let Some(when) = moment(IssueXml::of(it).field("updated")) {
                    return Some((when, format!("export {}", path.display())));
                }
            }
        }
        None
    }

    fn text_diff(before: &str, after: &str) -> String {
        let (old, new): (Vec<&str>, Vec<&str>) =
            (before.lines().collect(), after.lines().collect());
        let mut common = vec![vec![0usize; new.len() + 1]; old.len() + 1];
        for i in (0..old.len()).rev() {
            for j in (0..new.len()).rev() {
                common[i][j] = if old[i] == new[j] {
                    common[i + 1][j + 1] + 1
                } else {
                    common[i + 1][j].max(common[i][j + 1])
                };
            }
        }
        let (mut i, mut j, mut lines) = (0, 0, Vec::new());
        while i < old.len() || j < new.len() {
            if i < old.len() && j < new.len() && old[i] == new[j] {
                (i, j) = (i + 1, j + 1);
            } else if j < new.len() && (i == old.len() || common[i][j + 1] >= common[i + 1][j]) {
                lines.push(format!("+{}", new[j]));
                j += 1;
            } else {
                lines.push(format!("-{}", old[i]));
                i += 1;
            }
        }
        lines.retain(|line| !line[1..].trim().is_empty());
        let mut out: Vec<String> = lines
            .iter()
            .take(MOST)
            .map(|line| format!("      {}", line.chars().take(220).collect::<String>()))
            .collect();
        if lines.len() > MOST {
            out.push(format!("      … {} more lines", lines.len() - MOST));
        }
        out.join("\n")
    }

    fn who(author: &Person, me: Option<&prw_types::AccountId>) -> String {
        if me.is_some_and(|me| author.account_id.as_ref() == Some(me)) {
            "you".into()
        } else if !author.display_name.is_empty() {
            author.display_name.clone()
        } else {
            "?".into()
        }
    }

    fn utc(when: DateTime<FixedOffset>) -> String {
        when.with_timezone(&Utc)
            .format("%Y-%m-%d %H:%M")
            .to_string()
    }

    fn changelog(
        &self,
        key: &TicketKey,
        since: Option<DateTime<FixedOffset>>,
        me: Option<&prw_types::AccountId>,
    ) -> Result<String, Failure> {
        let mut out = String::new();
        for history in self.board.changelog(key).map_err(failure)? {
            let when = moment(&history.at);
            if let (Some(since), Some(when)) = (since, when) {
                if when <= since {
                    continue;
                }
            }
            let stamp = when.map_or(String::new(), Self::utc);
            for item in &history.items {
                let field = item.field.as_str();
                let head = format!("  {stamp}Z  {}  {field}", Self::who(&history.author, me));
                if TEXT_FIELDS.contains(&field) {
                    let diff = Self::text_diff(
                        item.from.as_deref().unwrap_or(""),
                        item.to.as_deref().unwrap_or(""),
                    );
                    if diff.is_empty() {
                        out.push_str(&head);
                        out.push_str(": whitespace or formatting only\n");
                    } else {
                        out.push_str(&head);
                        out.push_str(":\n");
                        out.push_str(&diff);
                        out.push('\n');
                    }
                } else {
                    let word = |text: Option<&str>| {
                        text.filter(|text| !text.is_empty())
                            .unwrap_or("-")
                            .to_string()
                    };
                    let line = format!(
                        "{head}: {} -> {}\n",
                        word(item.from.as_deref()),
                        word(item.to.as_deref())
                    );
                    out.push_str(&line);
                }
            }
        }
        Ok(out)
    }

    pub(crate) fn run(word: &Word, keys: &[&str]) -> Reply {
        let board = word.open_board()?;
        let filing = Filing::of(word.state_dir())?;
        let parsed = keys
            .iter()
            .map(|key| key.to_uppercase().parse())
            .collect::<Result<Vec<TicketKey>, _>>()?;
        Changes {
            board,
            tickets: filing.dir(),
            keys: parsed,
            mark: word.args().has("--mark"),
        }
        .report()
    }

    fn report(&self) -> Reply {
        let (keys, tickets) = (&self.keys, self.tickets);
        let mut seen = Self::marks(tickets)?;
        let me = self.board.me().map_err(failure)?.account_id;
        let batch = self.board.read_tickets(keys, TicketScope::Changes);
        let mut out = String::new();
        for item in batch {
            let key = item.key;
            let found = match item.result {
                Ok(found) => found,
                Err(fail) if matches!(fail.status(), Some(400 | 403 | 404)) => None,
                Err(fail) => return Err(failure(fail)),
            };
            let Some(ticket) = found else {
                let line = format!("{key}  not found or no access\n");
                out.push_str(&line);
                continue;
            };
            let updated = moment(&ticket.updated);
            let status = &ticket.status.name;
            let (baseline, source) = match seen.get(key.as_str()) {
                Some(mark) => (moment(mark), "last --mark".to_string()),
                None => Self::export_updated(tickets, key.as_str())
                    .map_or((None, "no baseline".into()), |(when, from)| {
                        (Some(when), from)
                    }),
            };
            if let (Some(base), Some(now)) = (baseline, updated) {
                if now <= base {
                    let line = format!(
                        "{key}  unchanged since {}Z ({source}) · {status}\n",
                        Self::utc(base)
                    );
                    out.push_str(&line);
                    continue;
                }
            }
            let since = baseline.map_or("ever (no baseline)".to_string(), |base| {
                format!("{}Z ({source})", Self::utc(base))
            });
            let title: String = ticket.summary.chars().take(70).collect();
            let changed_line = format!("{key}  CHANGED since {since} · now {status} · {title}\n");
            out.push_str(&changed_line);
            out.push_str(&self.changelog(&key, baseline, me.as_ref())?);
            let comments = self.board.recent_comments(&key, 50).map_err(failure)?;
            for comment in &comments {
                let when = moment(comment.updated.as_deref().unwrap_or(&comment.created));
                if let (Some(base), Some(when)) = (baseline, when) {
                    if when <= base {
                        continue;
                    }
                }
                let stamp = when.map_or(String::new(), |when| {
                    when.format("%Y-%m-%d %H:%M").to_string()
                });
                let comment_line = format!(
                    "  {stamp}Z  {}  comment\n",
                    Self::who(&comment.author, me.as_ref())
                );
                out.push_str(&comment_line);
            }
            if self.mark {
                seen.insert(key.to_string(), ticket.updated);
            }
        }
        if self.mark {
            let text = serde_json::to_string_pretty(&seen).unwrap_or_default();
            let path = Self::seen_file(tickets);
            prw_core::safefile::SafeFile::create_private_dir(tickets)
                .map_err(|why| usage(format!("{}: {why}", tickets.display())))?;
            prw_core::safefile::SafeFile::write_private(&path, text.as_bytes())
                .map_err(|why| usage(format!("{}: {why}", path.display())))?;
        }
        Ok(out)
    }
}

#[cfg(test)]
#[path = "tests/changes.rs"]
mod tests;
