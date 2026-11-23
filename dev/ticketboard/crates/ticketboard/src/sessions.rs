//! This Mac's other Claude sessions (the Sessions card), the stories of the repo's local branches (the Stories view)
//! and the Slack thread links in a story's notes. What decides is pure; the facts only read.
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::thread;

use serde_json::Value;

use crate::board::summary_code;
use crate::clock::{self, Civil, DAY};
use crate::facts::{str_of, text, Facts, Proc};
use crate::tickets::{Tickets, Xml};
use crate::words::{Words, CLOSED};

/// Sessions' folders are asked this many at a time.
const AT_ONCE: usize = 6;
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Another Claude session on this Mac, as the card shows it. `started` and `updated` (ms) only tell sessions apart:
/// the board does not show them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Session {
    pub name: String,
    pub session_id: String,
    pub pid: i64,
    pub cwd: String,
    pub repo: String,
    pub branch: String,
    pub status: String,
    pub for_s: i64,
    pub socket: String,
    pub story: bool,
    pub started: i64,
    pub updated: i64,
}

/// This session's own name and id.
#[derive(Clone, Debug, PartialEq)]
pub struct Me {
    pub name: String,
    pub session_id: String,
}

/// A story of the Stories view: its branches here, and the sessions working on it.
#[derive(Clone, Debug, PartialEq)]
pub struct StoryRow {
    pub key: String,
    pub title: String,
    pub status: String,
    pub kind: String,
    pub subtasks: usize,
    pub branches: Vec<String>,
    pub sessions: Vec<String>,
    pub this: bool,
    pub shown: bool,
    pub closed: bool,
}

/// A Slack thread link in a story's notes: the file it stands in and the words around it.
#[derive(Clone, Debug, PartialEq)]
pub struct SlackLink {
    pub url: String,
    pub file: String,
    pub what: String,
}

/// A number that is all digits.
fn number(text: &str) -> Option<i64> {
    let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    digits.then(|| text.parse().ok()).flatten()
}

/// A process start as `ps` writes it in the C locale ("Fri Oct  9 02:17:24 2026") in milliseconds, read as UTC whatever
/// its zone; none when it is not one.
pub fn ps_time(text: &str) -> Option<i64> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let [weekday, month, day, time, year] = words.as_slice() else {
        return None;
    };
    let clock: Vec<Option<i64>> = time.split(':').map(number).collect();
    let [Some(hour), Some(minute), Some(second)] = clock.as_slice() else {
        return None;
    };
    let month = MONTHS.iter().position(|name| name == month)?;
    if weekday.len() != 3 || year.len() != 4 {
        return None;
    }
    let date = Civil {
        year: number(year)?,
        month: i64::try_from(month).ok()? + 1,
        day: number(day)?,
    };
    let secs = date.days() * DAY + hour * 3600 + minute * 60 + second;
    Some(secs * 1000)
}

/// Whether the state is one of a process that is closing: stuck exiting (ps's E) or a zombie.
fn ended(stat: &str) -> bool {
    stat.contains('E') || stat.starts_with('Z')
}

/// Whether a session file's process runs now (one rule with PR Watch's session list and the dev board, agreed with
/// pr-watch-dev 2026-10-10): it is there, not stuck exiting (a closed IntelliJ terminal tab leaves it so, never reaped,
/// and `kill -0` still answers) nor a zombie, and it is the process the file was written by. The file keeps its start
/// in another zone (`procStart`, UTC), so two starts a whole number of quarter hours apart, within a day, are one; a
/// reused pid started at another time. When either start is unreadable, it is the same.
pub fn runs(file: &Value, proc: Option<&Proc>) -> bool {
    let Some(proc) = proc.filter(|p| !ended(&p.stat)) else {
        return false;
    };
    let kept = file["procStart"].as_str().and_then(ps_time);
    let (Some(kept), Some(now)) = (kept, ps_time(&proc.start)) else {
        return true;
    };
    let apart = (kept - now).abs() / 1000;
    apart % 900 == 0 && apart <= 26 * 3600
}

