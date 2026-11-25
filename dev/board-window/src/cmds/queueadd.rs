// `prw-dev run queue-add <name> <item file> [--dry-run] [--force] [--lane ...]` (it replaced node's queue-add.mjs): puts a new
// queue item in its queue folder at the place the queue rule gives it, a pair ~/.pr-watch-dev/queue/<lane>/<id>.json + ~/.pr-watch-dev/queue/items/<id>.md,
// committed and pushed on the `queue` branch (main never moves). It needs the size tag, gets a Queued line, and an item with its title
// already there is refused. With no --lane the item's own kind says: a bug goes to bugs, the rest to app; --lane tests: the tests
// runner's queue; --lane refactor: the Refactor lane's (kind refactor, a Gain: line with a number; --force passes both). A behaviour or feature item names the DECISIONS line it carries out:
// `Follows: DECISIONS <commit or quoted entry title>`; --force passes it. A line `Topic: ~/.pr-watch-dev/topics/<name>.md` of a VIP topic marks the item VIP. An item is
// about 10 lines: what you'll see first, then the smallest build; an XL is split into parts, each its own item (the maintainer,
// 2026-10-22).
// After the add is saved, the fold question (queuepropose.rs) asks one short session whether the new item folds with queued items that
// name the same files. The add comes first: with no answer the item stays queued alone. A runner's own add (QUEUE_BY) and a runner's
// session (QUEUE_NO_FOLD) ask nobody.
use super::files::with_lock;
use super::queuepropose;
use super::strings::Strings;
use crate::cmds::devhome::DevHome;
use crate::error::Error;
use crate::queue::checks::Checks;
use crate::queue::scrub::Scrub;
use crate::queue::text::no_dots;
use crate::queue::vip::Vip;
use crate::queue::Queue;
use crate::reader::items::lanes;
use std::io::Write;
use std::path::Path;

pub const ARGS: &str =
    "<name> <item file> [--dry-run] [--force] [--lane app|bugs|tools|tests|refactor]";
pub const HELP: &str = "a new queue item put in its queue folder at the place the queue rule gives it (committed and pushed on the queue branch). It needs the size tag, gets a Queued line; an item with its title already there is refused. An item that is no bug or refactor needs a line `Follows: DECISIONS <commit or quoted entry title>` that DECISIONS.md holds (--force passes it). A line `Topic: dev/topics/<name>.md` of a VIP topic marks the item VIP. A Confirmed time later than the clock is refused, --force too. No --lane: a bug goes to bugs, the rest to app. Then the fold question: queue-propose asks a session whether it folds with queued items.";

/// What a call said and how it ended; `added`: the lane and id of the pair written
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

/// The item's lane: the flag's, else bugs for a bug, else app
fn lane_of(flag: &str, text: &str) -> String {
    if !flag.is_empty() {
        return flag.to_string();
    }
    if Checks::tag_of(text).is_some_and(|(_, kind)| kind == "bug") {
        "bugs"
    } else {
        "app"
    }
    .to_string()
}

/// The topic a line `Topic: ~/.pr-watch-dev/topics/<name>.md` names
fn topic_of(text: &str) -> Option<&str> {
    let line = text.lines().find_map(|l| l.trim().strip_prefix("Topic:"))?;
    let path = line.trim().trim_matches('`');
    let name = path
        .strip_prefix("~/.pr-watch-dev/topics/")
        .or_else(|| path.strip_prefix("dev/topics/"))?
        .strip_suffix(".md")?;
    (!name.is_empty()).then_some(name)
}

/// An item that names a VIP topic is VIP too (by that topic); a topic that is not there is said
fn mark_by_topic(q: &Queue, text: &str, lane: &str, id: &str, told: &mut Said) {
    let Some(name) = topic_of(text) else { return };
    match crate::topics::read(&q.tools, name) {
        Some(t) if t.vip() => {
            let marked = Vip(q).on(
                &[lane.to_string(), id.to_string()],
                &format!("topic {name}"),
                &Queue::iso_now(),
            );
            let said = if marked.err.is_empty() {
                &marked.out
            } else {
                &marked.err
            };
            told.line(said.lines().next().unwrap_or("VIP mark failed"));
        }
        Some(_) => {}
        None => told.line(&format!(
            "no ~/.pr-watch-dev/topics/{name}.md: not marked VIP"
        )),
    }
}

/// The add as the command line has it, on the queue `q`
pub fn add_on(q: &Queue, args: &[String]) -> Said {
    add_with(q, args, &Strings::here())
}

