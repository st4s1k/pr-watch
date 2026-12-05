pub mod item;
pub mod sweep;

use super::files::{object, update_record};
use super::queueadd;
use super::told::Told;
use crate::cmds::devhome::DevHome;
use crate::control::RealTmux;
use crate::error::IoAt;
use crate::pictures::pngdpi::PngDpi;
use crate::queue::pairs::Pairs;
use crate::queue::text::text_of;
use crate::queue::Queue;
use crate::ship::release::ShipRelease as _;
use crate::ship::world::Real as Ship;
use crate::Error;
use item::{
    bullets, is_sweep, lane_of, picture_links, still_queued, summary, sweep_pages, swept, Drift,
    PageLines, Picture,
};
use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const ARGS: &str = "begin [--full | <upto>] | drift <page> <old> <new> <vX.Y.Z> | picture <page> <picture> <vX.Y.Z> | queue [--unfinished] | run [--full] | start [--full] | stopped <why>";
pub const HELP: &str = "the docs sweep's record (state/docsweep.json), its queue item and its tmux session (the maintainer, 2026-10-13: \"dont forget a docs sweep periodically to keep everything up to date, images docs etc\"). begin: the sweep starts; prints what it reads, up to <upto>; --full marks the daily read of every page. The release sweep runs after each tag and the full sweep once a day, each in the one session. drift, picture: the session found a page or a picture that shows an old look. queue: after the session, one docs item through queue-add; --unfinished: the session did not end READY. run: runs the sweep session in this process. start: starts it now in its own tmux session, none while it runs; --full for the full sweep.";

fn record_of(q: &Queue) -> PathBuf {
    DevHome::of(&q.tools).join("state/docsweep.json")
}

fn git(q: &Queue, args: &[&str]) -> Option<Vec<u8>> {
    let out = Command::new(&q.branch.bin)
        .arg("-C")
        .arg(&q.branch.repo)
        .args(args)
        .output()
        .ok()?;
    out.status.success().then_some(out.stdout)
}

fn on_main(q: &Queue, path: &str) -> Option<Vec<u8>> {
    git(q, &["show", &format!("origin/main:{path}")])
        .or_else(|| fs::read(q.branch.repo.join(path)).ok())
}

fn newest_release(q: &Queue) -> String {
    let tag = |at: &str| {
        git(q, &["describe", "--tags", "--abbrev=0", at])
            .map(|out| String::from_utf8_lossy(&out).trim().to_string())
    };
    tag("origin/main")
        .or_else(|| tag("HEAD"))
        .unwrap_or_default()
}

fn same_commit(q: &Queue, a: &str, b: &str, release: bool) -> bool {
    let commit = |name: &str| {
        git(
            q,
            &["rev-parse", "--verify", "-q", &format!("{name}^{{commit}}")],
        )
    };
    if a.is_empty() || b.is_empty() || commit(a).is_none() {
        return false;
    }
    commit(a) == commit(b) || (release && a.len() == 40 && commit(a) == commit(&format!("{b}^")))
}

fn normpath(path: &str) -> String {
    let rooted = path.starts_with('/');
    let mut parts: Vec<&str> = vec![];
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|p| *p != "..") => {
                parts.pop();
            }
            ".." if rooted => {}
            _ => parts.push(part),
        }
    }
    match (rooted, parts.is_empty()) {
        (true, _) => format!("/{}", parts.join("/")),
        (false, true) => ".".to_string(),
        (false, false) => parts.join("/"),
    }
}

fn tidy(q: &Queue, path: &str) -> String {
    if !path.starts_with('/') {
        return normpath(path);
    }
    let (repo, full) = (normpath(&q.branch.repo.to_string_lossy()), normpath(path));
    let (from, to): (Vec<&str>, Vec<&str>) = (repo.split('/').collect(), full.split('/').collect());
    let same = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let parts: Vec<&str> = std::iter::repeat_n("..", from.len() - same)
        .chain(to[same..].iter().copied())
        .collect();
    if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    }
}

fn pictures_on(q: &Queue, page: &str) -> Vec<String> {
    let text = String::from_utf8_lossy(&on_main(q, page).unwrap_or_default()).to_string();
    let folder = page.rsplit_once('/').map_or(".", |(folder, _)| folder);
    let mut found: Vec<String> = vec![];
    for link in picture_links(&text) {
        let path = normpath(&format!("{folder}/{link}"));
        if !found.contains(&path) && on_main(q, &path).is_some() {
            found.push(path);
        }
    }
    found
}

fn size_of(q: &Queue, picture: &str) -> String {
    let bytes = on_main(q, picture).unwrap_or_default();
    PngDpi::size(&bytes, "", Some(1)).map_or(String::new(), |(w, h)| format!("{w} × {h} px"))
}

struct Waits {
    title: String,
    text: String,
    files: Vec<PathBuf>,
}

