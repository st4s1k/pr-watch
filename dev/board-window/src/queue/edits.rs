// The verbs that make an item from text (the twin of queuedir.mjs's replace, replace-part, drop-part, fold and parkinbox): the item's
// words replaced, one part of a fold replaced or dropped, queued items folded into one, an inbox file kept parked. Each writes the
// folder and says one queue.log line; committing and pushing is `Queue::save`, called by cmds/queuedir.rs.
use super::pair::{md_of, pairs_in, read_item, rel_of, write_item, write_pair, write_whole, FOLDERS};
use super::text::{from_text, inbox_title, no_dots, slug_of, text_of, title_of_text};
use super::{by, now, Queue};
use crate::reader::items::{lanes, Item, Why};
use crate::reader::parts::{need_of, total_of_item};
use std::collections::{HashMap, HashSet};
use std::fs;
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

/// The inboxes under the tools folder, where the planners leave old .item files: the folder and the lane (the tools runner has none)
const INBOXES: [(&str, &str); 4] = [("inbox", "app"), ("inbox/bugs", "bugs"), ("inbox/tests", "tests"), ("inbox/refactor", "refactor")];

/// An id for the lane's own name: the title's slug, or "item" when it has none
fn slug(title: &str) -> String {
    Some(slug_of(title)).filter(|s| !s.is_empty()).unwrap_or_else(|| "item".to_string())
}

/// Words that open with a bold title (a bullet or a number before it is fine)
static TITLED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(?:- |\d+\. )?\*\*").expect("a fixed pattern"));

/// `part` as the item's part file: its path under items/, or that file's name
fn part_of(old: &Item, part: &str) -> Result<String, String> {
    let name = |p: &str| p.rsplit('/').next().unwrap_or(p).to_string();
    old.content.iter().find(|p| *p == part || name(p) == part).cloned().ok_or_else(|| {
        format!("{}: no part '{part}' (its parts: {})", old.id, old.content.iter().map(|p| name(p)).collect::<Vec<_>>().join(", "))
    })
}

impl Queue {
    /// A title with its full stops off, its item's id, for each queued item of the lane (what "Pinned: after <title>" names)
    fn titles_of(&self, lane: &str) -> HashMap<String, String> {
        self.items_in("queued", lane).into_iter().map(|f| (no_dots(&f.title), f.name)).collect()
    }

    /// A new id for the item `name`: `name`, or `name-2`, `-3` ... while an .md of that name is taken (ids are unique in every lane and state)
    fn fresh_id(&self, name: &str) -> String {
        let mut id = name.to_string();
        let mut n = 2;
        while self.root.join(format!("items/{id}.md")).exists() {
            id = format!("{name}-{n}");
            n += 1;
        }
        id
    }

    /// Why a part need (id#N) of `needs` cannot be: its item (any lane, any state) has fewer parts, or none; none when each can. A need
    /// on an item not in the queue folders is kept as written, as a bare need is
    fn part_fault_of(&self, needs: &[String]) -> Option<String> {
        let total_of = |id: &str| {
            lanes().flat_map(|(lane, _)| FOLDERS.map(|d| format!("{d}{lane}")))
                .find_map(|dir| pairs_in(&self.root, &dir).into_iter().find(|i| i.id == id))
                .map(|own| total_of_item(own.content.len(), &md_of(&self.root, &own)))
        };
        needs.iter().find_map(|need| {
            let (id, part) = need_of(need);
            let (part, total) = (part?, total_of(id)?);
            if total.is_some_and(|t| part <= t) {
                return None;
            }
            Some(format!("needs {need}: {id} has {}", total.map_or("no parts".to_string(), |t| format!("{t} parts"))))
        })
    }

    /// The item's whole text replaced by `text`: its fields and .md made from the text again; the fault's line when the text makes no
    /// item. What a text cannot hold stays: the group, the steps and the .md after the first. Words that open without a bold title
    /// keep the item's own head: title, tag, Queued ... `state`: where the item stands (queued, later, parked or done); an item keeps
    /// the queued, valuable, parked, cut and done fields the new text does not give. The first text goes to the item's own first file,
    /// whatever its name (a fold's parts after it stay as they are)
    pub fn replace(&self, lane: &str, name: &str, text: &str, state: &str) -> Result<(), String> {
        let old = read_item(&self.root, &self.pair_at(state, lane, name)?)?;
        let titled = TITLED.is_match(text);
        let headed = if titled { text.to_string() } else { text_of(&old, "") + text };
        let got = from_text(name, lane, &headed, &self.titles_of(lane))?;
        if let Some(fault) = self.part_fault_of(&got.item.needs) {
            return Err(format!("{name}: {fault}"));
        }
        let item = Item {
            queued: got.item.queued.or(old.queued),
            valuable: got.item.valuable.or(old.valuable),
            parked: got.item.parked.or(old.parked),
            cut: got.item.cut.or(old.cut),
            done: got.item.done.or(old.done),
            group: old.group,
            steps: old.steps,
            content: old.content,
            ..got.item
        };
        write_pair(&self.root, state, &item, &got.md).map(|_| ())
    }

    /// The text of the part `part` of the item (queued, later, parked or done) replaced by `text`, the others untouched; why not when
    /// the item has no such part
    pub fn replace_part(&self, lane: &str, name: &str, part: &str, text: &str, state: &str) -> Result<(), String> {
        let old = read_item(&self.root, &self.pair_at(state, lane, name)?)?;
        write_whole(&self.root.join(part_of(&old, part)?), text)
    }