/// The add, its text scrubbed of the words in `strings`
pub fn add_with(q: &Queue, args: &[String], strings: &Strings) -> Said {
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
    let [name, file] = rest[..] else {
        return told.fail(1, &format!("usage: prw-dev run queue-add {ARGS}"));
    };
    let raw = match std::fs::read_to_string(file) {
        Ok(raw) => raw,
        Err(e) => return told.fail(1, &format!("queue-add: {file}: {e}")),
    };
    let mut text = Checks::unbulleted(Checks::trimmed(&raw)); // a "- " before the bold title is dropped
    if let Some(why) = Checks::unreadable(&text) {
        return told.fail(1, &format!("not queued: {why}")); // read as the runner's apply will read it (2026-10-07)
    }
    let pattern = strings.pattern();
    let (clean, count) = match Scrub::text(&Checks::with_record(name, &text), pattern.as_deref()) {
        Ok(got) => got,
        Err(why) => return told.fail(1, &format!("queue-add: {why}")),
    };
    text = clean;
    if count > 0 {
        told.line(&Scrub::said(count));
    }
    if let Some(why) = Checks::confirmed_ahead(&text, &Queue::now()) {
        return told.fail(1, &format!("not queued: {why}")); // --force does not pass it
    }
    if !force && Checks::unconfirmed(&text) {
        return told.fail(1, "not queued: a visible or behavioural item needs the maintainer's yes first: show a mockup or three lines of what they will see, then add a line Confirmed: \"<their words>\" (memory: queuing; --force for a fix with no choice in it)");
    }
    let follows = Checks::follows_of(&text);
    if !force && Checks::needs_follows(&text) {
        let decisions =
            std::fs::read_to_string(q.branch.repo.join("DECISIONS.md")).unwrap_or_default();
        if !follows
            .as_ref()
            .is_some_and(|f| match f.split_whitespace().next() {
                Some(sha) if Checks::is_sha(sha) => q.branch.touched_decisions(sha),
                _ => Checks::decisions_has_title(&decisions, f),
            })
        {
            return told.fail(1, "not queued: name the decision this item carries out (its title in DECISIONS.md, then its decisions/<name>.md file); a new rule gets its file and line first. Add a line Follows: DECISIONS <commit or quoted entry title> (--force for a fix with no choice in it)");
        }
    }
    let lane = lane_of(flag, &text);
    if lane == "refactor" && !force {
        // DECISIONS: The Refactor lane, 2026-11-08
        if Checks::tag_of(&text).is_none_or(|(_, kind)| kind != "refactor") {
            return told.fail(1, "not queued: a refactor item is kind refactor, not behaviour (the tag says *(S · refactor)*)");
        }
        if !Checks::has_gain(&text) {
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
        text.push_str(&format!("\nQueued: {}", Queue::now()));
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
        let id = q.add(&lane, name, &text)?;
        q.branch.save(&format!("added: {}", Checks::title(&text))); // a push that failed is in queue.log: the item is written all the same
        Ok::<_, Error>(id)
    })
    .and_then(|r| r);
    match got {
        Err(why) => told.fail(1, &format!("not queued: {why}")),
        Ok(id) => {
            told.line(&format!("wrote ~/.pr-watch-dev/queue/{lane}/{id}.json"));
            mark_by_topic(q, &text, &lane, &id, &mut told);
            told.added = Some((lane, id));
            told
        }
    }
}

/// `prw-dev run queue-add ...`: what the call said, then the fold question for a new item; the exit status
pub fn main(tools: &Path, args: &[String]) -> i32 {
    let done = add_on(&Queue::at(tools), args);
    print!("{}", done.out);
    eprint!("{}", done.err);
    let _ = std::io::stdout().flush();
    let by_runner = |name: &str| std::env::var_os(name).is_some_and(|v| !v.is_empty());
    if let Some((lane, id)) = &done.added {
        if !by_runner("QUEUE_BY") && !by_runner("QUEUE_NO_FOLD") {
            queuepropose::main(tools, &[lane.clone(), id.clone()]); // the item is queued alone whatever comes back
        }
    }
    done.code
}

/// `text` queued as the item `name` in `lane` for a runner's job: its file in sessions/, then the add on it (no fold question is
/// asked); `force`: with --force (a fix with no choice in it). Whether it went in, and the add's first line with words
pub fn add_job(q: &Queue, name: &str, text: &str, lane: &str, force: bool) -> (bool, String) {
    let path = DevHome::of(&q.tools)
        .join("sessions")
        .join(format!("{name}.item"));
    if let Err(e) = std::fs::create_dir_all(DevHome::of(&q.tools).join("sessions"))
        .and_then(|()| std::fs::write(&path, text))
    {
        return (false, format!("{}: {e}", path.display()));
    }
    let mut words = vec![
        name.to_string(),
        path.display().to_string(),
        "--lane".to_string(),
        lane.to_string(),
    ];
    words.extend(force.then(|| "--force".to_string()));
    let told = add_on(q, &words);
    let first = |words: &str| {
        words
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .map(String::from)
    };
    (
        told.code == 0,
        first(&told.out)
            .or_else(|| first(&told.err))
            .unwrap_or_default(),
    )
}