/// The sessions sharing a name get what tells them apart: their folder's part ("BIL-013 · billing"), and with the
/// folder shared too, when each opened ("BIL-013 · opened 02:17", in this Mac's zone).
pub fn told(list: Vec<Session>) -> Vec<Session> {
    let folder = |s: &Session| Words::basename(Path::new(&s.cwd));
    let tell = |s: &Session| {
        let same: Vec<&Session> = list.iter().filter(|x| x.name == s.name).collect();
        if same.len() < 2 {
            return s.clone();
        }
        let mine = folder(s);
        let mut folders: Vec<String> = Vec::new();
        for other in &same {
            let name = folder(other);
            if !folders.contains(&name) {
                folders.push(name);
            }
        }
        let mut parts = vec![s.name.clone()];
        if folders.len() > 1 {
            parts.push(Words::repo_part(&mine, &folders));
        }
        if same.iter().filter(|x| folder(x) == mine).count() > 1 {
            let minutes = clock::local_minutes(s.started.div_euclid(1000));
            parts.push(format!("opened {:02}:{:02}", minutes / 60, minutes % 60));
        }
        Session {
            name: parts.join(" · "),
            ..s.clone()
        }
    };
    list.iter().map(tell).collect()
}

/// A field's whole number, 0 when it is not there.
fn count(file: &Value, key: &str) -> i64 {
    let float = |v: &Value| v.as_f64().map(|n| n as i64);
    file[key]
        .as_i64()
        .or_else(|| float(&file[key]))
        .unwrap_or(0)
}

/// Whether a repo is one of the story's: the same, or one a prefix of the other after a dash (acme-platform, platform).
fn of_story(repo: &str, story_repos: &BTreeSet<String>) -> bool {
    let beside = |story: &String| {
        repo == story
            || story.ends_with(&format!("-{repo}"))
            || repo.ends_with(&format!("-{story}"))
    };
    !repo.is_empty() && story_repos.iter().any(beside)
}

/// One session file as the card shows it: its folder's repo and branch, busy or idle and since when (`now` in ms).
fn seen(facts: &dyn Facts, file: &Value, now: i64, story_repos: &BTreeSet<String>) -> Session {
    let cwd = text(file, "cwd");
    let (repo, branch) = facts.git_info(Path::new(&cwd));
    let since = [count(file, "statusUpdatedAt"), count(file, "updatedAt")];
    let since = since.into_iter().find(|at| *at != 0).unwrap_or(0);
    Session {
        name: text(file, "name"),
        session_id: text(file, "sessionId"),
        pid: count(file, "pid"),
        story: of_story(&repo, story_repos),
        cwd,
        repo,
        branch,
        status: text(file, "status"),
        for_s: ((now - since) / 1000).max(0),
        socket: text(file, "messagingSocketPath"),
        started: count(file, "startedAt"),
        updated: count(file, "updatedAt"),
    }
}

/// A session of PR Watch's or a headless one: not for the card. Named "review …", run by the SDK, or not interactive.
fn theirs(file: &Value) -> bool {
    let kind = Some(str_of(file, "kind")).filter(|kind| !kind.is_empty());
    str_of(file, "entrypoint") == "sdk-cli"
        || kind.is_some_and(|kind| kind != "interactive")
        || str_of(file, "name").starts_with("review ")
}

pub struct Sessions;

impl Sessions {
    /// The session files that name a pid, by file name.
    fn files(facts: &dyn Facts) -> Vec<Value> {
        let dir = facts.sessions_dir();
        let mut names: Vec<String> = facts
            .list(&dir)
            .into_iter()
            .flatten()
            .filter(|e| !e.dir && e.name.ends_with(".json"))
            .map(|e| e.name)
            .collect();
        names.sort();
        let read = names.iter().filter_map(|name| facts.read(&dir.join(name)));
        let parsed = read.filter_map(|text| serde_json::from_str::<Value>(&text).ok());
        parsed
            .filter(|file| file["pid"].as_i64().is_some())
            .collect()
    }