    /// The part `part` taken out of the item's content and its file removed; why not when it is no part or the item's last
    pub fn drop_part(&self, lane: &str, name: &str, part: &str, state: &str) -> Result<(), String> {
        let old = read_item(&self.root, &self.pair_at(state, lane, name)?)?;
        let gone = part_of(&old, part)?;
        if old.content.len() < 2 {
            return Err(format!("{}: '{part}' is its last part; remove the item instead", old.id));
        }
        let left = Item { content: old.content.iter().filter(|p| **p != gone).cloned().collect(), ..old };
        write_item(&self.root, state, &left)?;
        let _ = fs::remove_file(self.root.join(gone)); // after the JSON: a crash between leaves a stray file, which sync removes
        Ok(())
    }

    /// The queued items `ids` of `lane` folded into one new item titled `title`, of size `size`: their text files in order, the kind of
    /// the first, the earliest queued time, pinned when any is, their Confirmed and Waits lines joined, their needs joined (but not
    /// those on one another). Each part's JSON goes, its .md stays; every need on a part now names the fold. The new id, or why not
    /// (nothing written) when a part is missing or building
    pub fn fold(&self, lane: &str, size: &str, title: &str, ids: &[&str]) -> Result<String, String> {
        if ids.iter().collect::<HashSet<_>>().len() != ids.len() {
            return Err("fold: an item named twice".to_string());
        }
        let parts = ids.iter().map(|id| read_item(&self.root, &rel_of("queued", lane, id))).collect::<Result<Vec<_>, _>>()?;
        if let Some(building) = parts.iter().find(|p| self.is_building(lane, &p.title)) {
            return Err(format!("{}: building now, fold it after the build ends", building.id));
        }
        let base = slug(title);
        let mut id = self.fresh_id(&base);
        let mut n = 2;
        let taken = |id: &str| lanes().any(|(l, _)| FOLDERS.iter().any(|d| self.root.join(format!("{d}{l}/{id}.json")).exists()));
        while taken(&id) {
            id = format!("{base}-{n}"); // a fold has no .md of its own: its id is free only when no JSON has it
            n += 1;
        }
        let joined = |key: fn(&Item) -> Vec<String>| parts.iter().flat_map(key).collect::<Vec<_>>();
        let mut needs: Vec<String> = vec![];
        for need in joined(|p| p.needs.clone()).into_iter().filter(|n| !ids.contains(&need_of(n).0)) {
            if !needs.contains(&need) {
                needs.push(need);
            }
        }
        let size = serde_json::from_value(serde_json::json!(size)).map_err(|e| format!("{}: {e}", rel_of("queued", lane, &id)))?;
        let made = Item {
            id: id.clone(), title: title.to_string(), size, kind: parts[0].kind.clone(), lane: lane.to_string(),
            content: joined(|p| p.content.clone()), queued: parts.iter().filter_map(|p| p.queued.clone()).min(),
            pinned: parts.iter().any(|p| p.pinned == Some(true)).then_some(true), retry: None,
            confirmed: joined(|p| p.confirmed.clone()), waits: joined(|p| p.waits.clone()), needs, group: None,
            steps: parts.iter().flat_map(|p| p.steps.clone()).collect(), valuable: None, parked: None, cut: None, done: None, vip: None,
        };
        write_item(&self.root, "queued", &made)?;
        for part in ids {
            let _ = fs::remove_file(self.root.join(rel_of("queued", lane, part))); // after the new JSON: nothing is lost on a crash
        }
        self.retarget(ids, Some(&id), &format!("folded into {title}"));
        self.say(&format!("{lane}: folded {} items into {title} by {}", ids.len(), by()));
        Ok(id)
    }

    /// `text` written as a parked pair of the lane with `why` (a cut when it starts "cut: "); its id (`name`, or `name-2`, `-3` ... when
    /// taken), or why not
    fn write_parked(&self, lane: &str, name: &str, text: &str, why: &str) -> Result<String, String> {
        let id = self.fresh_id(name);
        let got = from_text(&id, lane, text, &self.titles_of(lane))?;
        let mark = |w: &str| Some(Why { at: now(), why: w.to_string() });
        let (parked, cut) = match why.strip_prefix("cut: ") {
            Some(cut) => (None, mark(cut)),
            None => (mark(why), None),
        };
        write_pair(&self.root, "parked", &Item { parked, cut, ..got.item }, &got.md)?;
        Ok(id)
    }

    /// The inbox file (dev/inbox/, inbox/bugs/, inbox/tests/, inbox/refactor/) whose title is `title` kept in parked/<lane>/ with `why`,
    /// the file out of the inbox (the board's Park on a row the runner has not yet put in a queue). The title; none when no file; why not
    /// when the file makes no item (it stays)
    pub fn park_inbox(&self, title: &str, why: &str) -> Result<Option<String>, String> {
        let want = no_dots(title);
        for (dir, lane) in INBOXES {
            let dir = self.tools.join(dir);
            let found = inbox_files(&dir).into_iter().find(|(_, text)| no_dots(&inbox_title(text)) == want || no_dots(&title_of_text(text)) == want);
            let Some((file, text)) = found else { continue };
            let text = text.trim_end();
            let own = title_of_text(text);
            let own = if own.is_empty() { title.to_string() } else { own };
            self.write_parked(lane, &slug(&own), text, why)?;
            let _ = fs::remove_file(dir.join(file));
            return Ok(Some(own));
        }
        Ok(None)
    }

}

/// The old .item files of an inbox folder, by name: (file name, text)
fn inbox_files(dir: &Path) -> Vec<(String, String)> {
    let mut names: Vec<String> = fs::read_dir(dir).map(|e| e.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect()).unwrap_or_default();
    names.retain(|n| n.ends_with(".item") && !n.starts_with('.'));
    names.sort();
    names.into_iter().filter_map(|n| fs::read_to_string(dir.join(&n)).ok().map(|t| (n, t))).collect()
}
