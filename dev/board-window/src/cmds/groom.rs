use super::files::{object, update_record, with_lock};
use super::groomcut;
use super::groomrun::{groom_on, real, sweep_then};
use super::told::Told;
use crate::cmds::devhome::DevHome;
use crate::error::Error;
use crate::queue::checks::Checks;
use crate::queue::pairs::Pairs;
use crate::queue::Queue;
use crate::reader::items::{is_sha, lanes};
use crate::reader::order::Order;
use crate::reader::Kept;
use serde_json::{json, Map, Value};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

pub const ARGS: &str = "turn <folder> <queue|bugs> <title> | begin <queues|tools|all> | drop <queue|bugs|refactor|tools> <title start> <why> | cut <queue|bugs|refactor|tools> <title start> <file> | settle <id> <delete|keep|later> [why] | move <queue|bugs|refactor|tools> <title start> <queued|later|parked|done|queue|bugs|refactor|tools> <why> | words <queue|bugs|refactor|tools> <title start> <file> | summary <queues|tools|all> | sweep | <queues|tools> [<Queue|Bugs|Refactor|tools> <title>...]";
pub const HELP: &str = "the queues kept in order by themselves (the maintainer, 2026-10-07: \"you can even groom the queue\"). turn: a runner started that item, its list's turn moves on. begin, <queues|tools>: a groom session starts, or runs (with the titles a runner just added to that list). sweep: the model sweep when one is due. It waits while another groom runs, then grooms what was added meanwhile. drop: it drops a fold part, a split or a replaced item. cut: parks an item and opens topics/delete-<id>.md. settle: carries out the maintainer's pick on a delete topic. move: moves an item between states or lanes. words: an item's text rewritten from a file. summary: what the session did, in one line for state/queue.log.";

const LISTS: [&str; 4] = ["queue", "bugs", "refactor", "tools"];

fn scope(name: &str) -> Option<&'static [&'static str]> {
    match name {
        "queues" => Some(&LISTS[..3]),
        "tools" => Some(&LISTS[3..]),
        "all" => Some(&LISTS),
        _ => None,
    }
}

pub(super) fn chop(title: &str) -> &str {
    title.trim_end_matches('.')
}

fn turn(q: &Queue, folder: &str, word: &str, title: &str) -> Told {
    let folder = Path::new(folder);
    let name = folder.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let items = Pairs::at(folder.parent().unwrap_or(folder)).in_dir(name);
    let key = lanes()
        .find(|(f, _)| *f == name)
        .map_or(word, |(_, state)| state);
    let id = lanes()
        .find(|(_, state)| *state == key)
        .map_or(key, |(id, _)| id);
    let state = DevHome::of(&q.tools).join("state");
    let file = state.join("queue-turns.json");
    let mut err = String::new();
    if fs::read_to_string(&file)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .is_none()
    {
        let fresh = update_record(&file, |r| {
            *r = lanes().map(|(id, _)| (id.to_string(), json!(0))).collect();
        });
        err = fresh.err().map_or(
            "queue turns: no state/queue-turns.json, starting at the first S\n".to_string(),
            |why| format!("queue turns: {why}\n"),
        );
    }
    let from = Order::saved_turn(&mut Kept::default(), &state, id, key);
    let order = Order {
        items: &items,
        turn: from,
        now: jiff::Timestamp::now(),
    };
    if let Some(next) = order.turn_past(title) {
        let to = if state.join(".lane-ids").exists() {
            id
        } else {
            key
        };
        let wrote = update_record(&file, |r| {
            r.remove(if to == id { key } else { id });
            r.insert(to.to_string(), json!(next));
        });
        if let Err(why) = wrote {
            let _ = writeln!(err, "queue turns: {why}");
        }
    }
    Told {
        code: 0,
        out: String::new(),
        err,
    }
}

fn record_of(q: &Queue) -> std::path::PathBuf {
    DevHome::of(&q.tools).join("state/groom.json")
}

fn begin(q: &Queue, lists: &[&str]) -> Told {
    let done = update_record(&record_of(q), |r| {
        r.insert("at".to_string(), json!(Queue::iso_now()));
        for kind in ["dropped", "changed"] {
            let notes = r
                .get(kind)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let kept = notes
                .into_iter()
                .filter(|n| !n["list"].as_str().is_some_and(|l| lists.contains(&l)))
                .collect();
            r.insert(kind.to_string(), Value::Array(kept));
        }
        r.remove("asks");
    });
    done.map_or_else(
        |why| Told::failed(1, format!("groom begin: {why}")),
        |()| Told::said(String::new()),
    )
}

pub(super) fn note(q: &Queue, kind: &str, list: &str, title: &str, why: &str, to: &str) {
    let _ = update_record(&record_of(q), |r| {
        r.entry("at").or_insert(json!(""));
        for k in ["dropped", "changed"] {
            r.entry(k).or_insert(json!([]));
        }
        if let Some(notes) = r.get_mut(kind).and_then(Value::as_array_mut) {
            notes.push(json!({"list": list, "title": chop(title), "why": why, "to": to}));
        }
    });
}

