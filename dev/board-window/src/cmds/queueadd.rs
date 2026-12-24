use super::files::with_lock;
use super::overlap;
use super::queuepropose;
use super::strings::Strings;
use crate::cmds::devhome::DevHome;
use crate::error::Error;
use crate::queue::checks::Checks;
use crate::queue::devbug::DevBug;
use crate::queue::priority::Priorities;
use crate::queue::scrub::Scrub;
use crate::queue::text::{no_dots, unread_needs};
use crate::queue::Queue;
use crate::reader::items::{lanes, Priority};
use std::fmt::Write as _;
use std::io::Write;
use std::path::Path;

pub const ARGS: &str = "<item file> [--dry-run] [--force] [--lane app|bugs|tools|tests|refactor]";
const BY: &str = "queue-add";
pub const HELP: &str = "a new queue item put in its queue folder at the place the queue rule gives it (committed and pushed on the queue branch). It needs the size tag, gets a Queued line; an item with its title already there is refused. An item that is no bug or refactor needs a line `Follows: DECISIONS <commit or quoted entry title>` that DECISIONS.md holds (--force passes it). It is stamped medium priority; a line `Topic: dev/topics/<name>.md` of a topic with a priority gives that one (urgent becomes high). A Confirmed time later than the clock is refused, --force too. A Needs line in any form other than `Needs: item <id> done` is refused, --force too. An item that names no tracked file is refused; the refusal gives the full path of each short one (--force passes it). No --lane: a bug goes to bugs, the rest to app; a dev tools bug (every path under its Files line is the dev tools') goes to tools, and --lane bugs refuses it. Then the fold question: queue-propose asks a session whether it folds with queued items.";

#[derive(Default)]
pub struct Said {
    pub code: i32,
    pub out: String,
    pub err: String,
    pub added: Option<(String, String)>,
}

impl Said {
    fn line(&mut self, line: &str) {
        self.out.push_str(line);
        self.out.push('\n');
    }

    fn fail(mut self, code: i32, line: &str) -> Said {
        self.err = format!("{line}\n");
        self.code = code;
        self
    }
}

fn lane_of(flag: &str, text: &str) -> Result<String, &'static str> {
    let bug = Checks::tag_of(text).is_some_and(|(_, kind)| kind == "bug");
    let dev = bug && DevBug::is(text);
    Ok(match flag {
        "bugs" if dev => return Err("not queued: a dev tools bug (its files are all the dev tools') goes to the tools lane, never to App bugs: use --lane tools"),
        "" if dev => "tools",
        "" if bug => "bugs",
        "" => "app",
        named => named,
    }
    .to_string())
}

fn no_file(repo: &Path, text: &str, lane: &str) -> Option<String> {
    let tracked = match overlap::tracked(repo) {
        Ok(tracked) => tracked,
        Err(why) => return Some(format!("queue-add: {why}")),
    };
    if !overlap::files(text, lane, &tracked).is_empty() {
        return None;
    }
    let mut why = String::from("not queued: the item names no file in the repo, so overlap has nothing to compare. Write each path in full from the repo root, for example dev/board-window/src/reader/queue.rs (--force to queue it anyway)");
    for (short, full) in overlap::short_paths(text, &tracked) {
        let _ = write!(why, "\n{short} -> {}", full.join(", "));
    }
    Some(why)
}

fn topic_of(text: &str) -> Option<&str> {
    let line = text.lines().find_map(|l| l.trim().strip_prefix("Topic:"))?;
    let path = line.trim().trim_matches('`');
    let name = path
        .strip_prefix("~/.pr-watch-dev/topics/")
        .or_else(|| path.strip_prefix("dev/topics/"))?
        .strip_suffix(".md")?;
    (!name.is_empty()).then_some(name)
}

fn stamp(q: &Queue, text: &str, lane: &str, id: &str) -> Result<Option<String>, Error> {
    let mut told = None;
    let topic = topic_of(text).map(|name| (name, crate::topics::read(&q.tools, name)));
    let (level, who) = match topic {
        Some((name, Some(t))) => match t.level() {
            Some(level) => (level.min(Priority::High), Some(name)),
            None => (Priority::Medium, None),
        },
        Some((name, None)) => {
            told = Some(format!(
                "no ~/.pr-watch-dev/topics/{name}.md: priority medium"
            ));
            (Priority::Medium, None)
        }
        None => (Priority::Medium, None),
    };
    let priorities = Priorities::of(q);
    let title = priorities.put(level, lane, id, BY)?;
    if let Some(name) = who {
        let by = format!("topic {name}");
        priorities.say(level, lane, &title, &by);
        told = Some(format!("\"{title}\" is {}, by {by}", level.word()));
    }
    Ok(told)
}

