// The delete topic a groom cut opens (DECISIONS "Groom the queue", Then of 2026-11-14 00:59; ~/.pr-watch-dev/topics/groom-delete-topic.md):
// `groom cut <list> <title start> <file>` parks the item and writes `topics/delete-<id>.md` from the four lines in `<file>`, and
// `groom settle <id> delete|keep|later ["<why>"]` carries out the maintainer's pick and marks the topic settled.
use super::files::with_lock;
use super::groom::{changing, chop, note};
use super::told::Told;
use crate::cmds::devhome::DevHome;
use crate::error::Error;
use crate::queue::pairs::Pairs;
use crate::queue::Queue;
use crate::reader::items::lanes;
use std::fs;

const KEYS: [&str; 4] = ["Why:", "Replaced by:", "Proof:", "Lost if deleted:"];

/// The four lines a cut file must hold: `Why:`, `Replaced by:`, `Proof:` and `Lost if deleted:`
pub struct Cut {
    pub why: String,
    pub replaced: String,
    pub proof: String,
    pub lost: String,
}

impl Cut {
    /// The four lines from a cut file's text. A missing or empty one is refused
    pub fn read(text: &str) -> Result<Cut, Error> {
        let line = |key: &str| {
            text.lines()
                .find_map(|l| l.trim().strip_prefix(key).map(str::trim))
                .filter(|v| !v.is_empty())
                .map(str::to_string)
                .ok_or_else(|| Error::Refused(format!("missing {key}")))
        };
        let [why, replaced, proof, lost] = KEYS.map(line);
        Ok(Cut {
            why: why?,
            replaced: replaced?,
            proof: proof?,
            lost: lost?,
        })
    }

    /// The delete topic text for `topics/delete-<id>.md`
    #[allow(clippy::too_many_arguments)]
    pub fn topic(
        &self,
        title: &str,
        list: &str,
        id: &str,
        size: &str,
        kind: &str,
        was: &str,
        at: &str,
        restore: &str,
    ) -> String {
        let title = chop(title);
        let Cut {
            why,
            replaced,
            proof,
            lost,
        } = self;
        format!(
            "**Delete {list} \"{title}\"?**\n\
             State: waiting (the groom would delete it; it waits parked for your pick). Opened: {at}.\n\n\
             The groom would delete this item, so it parked it and opened this topic.\n\
             DECISIONS \"Groom the queue\" means checking every queued item against the latest decisions, Then of 2026-11-14 00:59.\n\n\
             Item: {list} {id}, {size}, {kind}.\n\
             Was: {was}\n\
             Now: parked, \"waits for the maintainer, delete or keep? Topic delete-{id}\".\n\
             Why: {why}\n\
             Replaced by: {replaced}\n\
             Proof: {proof}\n\
             Lost if deleted: {lost}\n\
             Restore after a delete: {restore}.\n\n\
             Your pick. The dev chat asks it as a quiz, then runs the line.\n\
             1. Delete it (Recommended): prw-dev run groom settle {id} delete\n\
             2. Keep it, as it was, never cut again for this why: prw-dev run groom settle {id} keep\n\
             3. Later, with your words as its Valuable line: prw-dev run groom settle {id} later \"<why>\"\n"
        )
    }
}

/// `groom cut <list> <title start> <file>`: parks the item and opens `topics/delete-<id>.md`
pub fn cut(q: &Queue, list: &str, start: &str, file: &str) -> Told {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) => return Told::failed(1, format!("groom cut: {file}: {e}")),
    };
    let lines = match Cut::read(&text) {
        Ok(lines) => lines,
        Err(why) => return Told::failed(1, format!("groom cut: {why}")),
    };
    let done = changing(q, "cut", list, start, |hit| {
        if q.is_building(hit.lane, &hit.title) {
            return Err(Error::Refused(format!("'{}' is building now", hit.title)));
        }
        let path = DevHome::of(&q.tools).join(format!("topics/delete-{}.md", hit.name));
        if fs::read_to_string(&path)
            .is_ok_and(|t| !t.lines().any(|l| l.starts_with("State: settled")))
        {
            return Err(Error::Refused(format!(
                "topics/delete-{}.md exists already",
                hit.name
            )));
        }
        let item = q
            .pairs
            .read(&Pairs::rel_of(hit.state, hit.lane, &hit.name))?;
        let want_why = lines.why.trim().to_lowercase();
        let kept = item.confirmed.iter().any(|c| {
            c.to_lowercase()
                .strip_prefix("kept, not cut")
                .and_then(|rest| rest.split_once("):"))
                .is_some_and(|(_, w)| w.trim() == want_why)
        });
        if kept {
            return Err(Error::Refused(format!(
                "{} was kept for that why already",
                hit.title
            )));
        }
        let was = match (hit.state, &item.parked) {
            ("parked", Some(p)) => format!("parked, \"{}\"", p.why),
            (s, _) => s.to_string(),
        };
        let restore = q
            .branch
            .git(&["rev-parse", "--short", "HEAD"])
            .stdout
            .trim()
            .to_string();
        let park_why = format!(
            "waits for the maintainer, delete or keep? Topic delete-{}",
            hit.name
        );
        q.park(hit.lane, &hit.name, &park_why)?;
        q.branch.save(&format!(
            "groom: {}: {} → topic delete-{}",
            chop(&hit.title),
            hit.state,
            hit.name
        ));
        let body = lines.topic(
            &hit.title,
            list,
            &hit.name,
            item.size.word(),
            item.kind.word(),
            &was,
            &Queue::now(),
            &restore,
        );
        Pairs::write_whole(&path, &body)?;
        Ok(())
    });
    done.map_or_else(
        |told| told,
        |(hit, ())| {
            note(q, "changed", list, &hit.title, &lines.why, "topic");
            Told::said(format!(
                "cut in {list}: {} → topics/delete-{}.md\n",
                hit.title, hit.name
            ))
        },
    )
}