pub(super) struct Hit {
    pub(super) lane: &'static str,
    pub(super) name: String,
    pub(super) state: &'static str,
    pub(super) title: String,
}

pub(super) fn seek(q: &Queue, list: &str, start: &str) -> Option<Hit> {
    let lane = lanes().find(|(_, state)| *state == list)?.0;
    [true, false].into_iter().find_map(|exact_only| {
        ["queued", "later", "parked"].into_iter().find_map(|state| {
            let name = q.find(lane, start, state, exact_only)?;
            let title = q.title_in(lane, &name, state);
            Some(Hit {
                lane,
                name,
                state,
                title,
            })
        })
    })
}

pub(super) fn changing<T>(
    q: &Queue,
    verb: &str,
    list: &str,
    start: &str,
    change: impl FnOnce(&Hit) -> Result<T, Error>,
) -> Result<(Hit, T), Told> {
    if !q.branch.ensure() {
        return Err(Told::failed(
            1,
            format!(
                "groom {verb}: the queue folder ~/.pr-watch-dev/queue is not there (see queue.log)"
            ),
        ));
    }
    let Some(hit) = seek(q, list, start) else {
        return Err(Told::failed(
            1,
            format!(
                "groom {verb}: no item of {list} starts with {}",
                Checks::py_repr(start)
            ),
        ));
    };
    std::env::set_var("QUEUE_BY", "the groom");
    match with_lock(
        &DevHome::of(&q.tools).join("state/queue-folder.lock.d"),
        || change(&hit),
    )
    .and_then(|went| went)
    {
        Ok(went) => Ok((hit, went)),
        Err(why) => {
            q.not_queued(&format!("queue move: {why}"));
            Err(Told::failed(1, format!("groom {verb}: {why}")))
        }
    }
}

fn dropped(q: &Queue, list: &str, start: &str, why: &str) -> Told {
    if !Queue::is_replaced(why) {
        return Told::failed(1, "groom drop: a cut, use groom cut".into());
    }
    let done = changing(q, "drop", list, start, |hit| {
        let to = if hit.state == "queued" {
            q.drop(hit.lane, &hit.name, why)?
        } else {
            q.remove(hit.lane, &hit.name, why).map(|()| "deleted")?
        };
        q.branch.save(&format!("dropped: {}", hit.title));
        Ok(to)
    });
    done.map_or_else(
        |told| told,
        |(hit, to)| {
            note(q, "dropped", list, &hit.title, why, to);
            Told::said(format!("dropped from {list}: {}\n", hit.title))
        },
    )
}

fn moved(q: &Queue, list: &str, start: &str, to: &str, why: &str) -> Told {
    let to_lane = lanes().find(|(_, state)| *state == to).map(|(l, _)| l);
    if !matches!(to, "queued" | "later" | "parked" | "done") && to_lane.is_none() {
        return Told::failed(
            1,
            format!(
                "groom move: to queued, later, parked, done or a list, not {}",
                Checks::py_repr(to)
            ),
        );
    }
    let done = changing(q, "move", list, start, |hit| {
        if matches!(to, "queued" | "later") && hit.state == to {
            return Err(Error::Refused(format!("{} is {to} already", hit.title)));
        }
        if (matches!(to, "later" | "parked") || to_lane.is_some())
            && q.is_held(hit.lane, &hit.title)
        {
            return Err(Error::Refused(format!(
                "'{}' is held by a build session, skipped",
                hit.title
            )));
        }
        match (to, hit.state) {
            ("later", _) => q.later(hit.lane, &hit.name, why),
            ("queued", "later") => q.queue_it(hit.lane, &hit.name),
            ("queued", _) => q.unpark(hit.lane, &hit.name, why),
            ("parked", _) => q.park(hit.lane, &hit.name, why),
            ("done", _) => {
                let Some(mark) = why
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .find(|t| is_sha(t))
                else {
                    return Err(Error::Refused(format!(
                        "done needs a commit sha, not {}",
                        Checks::py_repr(why)
                    )));
                };
                q.done(hit.lane, &hit.name, mark)
            }
            _ => q.move_lane(hit.lane, &hit.name, to_lane.unwrap_or(to), hit.state, why),
        }?;
        q.branch.save(&format!(
            "groom: {}: {} → {to}",
            chop(&hit.title),
            hit.state
        ));
        Ok(())
    });
    done.map_or_else(
        |told| told,
        |(hit, ())| {
            note(q, "changed", list, &hit.title, why, to);
            Told::said(format!(
                "moved in {list}: {}: {} → {to}\n",
                hit.title, hit.state
            ))
        },
    )
}