pub fn add_on(q: &Queue, args: &[String]) -> Said {
    add_with(q, args, &Strings::here())
}

pub fn add_with(q: &Queue, args: &[String], strings: &Strings) -> Said {
    add_checked(q, args, strings, true)
}

fn add_checked(q: &Queue, args: &[String], strings: &Strings, need_files: bool) -> Said {
    let mut told = Said::default();
    let names: Vec<&str> = lanes().map(|(lane, _)| lane).collect();
    let mut rest: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut flag = "";
    if let Some(i) = rest.iter().position(|a| *a == "--lane") {
        flag = rest.get(i + 1).copied().unwrap_or("");
        if !names.contains(&flag) {
            return told.fail(
                2,
                &format!(
                    "queue-add: --lane {} is none of {}",
                    Checks::py_repr(flag),
                    names.join(", ")
                ),
            );
        }
        rest.drain(i..(i + 2).min(rest.len()));
    }
    let (dry, force) = (
        args.iter().any(|a| a == "--dry-run"),
        args.iter().any(|a| a == "--force"),
    );
    rest.retain(|a| *a != "--dry-run" && *a != "--force");
    let [file] = rest[..] else {
        return told.fail(1, &format!("usage: prw-dev run queue-add {ARGS}"));
    };
    let stem = Path::new(file)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let raw = match std::fs::read_to_string(file) {
        Ok(raw) => raw,
        Err(e) => return told.fail(1, &format!("queue-add: {file}: {e}")),
    };
    let mut text = Checks::unbulleted(Checks::trimmed(&raw));
    if let Some(why) = Checks::unreadable(&text) {
        return told.fail(1, &format!("not queued: {why}"));
    }
    let pattern = strings.pattern();
    let (clean, count) = match Scrub::text(&Checks::with_record(stem, &text), pattern.as_deref()) {
        Ok(got) => got,
        Err(why) => return told.fail(1, &format!("queue-add: {why}")),
    };
    text = clean;
    if count > 0 {
        told.line(&Scrub::said(count));
    }
    if let Some(why) = Checks::confirmed_ahead(&text, &Queue::now()) {
        return told.fail(1, &format!("not queued: {why}"));
    }
    if !force && Checks::unconfirmed(&text) {
        return told.fail(1, "not queued: a visible or behavioural item needs the maintainer's yes first: show a mockup or three lines of what they will see, then add a line Confirmed: \"<their words>\" (memory: queuing; --force for a fix with no choice in it)");
    }
    if let Some(why) = check_follows(q, &text, force) {
        return told.fail(1, &why);
    }
    if let Some(line) = unread_needs(&text) {
        return told.fail(1, &format!("not queued: a need is read only as Needs: item <id> done (Needs: item <id>#<N> done for a part); a free wait is Waits: <words>. Not read: {line}"));
    }
    if need_files && !force {
        let lane = if flag.is_empty() { "app" } else { flag };
        if let Some(why) = no_file(&q.branch.repo, &text, lane) {
            return told.fail(1, &why);
        }
    }
    let lane = match lane_of(flag, &text) {
        Ok(lane) => lane,
        Err(why) => return told.fail(1, why),
    };
    if lane == "refactor" && !force {
        if Checks::tag_of(&text).is_none_or(|(_, kind)| kind != "refactor") {
            return told.fail(1, "not queued: a refactor item is kind refactor, not behaviour (the tag says *(S · refactor)*)");
        }
        if !Checks::has_gain(&text) && !Checks::has_file_line(&text) {
            return told.fail(1, "not queued: a refactor item names its gain as a number (lines deleted, ms saved, lints cleared)");
        }
    }
    if Checks::tag_of(&text).is_none() {
        return told.fail(
            1,
            &format!("no *(size · kind)* tag in: {}", Checks::cut(&text, 80)),
        );
    }
    if !Checks::has_queued(&text) {
        let _ = write!(text, "\nQueued: {}", Queue::now());
    }
    if !q.branch.ensure() {
        return told.fail(
            1,
            "not queued: the queue folder ~/.pr-watch-dev/queue is not there (see queue.log)",
        );
    }
    if let Some(id) = q.titles_of(&lane).get(&no_dots(&Checks::title(&text))) {
        return told.fail(1, &format!("not queued: already queued as {id}"));
    }
    let (spot, titles) = q.place(&lane, &text);
    let noun = if lane == "app" {
        String::new()
    } else {
        format!("{lane} ")
    };
    told.line(&Checks::place_line(&noun, spot, &titles));
    if dry {
        return told;
    }
    let lock = DevHome::of(&q.tools).join("state/queue-folder.lock.d");
    let got = with_lock(&lock, || {
        let id = q.add(&lane, &text)?;
        let stamped = stamp(q, &text, &lane, &id)?;
        q.branch.save(&format!("added: {}", Checks::title(&text)));
        Ok::<_, Error>((id, stamped))
    })
    .and_then(|r| r);
    match got {
        Err(why) => told.fail(1, &format!("not queued: {why}")),
        Ok((id, stamped)) => {
            told.line(&format!("wrote ~/.pr-watch-dev/queue/{lane}/{id}.json"));
            if let Some(line) = &stamped {
                told.line(line);
            }
            told.added = Some((lane, id));
            told
        }
    }
}