/// The state and old parked why from a topic's `Was:` line
fn parse_was(line: &str) -> (&str, Option<&str>) {
    let rest = line.trim_end_matches('.');
    if let Some(why) = rest
        .strip_prefix("parked, \"")
        .and_then(|s| s.strip_suffix('"'))
    {
        ("parked", Some(why))
    } else {
        (rest, None)
    }
}

/// `groom settle <id> delete|keep|later ["<why>"]`: runs the maintainer's pick and marks the topic settled
pub fn settle(q: &Queue, id: &str, pick: &str, why: &str) -> Told {
    if pick == "later" && why.trim().is_empty() {
        return Told::failed(1, "groom settle: later needs a why".into());
    }
    let path = DevHome::of(&q.tools).join(format!("topics/delete-{id}.md"));
    let Ok(text) = fs::read_to_string(&path) else {
        return Told::failed(1, format!("groom settle: no topic topics/delete-{id}.md"));
    };
    let field = |prefix: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(prefix).map(str::trim))
    };
    let Some(state_line) = field("State: ") else {
        return Told::failed(
            1,
            format!("groom settle: topics/delete-{id}.md has no State line"),
        );
    };
    if !state_line.starts_with("waiting") {
        return Told::failed(1, format!("groom settle: delete-{id} is settled already"));
    }
    let opened = state_line
        .split_once("Opened: ")
        .map_or("", |(_, o)| o.trim_end_matches('.'));
    let list = field("Item: ")
        .and_then(|s| s.split_whitespace().next())
        .unwrap_or("");
    let Some(lane) = lanes().find(|(_, s)| *s == list).map(|(l, _)| l) else {
        return Told::failed(
            1,
            format!("groom settle: unknown list '{list}' in delete-{id}"),
        );
    };
    let (was_state, was_why) = parse_was(field("Was: ").unwrap_or("queued"));
    let cut_why = field("Why: ").unwrap_or("");
    if !q.branch.ensure() {
        return Told::failed(
            1,
            "groom settle: the queue folder ~/.pr-watch-dev/queue is not there (see queue.log)"
                .into(),
        );
    }
    std::env::remove_var("QUEUE_BY"); // the maintainer's pick, run by hand
    let res = with_lock(
        &DevHome::of(&q.tools).join("state/queue-folder.lock.d"),
        || -> Result<(), Error> {
            if !q
                .pairs
                .root
                .join(Pairs::rel_of("parked", lane, id))
                .exists()
            {
                return Err(Error::Refused(format!("{id} is not parked")));
            }
            let at = Queue::now();
            match pick {
                "delete" => q.remove(
                    lane,
                    id,
                    &format!("deleted on the maintainer's pick, topic delete-{id}"),
                )?,
                "keep" => {
                    let confirmed =
                        format!("kept, not cut (the maintainer, {}): {cut_why}", &at[..10]);
                    q.keep(lane, id, was_state, was_why, &confirmed)?;
                }
                "later" => {
                    q.later(lane, id, why)?;
                }
                _ => return Err(Error::Refused(format!("unknown pick '{pick}'"))),
            }
            q.branch.save(&format!("groom settle {id}: {pick}"));
            let settled = format!("State: settled ({at}; {pick}). Opened: {opened}.");
            let updated: String = text
                .lines()
                .map(|l| {
                    if l.starts_with("State: ") {
                        format!("{settled}\n")
                    } else {
                        format!("{l}\n")
                    }
                })
                .collect();
            Pairs::write_whole(&path, &updated)?;
            Ok(())
        },
    );
    match res.and_then(|r| r) {
        Ok(()) => Told::said(format!("settled delete-{id}: {pick}\n")),
        Err(e) => {
            q.not_queued(&format!("queue move: {e}"));
            Told::failed(1, format!("groom settle: {e}"))
        }
    }
}