    /// The other Claude sessions on this Mac, from Claude Code's session files: live ones only (`runs`), not headless
    /// ones, not PR Watch's own (named "review …"). Each with its repo, branch, busy or idle and since when, a name
    /// that repeats told apart; this story's repos first, then the latest active. And this session's own name and id,
    /// and how many sessions of closed terminals were left out (stuck exiting: the card says so). A resumed session
    /// leaves its old file behind, sometimes with that process still alive: never this session under another pid, and
    /// one entry per session, the one updated last, else started last.
    pub fn list(
        facts: &dyn Facts,
        story_repos: &BTreeSet<String>,
    ) -> (Vec<Session>, Option<Me>, usize) {
        let files = Self::files(facts);
        let own = facts.own_pid();
        let pid = |file: &Value| count(file, "pid");
        let procs = facts.processes(&files.iter().map(pid).collect::<Vec<_>>());
        let (mut me, mut others) = (None, Vec::new());
        for file in files.iter().filter(|f| runs(f, procs.get(&pid(f)))) {
            if pid(file) == own {
                me = Some(Me {
                    name: text(file, "name"),
                    session_id: text(file, "sessionId"),
                });
            } else if !theirs(file) {
                others.push(file);
            }
        }
        let closing = |file: &&Value| procs.get(&pid(file)).is_some_and(|p| ended(&p.stat));
        let closed = files.iter().filter(|f| pid(f) != own && !theirs(f));
        let closed = closed.filter(closing).count();
        let now = facts.now_ms();
        let mut found = Vec::new();
        for chunk in others.chunks(AT_ONCE) {
            thread::scope(|scope| {
                let reading: Vec<_> = chunk
                    .iter()
                    .map(|file| scope.spawn(move || seen(facts, file, now, story_repos)))
                    .collect();
                for r in reading {
                    found.push(r.join().unwrap_or_else(|e| std::panic::resume_unwind(e)));
                }
            });
        }
        let mine = me.as_ref().map_or("", |me| me.session_id.as_str());
        let mut newest: BTreeMap<&str, usize> = BTreeMap::new();
        for (at, s) in found.iter().enumerate() {
            let last = newest.get(s.session_id.as_str()).map(|n| &found[*n]);
            let later = last.is_none_or(|n| (s.updated, s.started) > (n.updated, n.started));
            if !s.session_id.is_empty() && s.session_id != mine && later {
                newest.insert(&s.session_id, at);
            }
        }
        let latest = |at: &usize, s: &Session| {
            s.session_id.is_empty()
                || (s.session_id != mine && newest.get(s.session_id.as_str()) == Some(at))
        };
        let kept = found.iter().enumerate();
        let kept = kept.filter(|(at, s)| latest(at, s)).map(|(_, s)| s.clone());
        let mut kept = told(kept.collect());
        kept.sort_by_key(|s| (!s.story, s.for_s));
        (kept, me, closed)
    }
}

/// Whether `text` names `key` on its own: no word character or dash just before it, no digit just after
/// (`(?<![\w-])key(?!\d)`), so ABC-10 is not in ABC-100 and not in XABC-10.
fn says(text: &str, key: &str) -> bool {
    text.match_indices(key).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + key.len()..].chars().next();
        let inside = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
        !before.is_some_and(inside) && !after.is_some_and(|c| c.is_ascii_digit())
    })
}

/// A story folder's heading: the first line that starts "# ", without it. "" for none.
fn heading(facts: &dyn Facts, tickets: &Tickets, folder: &Path) -> String {
    if !tickets.has(folder, "WORK.md") {
        return String::new();
    }
    let text = facts.read(&folder.join("WORK.md")).unwrap_or_default();
    let heading = text.lines().find_map(|line| line.strip_prefix("# "));
    heading.unwrap_or_default().trim().to_string()
}

/// A heading without its leading key and dash: `^[A-Z][A-Z0-9]+-\d+\s*[—–-]\s*`.
fn without_key(heading: &str) -> &str {
    let chars: Vec<char> = heading.chars().collect();
    let Some(len) = Words::key_len(&chars, 0) else {
        return heading;
    };
    let rest = heading
        .char_indices()
        .nth(len)
        .map_or("", |(at, _)| &heading[at..]);
    match rest.trim_start().strip_prefix(['—', '–', '-']) {
        Some(title) => title.trim_start(),
        None => heading,
    }
}

/// The last number in a key (ABC-12 is 12), 0 for none.
fn last_number(key: &str) -> u64 {
    let mut runs = key.split(|c: char| !c.is_ascii_digit());
    let last = runs.rfind(|run| !run.is_empty());
    last.and_then(|run| run.parse().ok()).unwrap_or(0)
}

/// A story row with what the sessions and the sort need beside it.
struct Row {
    row: StoryRow,
    /// The story's key, its subtasks' and the keys of its exports.
    keys: BTreeSet<String>,
    /// What a session's name may say to be on it: those keys, and the story's code.
    names: BTreeSet<String>,
    rank: usize,
}