fn reworded(q: &Queue, list: &str, start: &str, file: &str) -> Told {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) => return Told::failed(1, format!("groom words: {file}: {e}")),
    };
    let done = changing(q, "words", list, start, |hit| {
        q.replace(hit.lane, &hit.name, &text, hit.state)?;
        q.branch
            .save(&format!("groom: words of {}", chop(&hit.title)));
        Ok(())
    });
    done.map_or_else(
        |told| told,
        |(hit, ())| {
            note(
                q,
                "changed",
                list,
                &hit.title,
                "words rewritten",
                "reworded",
            );
            Told::said(format!("reworded in {list}: {}\n", hit.title))
        },
    )
}

pub fn summary(record: &Map<String, Value>, lists: &[&str]) -> String {
    let word = |n: &Value, key: &str| n[key].as_str().unwrap_or("").to_string();
    let mine = |kind: &str| -> Vec<Value> {
        let notes = record
            .get(kind)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        notes
            .into_iter()
            .filter(|n| n["list"].as_str().is_some_and(|l| lists.contains(&l)))
            .collect()
    };
    let (dropped, changed) = (mine("dropped"), mine("changed"));
    let is_fold = |n: &&Value| word(n, "why").starts_with("folded into");
    let to = |want: &'static str| move |n: &&Value| n["to"] == want;
    let unfolded: Vec<&Value> = dropped.iter().filter(|n| !is_fold(n)).collect();
    let later: Vec<&Value> = unfolded
        .iter()
        .copied()
        .chain(&changed)
        .filter(to("later"))
        .collect();
    let deleted: Vec<&Value> = unfolded
        .iter()
        .copied()
        .filter(|n| n["to"] == "deleted" || n["to"] == "left")
        .collect();
    let part = |notes: Vec<&Value>, what: &str, always: bool| -> Option<String> {
        let each: Vec<String> = notes
            .iter()
            .map(|n| {
                format!(
                    "{} ({}: {})",
                    word(n, "title"),
                    word(n, "list"),
                    word(n, "why")
                )
            })
            .collect();
        (always || !each.is_empty()).then(|| {
            format!(
                "{} {what}{}{}",
                each.len(),
                if each.is_empty() { "" } else { ": " },
                each.join("; ")
            )
        })
    };
    let parts = [
        part(later, "to later", true),
        part(
            changed.iter().filter(to("queued")).collect(),
            "to queued",
            false,
        ),
        part(
            changed.iter().filter(to("parked")).collect(),
            "parked",
            false,
        ),
        part(changed.iter().filter(to("done")).collect(), "done", false),
        part(
            changed
                .iter()
                .filter(|n| n["to"].as_str().is_some_and(|t| LISTS.contains(&t)))
                .collect(),
            "to another lane",
            false,
        ),
        part(deleted, "deleted", true),
        part(dropped.iter().filter(is_fold).collect(), "folded", false),
        part(
            dropped.iter().filter(|n| n.get("to").is_none()).collect(),
            "cut",
            false,
        ),
        part(
            changed.iter().filter(to("reworded")).collect(),
            "reworded",
            false,
        ),
        part(
            changed.iter().filter(to("topic")).collect(),
            "to a delete topic",
            false,
        ),
    ];
    parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

pub fn run_on(q: &Queue, args: &[String]) -> Told {
    let word = |i: usize| args.get(i).map_or("", String::as_str);
    let list = LISTS.contains(&word(1));
    match (word(0), args.len(), scope(word(1))) {
        ("turn", 4, _) if lanes().any(|(_, state)| state == word(2)) => {
            turn(q, word(1), word(2), word(3))
        }
        ("begin", 2, Some(lists)) => begin(q, lists),
        ("drop", 4, _) if list => dropped(q, word(1), word(2), word(3)),
        ("cut", 4, _) if list => groomcut::cut(q, word(1), word(2), word(3)),
        ("settle", 3 | 4, _) if matches!(word(2), "delete" | "keep" | "later") => {
            groomcut::settle(q, word(1), word(2), word(3))
        }
        ("move", 5, _) if list => moved(q, word(1), word(2), word(3), word(4)),
        ("words", 4, _) if list => reworded(q, word(1), word(2), word(3)),
        ("summary", 2, Some(lists)) => {
            Told::said(format!("{}\n", summary(&object(&record_of(q)), lists)))
        }
        _ => Told::failed(2, format!("usage: prw-dev run groom {ARGS}")),
    }
}

pub fn main(tools: &Path, args: &[String]) -> i32 {
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["sweep"] => {
            sweep_then(
                &mut real(tools, "all"),
                &mut [&mut real(tools, "queues"), &mut real(tools, "tools")],
            );
        }
        [scope @ ("queues" | "tools")] => {
            groom_on(&mut real(tools, scope), "", &[]);
        }
        [scope @ ("queues" | "tools"), list @ ("Queue" | "Bugs" | "Refactor" | "tools"), _, ..] => {
            groom_on(&mut real(tools, scope), list, &args[2..]);
        }
        _ => return run_on(&Queue::at(tools), args).print(),
    }
    0
}