fn waiting_items(q: &Queue, lane: &str) -> Vec<Waits> {
    let mut found: Vec<Waits> = vec![];
    for i in q.pairs.in_dir(lane) {
        let files = Pairs::files_of(&Pairs::rel_of("queued", lane, &i.id), &i)
            .iter()
            .map(|file| q.pairs.root.join(file))
            .collect();
        found.push(Waits {
            title: i.title.clone(),
            text: text_of(&i, &q.pairs.md(&i)),
            files,
        });
    }
    found.extend(
        q.pairs
            .in_dir(&format!("parked/{lane}"))
            .into_iter()
            .map(|i| Waits {
                title: i.title.clone(),
                text: text_of(&i, &q.pairs.md(&i)),
                files: vec![],
            }),
    );
    found
}

fn put(q: &Queue, text: &str, lane: &str) -> Result<(), Error> {
    let name = if lane == "app" {
        "docs-sweep".to_string()
    } else {
        format!("docs-sweep-{lane}")
    };
    let path = DevHome::of(&q.tools)
        .join("sessions")
        .join(format!("{name}.item"));
    fs::create_dir_all(DevHome::of(&q.tools).join("sessions"))
        .and_then(|()| fs::write(&path, text))
        .at(path.display().to_string())?;
    let told = queueadd::add_on(
        q,
        &[
            name,
            path.display().to_string(),
            "--force".to_string(),
            "--lane".to_string(),
            lane.to_string(),
        ],
    );
    if told.code == 0 {
        return Ok(());
    }
    Err(Error::Failed(
        told.err
            .lines()
            .rfind(|l| !l.trim().is_empty())
            .map_or(format!("queue-add exit {}", told.code), |l| {
                l.trim().to_string()
            }),
    ))
}

fn retire(old: &Waits) -> Vec<(&PathBuf, Vec<u8>)> {
    let held = old
        .files
        .iter()
        .filter_map(|file| fs::read(file).ok().map(|bytes| (file, bytes)))
        .collect();
    for file in &old.files {
        let _ = fs::remove_file(file);
    }
    held
}

fn restore(held: &[(&PathBuf, Vec<u8>)]) {
    for (file, bytes) in held {
        let _ = fs::write(file, bytes);
    }
}

#[derive(Default)]
struct Went {
    queued: Vec<String>,
    waiting: Vec<String>,
    failed: Vec<(String, String)>,
}

fn queue_lane(
    q: &Queue,
    lane: &str,
    pages: &[&String],
    drifts: &[Drift],
    named: &[Picture],
    day: &str,
    went: &mut Went,
) {
    let waiting = waiting_items(q, lane);
    let titles: Vec<&str> = waiting.iter().map(|w| w.title.as_str()).collect();
    let mut fresh: Vec<PageLines> = vec![];
    for page in pages {
        if still_queued(page, &titles) {
            went.waiting.push((*page).clone());
            continue;
        }
        let its: Vec<&Drift> = drifts.iter().filter(|d| d.page == **page).collect();
        let shown = if its.is_empty() {
            vec![]
        } else {
            pictures_on(q, page)
        };
        let listed = shown.into_iter().map(|picture| Picture {
            page: (*page).clone(),
            picture,
            version: String::new(),
        });
        let mut pictures: Vec<Picture> = vec![];
        for p in named
            .iter()
            .filter(|p| p.page == **page)
            .cloned()
            .chain(listed)
        {
            if !pictures.iter().any(|x| x.picture == p.picture) {
                pictures.push(p);
            }
        }
        fresh.push((
            (*page).clone(),
            bullets(page, &its, &pictures, |picture| size_of(q, picture)),
        ));
    }
    if fresh.is_empty() {
        return;
    }
    let old = waiting
        .iter()
        .find(|w| !w.files.is_empty() && is_sweep(&w.title));
    let (kept, extra) = old.map(|o| sweep_pages(&o.text)).unwrap_or_default();
    let held = old.map(retire).unwrap_or_default();
    let all: Vec<PageLines> = kept.into_iter().chain(fresh.iter().cloned()).collect();
    let put = put(q, &item::item(&all, day, &extra), lane);
    if put.is_err() {
        restore(&held);
    }
    for (page, _) in fresh {
        match &put {
            Ok(()) => went.queued.push(page),
            Err(why) => went.failed.push((page, why.to_string())),
        }
    }
}