/// The branches of a story folder, the folder added when it has none yet.
fn branches_of<'a>(
    folders: &'a mut Vec<(PathBuf, Vec<String>)>,
    folder: &Path,
) -> &'a mut Vec<String> {
    let at = folders.iter().position(|(dir, _)| dir == folder);
    let at = at.unwrap_or_else(|| {
        folders.push((folder.to_path_buf(), Vec::new()));
        folders.len() - 1
    });
    &mut folders[at].1
}

/// The stories of this repo's local branches, for the board's Stories view: each branch's key leads to its story folder,
/// one row per story with its branches; the story shown is listed too when no branch has it. A session whose name
/// carries the story's key, a subtask's key or its code (BIL-013) is on that story; any other one is on the story of its
/// checked-out branch. The checked-out branch's story first, then by the newest commit; closed ones after. Returns the
/// rows and the branches with no story folder.
pub fn story_list(
    facts: &dyn Facts,
    tickets: &Tickets,
    service: &str,
    head: &str,
    shown: &str,
    local: &[String],
    sessions: &[Session],
) -> (Vec<StoryRow>, Vec<String>) {
    let head_keys: BTreeSet<String> = Words::keys_in(head).into_iter().collect();
    let index = tickets.story_index();
    let mut folders: Vec<(PathBuf, Vec<String>)> = Vec::new();
    let mut no_folder = Vec::new();
    for branch in local {
        let keys = Words::keys_in(branch);
        match keys.iter().find_map(|key| index.get(key)) {
            Some(folder) => branches_of(&mut folders, folder).push(branch.clone()),
            None if !keys.is_empty() => no_folder.push(branch.clone()),
            None => {}
        }
    }
    if let Some(folder) = index.get(shown) {
        branches_of(&mut folders, folder);
    }
    // This service's other stories, with no local branch: to start one from the board (an epic's folder is no story)
    let own = tickets.root.join(service);
    for folder in index.values() {
        let below = folder
            .strip_prefix(&own)
            .is_ok_and(|rest| !rest.as_os_str().is_empty());
        let export = format!("{}.xml", Words::basename(folder));
        if below && !folders.iter().any(|(dir, _)| dir == folder) && tickets.has(folder, &export) {
            branches_of(&mut folders, folder);
        }
    }
    let mut rows: Vec<Row> = Vec::new();
    for (folder, branches) in folders {
        let name = Words::basename(&folder);
        let export = format!("{name}.xml");
        let x = tickets
            .has(&folder, &export)
            .then(|| Xml::read(facts.read(&folder.join(&export)).as_deref()));
        let x = x.flatten().unwrap_or_default();
        let h1 = heading(facts, tickets, &folder);
        let key = match Words::is_key(&name) {
            true => name.clone(),
            false => Words::keys_in(&h1).into_iter().next().unwrap_or(name),
        };
        let title = Words::plain(&x.summary);
        let title = match title.is_empty() {
            true => Words::plain(without_key(&h1)),
            false => title,
        };
        let exports = tickets.files.get(&folder).into_iter().flatten();
        let exports = exports.filter_map(|f| f.strip_suffix(".xml").filter(|k| Words::is_key(k)));
        let mut keys: BTreeSet<String> = exports.map(str::to_string).collect();
        keys.extend(x.subtasks.iter().cloned());
        keys.insert(key.clone());
        let kind = x.kind.to_lowercase();
        if branches.is_empty() && key != shown && kind == "epic" {
            continue;
        }
        let mut names = keys.clone();
        names.extend(Some(summary_code(&title)).filter(|code| !code.is_empty()));
        let rank = if branches.is_empty() {
            local.len()
        } else {
            rows.len()
        };
        rows.push(Row {
            row: StoryRow {
                this: keys.iter().any(|k| head_keys.contains(k)),
                shown: key == shown,
                closed: CLOSED.contains(&x.status.to_lowercase().as_str()),
                subtasks: x.subtasks.len(),
                status: x.status,
                key,
                title,
                kind,
                branches,
                sessions: Vec::new(),
            },
            keys,
            names,
            rank,
        });
    }
    // Sessions: by name first (several sessions share one folder, so one branch), else by their branch
    for session in sessions {
        let named = |r: &Row| r.names.iter().any(|k| says(&session.name, k));
        let on_branch = |r: &Row| {
            let keys = Words::keys_in(&session.branch);
            session.repo == service && keys.iter().any(|k| r.keys.contains(k))
        };
        let by_name = rows.iter().any(named);
        for r in rows
            .iter_mut()
            .filter(|r| if by_name { named(r) } else { on_branch(r) })
        {
            if !r.row.sessions.contains(&session.name) {
                r.row.sessions.push(session.name.clone());
            }
        }
    }
    // The open ones first, this session's story, then the newest branch's, else the highest number
    let order = |a: &Row, b: &Row| {
        let (a, b) = ((&a.row, a.rank), (&b.row, b.rank));
        let by_this = b.0.this.cmp(&a.0.this);
        let by_number = last_number(&b.0.key).cmp(&last_number(&a.0.key));
        a.0.closed
            .cmp(&b.0.closed)
            .then(by_this)
            .then(a.1.cmp(&b.1))
            .then(by_number)
    };
    rows.sort_by(order);
    (rows.into_iter().map(|r| r.row).collect(), no_folder)
}