pub fn main(tools: &Path, args: &[String]) -> i32 {
    let done = add_on(&Queue::at(tools), args);
    print!("{}", done.out);
    eprint!("{}", done.err);
    let _ = std::io::stdout().flush();
    let by_runner = |name: &str| std::env::var_os(name).is_some_and(|v| !v.is_empty());
    if let Some((lane, id)) = &done.added {
        if !by_runner("QUEUE_BY") && !by_runner("QUEUE_NO_FOLD") {
            queuepropose::main(tools, &[lane.clone(), id.clone()]);
        }
    }
    done.code
}

pub struct AddedJob {
    pub ok: bool,
    pub id: String,
    pub said: String,
}

pub fn add_job_with_id(q: &Queue, text: &str, lane: &str, force: bool) -> AddedJob {
    let name = crate::queue::text::slug(&crate::queue::text::title_of_text(text));
    let path = DevHome::of(&q.tools)
        .join("sessions")
        .join(format!("{name}.item"));
    if let Err(e) = std::fs::create_dir_all(DevHome::of(&q.tools).join("sessions"))
        .and_then(|()| std::fs::write(&path, text))
    {
        return AddedJob {
            ok: false,
            id: name,
            said: format!("{}: {e}", path.display()),
        };
    }
    let mut words = vec![
        path.display().to_string(),
        "--lane".to_string(),
        lane.to_string(),
    ];
    words.extend(force.then(|| "--force".to_string()));
    let told = add_checked(q, &words, &Strings::here(), false);
    let first = |words: &str| {
        words
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .map(String::from)
    };
    let id = told.added.map_or(name, |(_, id)| id);
    AddedJob {
        ok: told.code == 0,
        id,
        said: first(&told.out)
            .or_else(|| first(&told.err))
            .unwrap_or_default(),
    }
}

pub fn add_job(q: &Queue, text: &str, lane: &str, force: bool) -> (bool, String) {
    let added = add_job_with_id(q, text, lane, force);
    (added.ok, added.said)
}

fn check_follows(q: &Queue, text: &str, force: bool) -> Option<String> {
    if force {
        return None;
    }
    let follows = Checks::follows_of(text);
    if Checks::tag_of(text).is_some_and(|(_, kind)| kind == "bug") {
        return follows.map(|_| {
            "not queued: a bug item takes no Follows line: take it out (a bug follows from what it breaks, named in its Why)".to_string()
        });
    }
    if !Checks::needs_follows(text) && follows.is_none() {
        return None;
    }
    let decisions = std::fs::read_to_string(q.branch.repo.join("DECISIONS.md")).unwrap_or_default();
    let valid = follows
        .as_ref()
        .is_some_and(|f| match f.split_whitespace().next() {
            Some(sha) if Checks::is_sha(sha.trim_end_matches([',', '.', ';', ':'])) => q
                .branch
                .touched_decisions(sha.trim_end_matches([',', '.', ';', ':'])),
            _ => Checks::decisions_has_title(&decisions, f),
        });
    if valid {
        return None;
    }
    let mut msg = "not queued: name the decision this item carries out (its title in DECISIONS.md, then its decisions/<name>.md file); a new rule gets its file and line first. Add a line Follows: DECISIONS <commit or quoted entry title> (--force for a fix with no choice in it)".to_string();
    if let Some(line) = follows {
        let _ = write!(msg, " Not found: {line}");
    }
    Some(msg)
}