fn list<T: serde::de::DeserializeOwned>(record: &Map<String, Value>, key: &str) -> Vec<T> {
    record
        .get(key)
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

fn queue(q: &Queue, finished: bool) -> Told {
    let record = object(&record_of(q));
    let (drifts, named): (Vec<Drift>, Vec<Picture>) =
        (list(&record, "drifts"), list(&record, "pictures"));
    let mut pages: Vec<&String> = vec![];
    for page in drifts
        .iter()
        .map(|d| &d.page)
        .chain(named.iter().map(|p| &p.page))
    {
        if swept(page) && !pages.contains(&page) {
            pages.push(page);
        }
    }
    let at = record
        .get("at")
        .and_then(Value::as_str)
        .filter(|at| !at.is_empty())
        .map_or_else(Queue::iso_now, String::from);
    let day: String = at.chars().take(10).collect();
    let mut lanes: Vec<&str> = vec![];
    for lane in pages.iter().map(|p| lane_of(p)) {
        if !lanes.contains(&lane) {
            lanes.push(lane);
        }
    }
    let mut went = Went::default();
    for lane in lanes {
        let its: Vec<&String> = pages
            .iter()
            .copied()
            .filter(|p| lane_of(p) == lane)
            .collect();
        queue_lane(q, lane, &its, &drifts, &named, &day, &mut went);
    }
    let wrote = update_record(&record_of(q), |r| {
        r.insert("queued".to_string(), json!(went.queued));
        r.insert("waiting".to_string(), json!(went.waiting));
        r.insert(
            "failed".to_string(),
            went.failed
                .iter()
                .map(|(page, why)| json!({"page": page, "why": why}))
                .collect(),
        );
        r.insert("finished".to_string(), json!(finished));
    });
    match wrote {
        Ok(()) => Told::said(format!(
            "{}\n",
            summary(&went.queued, &went.waiting, &went.failed)
        )),
        Err(why) => Told::failed(1, format!("docsweep queue: {why}")),
    }
}

fn begin(q: &Queue, upto: &str, full: bool) -> Told {
    let release = upto.is_empty();
    let upto = if release {
        newest_release(q)
    } else {
        upto.to_string()
    };
    let mut from = String::new();
    let wrote = update_record(&record_of(q), |r| {
        let last = if r.get("finished") == Some(&json!(true)) {
            "upto"
        } else {
            "from"
        };
        from = r
            .get(last)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let fresh = json!({"at": Queue::iso_now(), "from": from, "upto": upto, "finished": false, "full": full, "drifts": [], "pictures": [], "queued": [], "waiting": [], "failed": []});
        *r = fresh.as_object().cloned().unwrap_or_default();
    });
    match wrote {
        Ok(()) => {
            let upto = if same_commit(q, &from, &upto, release) {
                from.clone()
            } else {
                upto
            };
            Told::said(format!(
                "{{\"from\": {}, \"upto\": {}}}\n",
                json!(from),
                json!(upto)
            ))
        }
        Err(why) => Told::failed(1, format!("docsweep begin: {why}")),
    }
}

fn noted(q: &Queue, kind: &str, entry: Value, line: &str) -> Told {
    let wrote = update_record(&record_of(q), |r| {
        for k in ["drifts", "pictures"] {
            r.entry(k).or_insert(json!([]));
        }
        if let Some(notes) = r.get_mut(kind).and_then(Value::as_array_mut) {
            notes.push(entry);
        }
    });
    wrote.map_or_else(
        |why| Told::failed(1, format!("docsweep: {why}")),
        |()| Told::said(format!("{line}\n")),
    )
}

pub fn stopped(q: &Queue, why: &str) -> Told {
    update_record(&record_of(q), |r| {
        r.insert("stopped".to_string(), json!(why));
        r.insert("finished".to_string(), json!(false));
    })
    .map_or_else(
        |err| Told::failed(1, format!("docsweep stopped: {err}")),
        |()| Told::said(format!("{why}\n")),
    )
}

fn ran(q: &Queue, full: bool) -> Told {
    sweep::run(q, full);
    Told::said(String::new())
}

pub fn run_on(q: &Queue, args: &[String]) -> Told {
    let word = |i: usize| args.get(i).map_or("", String::as_str);
    match (word(0), args.len()) {
        ("begin", 1) => begin(q, "", false),
        ("begin", 2) if word(1) == "--full" => begin(q, "", true),
        ("begin", 2) => begin(q, word(1), false),
        ("drift", 5) => {
            let page = tidy(q, word(1));
            noted(
                q,
                "drifts",
                json!({"page": page, "old": word(2), "new": word(3), "version": word(4)}),
                &format!("drift on {page}"),
            )
        }
        ("picture", 4) => {
            let (page, picture) = (tidy(q, word(1)), tidy(q, word(2)));
            noted(
                q,
                "pictures",
                json!({"page": page, "picture": picture, "version": word(3)}),
                &format!("picture to re-shoot on {page}: {picture}"),
            )
        }
        ("queue", 1) => queue(q, true),
        ("queue", 2) if word(1) == "--unfinished" => queue(q, false),
        ("run", 1) => ran(q, false),
        ("run", 2) if word(1) == "--full" => ran(q, true),
        ("stopped", 2) => stopped(q, word(1)),
        ("start", 1 | 2) => {
            let full = word(1) == "--full";
            let world = Ship::at(&q.tools, "");
            Told::said(format!(
                "{}\n",
                sweep::start(&q.tools, &RealTmux, &mut |line| world.say(line), full)
            ))
        }
        _ => Told::failed(1, format!("usage: prw-dev run docsweep {ARGS}")),
    }
}

pub fn main(tools: &Path, args: &[String]) -> i32 {
    run_on(&Queue::at(tools), args).print()
}