/// The length of the Slack thread link that starts `link`, none when none does: `https://<host>.slack.com/archives/<ID>
/// /p<digits>` and an optional `?query` that stops at a space, `)`, `>`, `]` or a backtick.
fn slack_len(link: &str) -> Option<usize> {
    let host = link.strip_prefix("https://")?;
    let name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-');
    let ends = host.find(|c| !name(c)).unwrap_or(host.len());
    let site = host[..ends].strip_suffix(".slack.com");
    site.filter(|site| !site.is_empty())?;
    let channel = host[ends..].strip_prefix("/archives/")?;
    let id = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit();
    let at = channel.find(|c| !id(c)).unwrap_or(channel.len());
    let thread = channel[at..].strip_prefix("/p").filter(|_| at > 0)?;
    let digits = thread
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(thread.len());
    let query = &thread[digits..];
    let stops = |c: char| c.is_whitespace() || matches!(c, ')' | '>' | ']' | '`');
    let kept = |q: &str| 1 + q.find(stops).unwrap_or(q.len());
    let extra = query.strip_prefix('?').map_or(0, kept);
    (digits > 0).then(|| link.len() - query.len() + extra)
}

/// Every Slack thread link in a line, in order.
fn slack_urls(line: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = line[from..].find("https://") {
        let start = from + at;
        let len = slack_len(&line[start..]);
        found.extend(len.map(|len| &line[start..start + len]));
        from = start + len.unwrap_or(1);
    }
    found
}

/// A line's Markdown links `[text](target)` as `text`.
fn unlinked(line: &str) -> String {
    let (mut out, mut rest) = (String::new(), line);
    while let Some(open) = rest.find('[') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let link = after.find(']').and_then(|close| {
            let target = after[close + 1..].strip_prefix('(')?;
            Some((&after[..close], close + target.find(')')? + 3))
        });
        let (words, left) = link.map_or(("[", after), |(words, used)| (words, &after[used..]));
        out.push_str(words);
        rest = left;
    }
    out + rest
}

/// Slack thread links in the story folder's notes (WORK.md, SLACK-*.md, JIRA-*.md), each with its file and the words
/// around it. No Slack access: the links only.
pub fn slack_links(facts: &dyn Facts, folder: &Path) -> Vec<SlackLink> {
    let notes = |name: &str| {
        let own = name.starts_with("SLACK-") || name.starts_with("JIRA-");
        name == "WORK.md" || (own && name.ends_with(".md"))
    };
    let entries = facts.list(folder).into_iter().flatten();
    let mut files: Vec<String> = entries.map(|e| e.name).filter(|n| notes(n)).collect();
    files.sort();
    let mut out: Vec<SlackLink> = Vec::new();
    for file in files {
        let notes = facts.read(&folder.join(&file)).unwrap_or_default();
        for line in notes.lines() {
            for url in slack_urls(line) {
                if out.iter().any(|link| link.url == url) {
                    continue;
                }
                let around = Words::plain(&unlinked(&line.replace(url, "")));
                let what = Words::trim_chars(&around, " -*:()[]<>");
                out.push(SlackLink {
                    url: url.to_string(),
                    file: file.clone(),
                    what: what.chars().take(80).collect(),
                });
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "tests/sessions.rs"]
mod tests;
