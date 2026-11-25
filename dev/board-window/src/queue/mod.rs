// The queue as a folder of item files, in Rust (the twin of what runner/ts/queuedir.mjs and item.mjs did; the dev tools' part 4): the pairs
// (pairs.rs, all.rs), the worktree of branch `queue` and git on it (branch.rs, ran.rs), the checks of a new item's text (checks.rs,
// scrub.rs), the VIP marks (vip.rs) and the old text of an item (text.rs). `Queue` itself (this file) holds the verbs: a new item and
// its place, replace and fold, the moves between the folders, and the sync of files written by hand. The folder is dev/queue, the
// worktree of a branch of its own; every change is one commit there, pushed at once. Every writer (queuedir, queue-add, the
// groom's verbs) takes the one lock state/queue-folder.lock.d; node only reads the folder now, and its tests still add to it.
pub mod all;
pub mod branch;
pub mod checks;
pub mod found;
pub mod pairs;
pub mod partfiles;
pub mod pictures;
pub mod ran;
pub mod scrub;
pub mod specs;
pub mod text;
pub mod vip;

use self::all::All;
use self::branch::Branch;
use self::found::Found;
use self::pairs::Pairs;
use self::partfiles::PartFiles;
use self::text::{from_text, no_dots, slug, slug_of, text_of, title_of_text};
use self::vip::Vip;
use crate::cmds::devhome::DevHome;
use crate::cmds::files;
use crate::control::builder::LaneBuilder;
use crate::control::stopworld::RealEnds;
use crate::reader::building::open_start;
use crate::reader::items::{dots_off, is_version, lanes, same_title, Done, Item, Why};
use crate::reader::lanes::{split, stamp_at, start_item};
use crate::reader::order::Order;
use crate::reader::parts::{lines_of, need_of, total_of_item};
use crate::reader::Kept;
use crate::Error;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

pub const BRANCH: &str = "queue";
const REPEAT_SECS: i64 = 12 * 3600; // the same "not queued:" line is not said again for this long
const MAX_STRAYS: usize = 5; // more files than this at once is a fault, not a stray (2026-11-08: 174 lost)

/// A why that says the item shipped, is done, passes on main, lives on in another one or was brought back: the item leaves
/// outright, git on `queue` keeps its text (it was queuedir.ts's REPLACED)
static REPLACED: LazyLock<fancy_regex::Regex> = LazyLock::new(|| {
    fancy_regex::Regex::new(r"(?i)queued in the same commit|merged in the|merged into|folded into|split into|^split\b|move-out items dropped|re-planned|^unparked\b|passes on main|passes in|done, no session|^done\b|^fixed\b|\bbuilt (?:as|in [0-9a-f])\b|^built\b|(?<!drops a |\(|never |not )\bshipped\b|^in [0-9a-f]{7,40}\b")
        .expect("a fixed pattern")
});

/// Words that open with a bold title (a bullet or a number before it is fine)
static TITLED: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"^\s*(?:- |\d+\. )?\*\*").expect("a fixed pattern"));

/// The queue folder of one tools folder, and the git it runs there
pub struct Queue {
    pub tools: PathBuf,
    pub branch: Branch,
    pub pairs: Pairs,
}

impl Queue {
    /// The queue of this tools folder: the clone is PR_WATCH_REPO or the folder around it; git is QUEUE_GIT (a fixed path, not a
    /// search through PATH), and one hung call ends after QUEUE_GIT_TIMEOUT_MS (60 s)
    pub fn at(tools: &Path) -> Queue {
        let env = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
        let ms = env("QUEUE_GIT_TIMEOUT_MS")
            .and_then(|v| v.to_str()?.parse::<u64>().ok())
            .filter(|n| *n > 0)
            .unwrap_or(60000);
        Queue::new(
            tools,
            env("PR_WATCH_REPO")
                .map(PathBuf::from)
                .unwrap_or_else(|| tools.parent().unwrap_or(tools).to_path_buf()),
            env("QUEUE_GIT")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/usr/bin/git")),
            Duration::from_millis(ms),
        )
    }

    /// The queue of `tools` in the clone `repo`, with `git_bin` run under `timeout`; its folder is `tools/queue`
    pub fn new(tools: &Path, repo: PathBuf, git_bin: PathBuf, timeout: Duration) -> Queue {
        let root = DevHome::of(&tools).join(BRANCH);
        Queue {
            tools: tools.to_path_buf(),
            branch: Branch {
                tools: tools.to_path_buf(),
                repo,
                root: root.clone(),
                bin: git_bin,
                timeout,
            },
            pairs: Pairs { root },
        }
    }

    /// Who made a change: QUEUE_BY (the runner or the groom say so), else by hand
    pub fn by() -> String {
        std::env::var("QUEUE_BY")
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "hand".to_string())
    }

    /// This Mac's time as "YYYY-MM-DD HH:MM"
    pub fn now() -> String {
        jiff::Zoned::now().strftime("%Y-%m-%d %H:%M").to_string()
    }

    /// This Mac's time as "YYYY-MM-DDTHH:MM:SS", as the records of state/ hold a time
    pub fn iso_now() -> String {
        jiff::Zoned::now().strftime("%Y-%m-%dT%H:%M:%S").to_string()
    }

    /// One line in queue.log, as the runners write theirs
    pub fn say(&self, line: &str) {
        self.branch.say(line);
    }

    /// "not queued: <line>" in queue.log (the line the board's Errors shows), once in 12 hours whatever process says it
    pub fn not_queued(&self, line: &str) {
        let text = format!("  not queued: {line}");
        let log = fs::read_to_string(DevHome::of(&self.tools).join("state/queue.log"))
            .unwrap_or_default();
        let now = jiff::Timestamp::now().as_second();
        let said = log.lines().rev().take(300).any(|l| {
            l.get(16..).is_some_and(|t| t.trim() == text.trim())
                && stamp_at(l).is_some_and(|at| now - at.as_second() < REPEAT_SECS)
        });
        if !said {
            files::say(&self.tools, &text);
        }
    }

    /// Whether a drop's `why` says the item leaves outright
    pub fn is_replaced(why: &str) -> bool {
        REPLACED.is_match(why).unwrap_or(false)
    }

    fn dir_of(state: &str, lane: &str) -> String {
        if state == "queued" {
            lane.to_string()
        } else {
            format!("{state}/{lane}")
        }
    }

    /// The item without its parked, cut and retry fields
    fn unmarked(i: Item) -> Item {
        Item {
            parked: None,
            cut: None,
            retry: None,
            ..i
        }
    }

    /// The indexes of `parts` in build order: as asked, each one after the parts it needs (a need on a part counts as on its item)
    fn in_needs_order(parts: &[Item]) -> Vec<usize> {
        fn place(parts: &[Item], at: usize, order: &mut Vec<usize>, seen: &mut Vec<bool>) {
            if std::mem::replace(&mut seen[at], true) {
                return; // placed, or a loop of needs
            }
            for need in &parts[at].needs {
                if let Some(owner) = parts.iter().position(|p| p.id == need_of(need).0) {
                    place(parts, owner, order, seen);
                }
            }
            order.push(at);
        }
        let (mut order, mut seen) = (vec![], vec![false; parts.len()]);
        for at in 0..parts.len() {
            place(parts, at, &mut order, &mut seen);
        }
        order
    }

    /// A text without its "Built in <N> parts" line
    fn no_parts_line(text: &str) -> String {
        text.lines()
            .filter(|l| !(l.starts_with("Built in ") && l.contains(" parts")))
            .map(|l| format!("{l}\n"))
            .collect()
    }

    /// `part` as the item's part file: its path under items/, or that file's name
    fn part_of(old: &Item, part: &str) -> Result<String, Error> {
        let name = |p: &str| p.rsplit('/').next().unwrap_or(p).to_string();
        old.content
            .iter()
            .find(|p| *p == part || name(p) == part)
            .cloned()
            .ok_or_else(|| {
                Error::Refused(format!(
                    "{}: no part '{part}' (its parts: {})",
                    old.id,
                    old.content
                        .iter()
                        .map(|p| name(p))
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
            })
    }

    /// `text` (the old "**title** *(S · kind)*" text) as a new pair in the lane's queue, or in later/ when it is Placed last; the id
    /// it got (`name`, or `name-2`, `-3` ... when taken), or why not (nothing written)
    pub fn add(&self, lane: &str, name: &str, text: &str) -> Result<String, Error> {
        let id = self.fresh_id(name);
        let got = from_text(&id, lane, text, &self.titles_of(lane))?;
        if let Some(fault) = self.part_fault_of(&got.item.needs) {
            return Err(Error::Refused(format!("{id}: {fault}")));
        }
        self.pairs.write_pair(
            if got.later { "later" } else { "queued" },
            &got.item,
            &got.md,
        )?;
        Ok(id)
    }

    /// Where `text` would stand among the lane's items as the runner reads them (the lane's saved turn): its place (1 for the top) and
    /// the titles of the other items in order. A text that makes no item, or one placed last, stands last
    pub fn place(&self, lane: &str, text: &str) -> (usize, Vec<String>) {
        let mut items = self.pairs.in_dir(lane);
        let count = items.len();
        let made = from_text("new-item", lane, text, &self.titles_of(lane)).ok();
        let last = made.as_ref().is_none_or(|m| m.later);
        if let Some(made) = made {
            items.push(made.item);
        }
        let ids = lanes()
            .find(|(folder, _)| *folder == lane)
            .unwrap_or((lane, lane));
        let now = jiff::Timestamp::now();
        let turn = Order::saved_turn(
            &mut Kept::default(),
            &DevHome::of(&self.tools).join("state"),
            ids.0,
            ids.1,
        );
        let ordered = Order {
            items: &items,
            turn,
            now,
        }
        .picks();
        let titles = ordered
            .iter()
            .filter(|i| **i < count)
            .map(|i| items[*i].title.clone())
            .collect::<Vec<_>>();
        let spot = if last {
            count + 1
        } else {
            ordered
                .iter()
                .position(|i| *i == count)
                .map_or(count + 1, |p| p + 1)
        };
        (spot, titles)
    }

    /// A title with its full stops off, its item's id, for each queued item of the lane (what "Pinned: after <title>" names)
    pub(crate) fn titles_of(&self, lane: &str) -> HashMap<String, String> {
        self.items_in("queued", lane)
            .into_iter()
            .map(|f| (no_dots(&f.title), f.name))
            .collect()
    }

    /// A new id for the item `name`: `name`, or `name-2`, `-3` ... while an .md of that name is taken (ids are unique in every lane and state)
    pub(crate) fn fresh_id(&self, name: &str) -> String {
        let mut id = name.to_string();
        let mut n = 2;
        while self.pairs.root.join(format!("items/{id}.md")).exists() {
            id = format!("{name}-{n}");
            n += 1;
        }
        id
    }

    /// Why a part need (id#N) of `needs` cannot be: its item (any lane, any state) has fewer parts, or none; none when each can. A need
    /// on an item not in the queue folders is kept as written, as a bare need is
    pub(crate) fn part_fault_of(&self, needs: &[String]) -> Option<String> {
        let total_of = |id: &str| {
            lanes()
                .flat_map(|(lane, _)| Pairs::FOLDERS.map(|d| format!("{d}{lane}")))
                .find_map(|dir| self.pairs.in_dir(&dir).into_iter().find(|i| i.id == id))
                .map(|own| total_of_item(own.content.len(), &self.pairs.md(&own)))
        };
        needs.iter().find_map(|need| {
            let (id, part) = need_of(need);
            let (part, total) = (part?, total_of(id)?);
            if total.is_some_and(|t| part <= t) {
                return None;
            }
            Some(format!(
                "needs {need}: {id} has {}",
                total.map_or("no parts".to_string(), |t| format!("{t} parts"))
            ))
        })
    }

    /// The item's whole text replaced by `text`: its fields and .md made from the text again; the fault's line when the text makes no
    /// item. What a text cannot hold stays: the group, the steps and the .md after the first. Words that open without a bold title
    /// keep the item's own head: title, tag, Queued ... `state`: where the item stands (queued, later, parked or done); an item keeps
    /// the queued, valuable, parked, cut and done fields the new text does not give. The first text goes to the item's own first file,
    /// whatever its name (a fold's parts after it stay as they are)
    pub fn replace(&self, lane: &str, name: &str, text: &str, state: &str) -> Result<(), Error> {
        let old = self.pairs.read(&self.pair_at(state, lane, name)?)?;
        let titled = TITLED.is_match(text);
        let headed = if titled {
            text.to_string()
        } else {
            text_of(&old, "") + text
        };
        let got = from_text(name, lane, &headed, &self.titles_of(lane))?;
        if let Some(fault) = self.part_fault_of(&got.item.needs) {
            return Err(Error::Refused(format!("{name}: {fault}")));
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
        self.pairs.write_pair(state, &item, &got.md).map(|_| ())
    }

    /// The text of the part `part` of the item (queued, later, parked or done) replaced by `text`, the others untouched; why not when
    /// the item has no such part
    pub fn replace_part(
        &self,
        lane: &str,
        name: &str,
        part: &str,
        text: &str,
        state: &str,
    ) -> Result<(), Error> {
        let old = self.pairs.read(&self.pair_at(state, lane, name)?)?;
        Pairs::write_whole(&self.pairs.root.join(Queue::part_of(&old, part)?), text)
    }

    /// The part `part` taken out of the item's content and its file removed; why not when it is no part or the item's last
    pub fn drop_part(&self, lane: &str, name: &str, part: &str, state: &str) -> Result<(), Error> {
        let old = self.pairs.read(&self.pair_at(state, lane, name)?)?;
        let gone = Queue::part_of(&old, part)?;
        if old.content.len() < 2 {
            return Err(Error::Refused(format!(
                "{}: '{part}' is its last part; remove the item instead",
                old.id
            )));
        }
        let left = Item {
            content: old
                .content
                .iter()
                .filter(|p| **p != gone)
                .cloned()
                .collect(),
            ..old
        };
        self.pairs.write(state, &left)?;
        let _ = fs::remove_file(self.pairs.root.join(gone)); // after the JSON: a crash between leaves a stray file, which sync removes
        Ok(())
    }

    /// The queued items `ids` of `lane` folded into one new item titled `title`, of size `size`: their text files in order, the kind of
    /// the first, the earliest queued time, their Confirmed and Waits lines joined, their needs joined (but not
    /// those on one another). Each part's JSON goes, its .md stays; every need on a part now names the fold. The new id, or why not
    /// (nothing written) when a part is missing or building
    pub fn fold(&self, lane: &str, size: &str, title: &str, ids: &[&str]) -> Result<String, Error> {
        if ids.iter().collect::<HashSet<_>>().len() != ids.len() {
            return Err(Error::Refused("fold: an item named twice".to_string()));
        }
        let asked = ids
            .iter()
            .map(|id| self.pairs.read(&Pairs::rel_of("queued", lane, id)))
            .collect::<Result<Vec<_>, _>>()?;
        let parts: Vec<Item> = Queue::in_needs_order(&asked)
            .into_iter()
            .map(|at| asked[at].clone())
            .collect();
        if let Some(building) = parts.iter().find(|p| self.is_building(lane, &p.title)) {
            return Err(Error::Refused(format!(
                "{}: building now, fold it after the build ends",
                building.id
            )));
        }
        let base = slug(title);
        let mut id = self.fresh_id(&base);
        let mut n = 2;
        let taken = |id: &str| {
            lanes().any(|(l, _)| {
                Pairs::FOLDERS
                    .iter()
                    .any(|d| self.pairs.root.join(format!("{d}{l}/{id}.json")).exists())
            })
        };
        while taken(&id) {
            id = format!("{base}-{n}"); // a fold has no .md of its own: its id is free only when no JSON has it
            n += 1;
        }
        let joined = |key: fn(&Item) -> Vec<String>| parts.iter().flat_map(key).collect::<Vec<_>>();
        let mut needs: Vec<String> = vec![];
        for need in joined(|p| p.needs.clone())
            .into_iter()
            .filter(|n| !ids.contains(&need_of(n).0))
        {
            if !needs.contains(&need) {
                needs.push(need);
            }
        }
        let size = serde_json::from_value(serde_json::json!(size))
            .map_err(|e| Error::Unread(format!("{}: {e}", Pairs::rel_of("queued", lane, &id))))?;
        let made = Item {
            id: id.clone(),
            title: title.to_string(),
            size,
            kind: parts[0].kind.clone(),
            lane: lane.to_string(),
            content: joined(|p| p.content.clone()),
            queued: parts.iter().filter_map(|p| p.queued.clone()).min(),
            retry: None,
            confirmed: joined(|p| p.confirmed.clone()),
            waits: joined(|p| p.waits.clone()),
            needs,
            group: None,
            steps: parts.iter().flat_map(|p| p.steps.clone()).collect(),
            valuable: None,
            parked: None,
            cut: None,
            done: None,
            vip: None,
        };
        self.pairs.write("queued", &made)?;
        self.say_parts(&parts)?;
        for part in ids {
            let _ = fs::remove_file(self.pairs.root.join(Pairs::rel_of("queued", lane, part)));
            // after the new JSON: nothing is lost on a crash
        }
        Vip(self).folded(lane, ids, &id, title)?; // the fold keeps its parts' VIP mark
        self.retarget(ids, Some(&id), &format!("folded into {title}"));
        self.say(&format!(
            "{lane}: folded {} items into {title} by {}",
            ids.len(),
            Queue::by()
        ));
        Ok(id)
    }

    /// The first part's text ends with "Built in <N> parts: (1) <title>; (2) <title>.", one for each part file: the line the runner
    /// builds the fold in parts by. The old such line of a part that was a fold goes; its titles stay
    fn say_parts(&self, parts: &[Item]) -> Result<(), Error> {
        let mut titles: Vec<String> = vec![];
        for p in parts {
            let own: Vec<String> = lines_of(&self.pairs.md(p))
                .into_iter()
                .map(|l| l.words)
                .collect();
            if p.content.len() > 1 && own.len() == p.content.len() {
                titles.extend(own);
            } else {
                titles.extend(p.content.iter().map(|_| dots_off(&p.title)));
            }
        }
        let list: Vec<String> = titles
            .iter()
            .enumerate()
            .map(|(i, t)| format!("({}) {t}", i + 1))
            .collect();
        let line = format!("Built in {} parts: {}.\n", titles.len(), list.join("; "));
        for (at, p) in parts.iter().enumerate() {
            let old = self.pairs.md(p);
            let text = Queue::no_parts_line(&old) + if at == 0 { &line } else { "" };
            if text != old {
                Pairs::write_whole(&self.pairs.root.join(&p.content[0]), &text)?;
            }
        }
        Ok(())
    }

    /// The items of `lane` in `state` by file name: the pairs and any old .item file
    pub(crate) fn items_in(&self, state: &str, lane: &str) -> Vec<Found> {
        let dir = Queue::dir_of(state, lane);
        let mut found: Vec<(String, Found)> = self
            .pairs
            .in_dir(&dir)
            .into_iter()
            .map(|i| {
                (
                    format!("{}.json", i.id),
                    Found {
                        name: i.id,
                        title: i.title,
                    },
                )
            })
            .collect();
        let names = fs::read_dir(self.pairs.root.join(&dir))
            .map(|e| {
                e.filter_map(|e| e.ok()?.file_name().into_string().ok())
                    .collect()
            })
            .unwrap_or_else(|_| vec![]);
        for file in names
            .into_iter()
            .filter(|n| n.ends_with(".item") && !n.starts_with('.'))
        {
            if let Ok(text) = fs::read_to_string(self.pairs.root.join(&dir).join(&file)) {
                found.push((
                    file.clone(),
                    Found {
                        name: file[..file.len() - 5].to_string(),
                        title: title_of_text(&text),
                    },
                ));
            }
        }
        found.sort_by(|a, b| a.0.cmp(&b.0));
        found.into_iter().map(|(_, f)| f).collect()
    }

    /// The name of the lane's item in `state` whose file name is `start` (with .item or not), else whose whole title is it (its
    /// full stop or not), else (unless `exact_only`) whose title starts so
    pub fn find(&self, lane: &str, start: &str, state: &str, exact_only: bool) -> Option<String> {
        let start = start.trim_end_matches(".item").trim_end_matches(".json");
        let found = self.items_in(state, lane);
        let want = no_dots(start);
        let same: [&dyn Fn(&Found) -> bool; 3] =
            [&|f| f.name == start, &|f| no_dots(&f.title) == want, &|f| {
                no_dots(&f.title).starts_with(&want)
            }];
        let tries = if exact_only { &same[..2] } else { &same[..] };
        tries
            .iter()
            .find_map(|same| found.iter().find(|f| same(f)).map(|f| f.name.clone()))
    }

    /// The names of the lane's queued items whose whole title is `title` (its full stop or not), never one that only starts so
    /// (it was `exactNames` in queuedir.ts)
    pub fn exact(&self, lane: &str, title: &str) -> Vec<String> {
        let want = no_dots(title);
        self.items_in("queued", lane)
            .into_iter()
            .filter(|f| no_dots(&f.title) == want)
            .map(|f| f.name)
            .collect()
    }

    /// The item's title, or its name when it has none
    pub fn title_in(&self, lane: &str, name: &str, state: &str) -> String {
        self.items_in(state, lane)
            .into_iter()
            .find(|f| f.name == name)
            .map(|f| f.title)
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| name.to_string())
    }

    /// True when the lane's last "start: " line names the item titled `title` and no later line ends that build (parked, pushed,
    /// a session result, a stop)
    pub fn is_building(&self, lane: &str, title: &str) -> bool {
        let Ok(log) = fs::read_to_string(DevHome::of(&self.tools).join("state/queue.log")) else {
            return false;
        };
        let log: Vec<String> = log.split('\n').map(str::to_string).collect();
        let state = match lane {
            "tests" => "testfix",
            "refactor" => "refactor",
            "bugs" => "bugs",
            "tools" => "tools",
            _ => "queue",
        };
        split(&log)
            .iter()
            .filter(|(key, _)| {
                *key == state || LaneBuilder::of_key(key).is_some_and(|b| b.row.1 == state)
            })
            .any(|(_, lines)| {
                open_start(lines)
                    .is_some_and(|at| no_dots(&start_item(&lines[at])) == no_dots(title))
            })
    }

    /// The path under the queue folder of the pair `name` in `state`, when its JSON is there; else why not: an old .item file waits
    /// for the conversion (sync)
    fn pair_at(&self, state: &str, lane: &str, name: &str) -> Result<String, Error> {
        let rel = Pairs::rel_of(state, lane, name);
        if self.pairs.root.join(&rel).exists() {
            Ok(rel)
        } else {
            Err(Error::Refused(format!(
                "{}: not a pair yet (waits for the conversion)",
                rel.trim_end_matches(".json")
            )))
        }
    }

    /// The first of `states` that has the item's JSON (else the first: pair_at says why not)
    pub fn where_is<'a>(&self, lane: &str, name: &str, states: &[&'a str]) -> &'a str {
        states
            .iter()
            .find(|s| self.pairs.root.join(Pairs::rel_of(s, lane, name)).exists())
            .copied()
            .unwrap_or(states[0])
    }

    /// One queue.log line for a move: what, from, to, why, by whom
    fn moved(&self, lane: &str, title: &str, from: &str, to: &str, why: &str) {
        self.say(&format!(
            "{lane}: {title}: {from} → {to} ({why}) by {}",
            Queue::by()
        ));
    }

    /// The item moved from state `from` to `to`, `change` applied to its fields, one queue.log line with `why`; the new path. A plan
    /// file of an item that is done or parked goes: it has done its work
    fn mv(
        &self,
        lane: &str,
        name: &str,
        from: &str,
        to: &str,
        change: impl FnOnce(Item) -> Item,
        why: &str,
    ) -> Result<String, Error> {
        let pair = self.pair_at(from, lane, name)?;
        let mut title = name.to_string();
        let went = self.pairs.move_to(&pair, to, |i| {
            title = i.title.clone();
            change(i)
        })?;
        self.moved(lane, &title, from, to, why);
        if to == "done" || to == "parked" {
            let _ = fs::remove_file(
                DevHome::of(&self.tools).join(format!("state/plans/{lane}-{}.md", slug_of(&title))),
            );
        }
        Ok(went)
    }

    pub fn parked_session_pids(
        &self,
        lane: &str,
        title: &str,
        is_ours: impl Fn(&Path, i32) -> bool,
    ) -> Vec<i32> {
        let Ok(entries) = fs::read_dir(DevHome::of(&self.tools).join("sessions")) else {
            return vec![];
        };
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "pid"))
            .collect();
        files.sort();
        files
            .into_iter()
            .filter_map(|file| {
                let item = fs::read_to_string(file.with_extension("item")).ok()?;
                let mut lines = item.lines();
                let item_lane = lines.next().unwrap_or("").trim();
                let item_title = lines.next().unwrap_or("").trim();
                if item_lane != lane || item_title.is_empty() || !same_title(item_title, title) {
                    return None;
                }
                let pid = fs::read_to_string(&file)
                    .ok()?
                    .trim()
                    .parse::<i32>()
                    .ok()
                    .filter(|p| *p > 0)?;
                is_ours(&file, pid).then_some(pid)
            })
            .collect()
    }

    fn end_parked_sessions(&self, lane: &str, title: &str) {
        for pid in self.parked_session_pids(lane, title, RealEnds::still_ours) {
            unsafe { libc::kill(pid, libc::SIGTERM) };
        }
    }

    /// The lane's item (queued, later or parked) kept in parked/<lane>/ with `why`
    pub fn park(&self, lane: &str, name: &str, why: &str) -> Result<String, Error> {
        let from = self.where_is(lane, name, &["queued", "later", "parked"]);
        let went = self.mv(
            lane,
            name,
            from,
            "parked",
            |i| Item {
                parked: Some(Why {
                    at: Queue::now(),
                    why: why.to_string(),
                }),
                ..i
            },
            why,
        )?;
        let title = self.title_in(lane, name, "parked");
        self.end_parked_sessions(lane, &title);
        PartFiles::new(&self.tools, lane, &title).clear();
        Ok(went)
    }

    /// The parked item back in `to` (queued, later or parked) after the maintainer's keep pick: its old parked why (or none)
    /// restored and `confirmed` added to its Confirmed lines
    pub fn keep(
        &self,
        lane: &str,
        name: &str,
        to: &str,
        parked_why: Option<&str>,
        confirmed: &str,
    ) -> Result<String, Error> {
        let parked = parked_why.map(|w| Why {
            at: Queue::now(),
            why: w.to_string(),
        });
        self.mv(
            lane,
            name,
            "parked",
            to,
            |mut i| {
                i.confirmed.push(confirmed.to_string());
                Item { parked, ..i }
            },
            confirmed,
        )
    }

    /// The parked item back in <lane>/ without its parked, cut and retry fields, its queued time new (the age starts again);
    /// its name
    pub fn unpark(&self, lane: &str, name: &str, why: &str) -> Result<String, Error> {
        self.mv(
            lane,
            name,
            "parked",
            "queued",
            |i| Item {
                queued: Some(Queue::now()),
                ..Queue::unmarked(i)
            },
            why,
        )
        .map(|_| name.to_string())
    }

    /// The item kept queued, marked VIP (the same mark `vip` makes) and "Retry alone: <why>": the tests runner builds it alone next
    pub fn retry(&self, lane: &str, name: &str, why: &str) -> Result<String, Error> {
        let went = self.mv(
            lane,
            name,
            "queued",
            "queued",
            |i| Item {
                retry: Some(why.to_string()),
                ..i
            },
            &format!("retry alone: {why}"),
        )?;
        let marked = Vip(self).on(
            &[lane.to_string(), name.to_string()],
            &Queue::by(),
            &Queue::iso_now(),
        );
        if marked.code != 0 {
            return Err(Error::Refused(marked.err.trim_end().to_string())); // the item stays marked to retry, and the VIP mark is said not made
        }
        Ok(went)
    }

    /// The item (queued or parked) kept in later/<lane>/ with "Valuable: <why>", its parked and cut fields off
    pub fn later(&self, lane: &str, name: &str, why: &str) -> Result<String, Error> {
        let from = self.where_is(lane, name, &["queued", "parked"]);
        self.mv(
            lane,
            name,
            from,
            "later",
            |i| Item {
                valuable: Some(why.to_string()),
                ..Queue::unmarked(i)
            },
            why,
        )
    }

    /// The later item back in <lane>/ with a new queued time (its Valuable line stays: a cut sends it back to later/)
    pub fn queue_it(&self, lane: &str, name: &str) -> Result<String, Error> {
        self.mv(
            lane,
            name,
            "later",
            "queued",
            |i| Item {
                queued: Some(Queue::now()),
                ..i
            },
            "queued again",
        )
    }

    /// The item moved to the lane `to`, every field kept: queued time, needs, confirmed. Its words stay where they are
    /// (items/ holds no lane)
    pub fn move_lane(
        &self,
        lane: &str,
        name: &str,
        to: &str,
        state: &str,
        why: &str,
    ) -> Result<String, Error> {
        let pair = self.pair_at(state, lane, name)?;
        if !lanes().any(|(l, _)| l == to) || to == lane {
            return Err(Error::Refused(format!("{pair}: no other lane '{to}'")));
        }
        let at = Pairs::rel_of(state, to, name);
        if self.pairs.root.join(&at).exists() {
            return Err(Error::Refused(format!("{at}: already there")));
        }
        let title = self.title_in(lane, name, state);
        let went = self.pairs.move_to(&pair, state, |i| Item {
            lane: to.to_string(),
            ..i
        })?;
        let bracket = if why.is_empty() {
            String::new()
        } else {
            format!(" ({why})")
        };
        self.say(&format!(
            "{lane}: {title}: moved to the {to} lane{bracket} by {}",
            Queue::by()
        ));
        Ok(went)
    }

    /// The pair at `rel` (in `from`) deleted when git has all its files as they are: the log line names the commit to restore them
    /// from. Else why not: kept (a file git never saw, or changed since, would not come back whole)
    fn delete_saved(&self, lane: &str, rel: &str, from: &str, why: &str) -> Result<(), Error> {
        let item = self.pairs.read(rel)?;
        let files = Pairs::files_of(rel, &item);
        if files.iter().any(|p| {
            !self
                .branch
                .git(&["cat-file", "-e", &format!("HEAD:{p}")])
                .ok()
        }) {
            return Err(Error::Refused(format!("{rel}: not in git yet, kept")));
        }
        let mut status = vec!["status", "--porcelain", "--"];
        status.extend(files.iter().map(String::as_str));
        if !self.branch.git(&status).stdout.trim().is_empty() {
            return Err(Error::Refused(format!(
                "{rel}: changed since the last commit, kept"
            )));
        }
        let sha = self
            .branch
            .git(&["rev-parse", "--short", "HEAD"])
            .stdout
            .trim()
            .to_string();
        self.pairs.delete(rel);
        self.moved(
            lane,
            &item.title,
            from,
            "gone",
            &format!("{why}; restore from {sha}"),
        );
        Ok(())
    }

    /// The pair deleted, from the queue, later/ or parked/ (the first it is in), the log line saying `why`
    pub fn remove(&self, lane: &str, name: &str, why: &str) -> Result<(), Error> {
        let from = self.where_is(lane, name, &["queued", "later", "parked"]);
        let pair = self.pair_at(from, lane, name)?;
        self.delete_saved(lane, &pair, from, why)
    }

    /// The lane's item cut with `why`: one with a Valuable line goes to later/, any other is deleted (git keeps it), one that
    /// shipped, is done, passes on main, merged or was replaced leaves outright. Where it went: "later", "deleted" or "left"
    pub fn drop(&self, lane: &str, name: &str, why: &str) -> Result<&'static str, Error> {
        let pair = self.pair_at("queued", lane, name)?;
        let item = self.pairs.read(&pair)?;
        if Queue::is_replaced(why) {
            self.moved(lane, &item.title, "queued", "gone", why);
            self.pairs.delete(&pair);
            return Ok("left");
        }
        if item.valuable.is_none() {
            return self
                .delete_saved(lane, &pair, "queued", why)
                .map(|_| "deleted");
        }
        self.mv(lane, name, "queued", "later", |i| i, why)
            .map(|_| "later")
    }

    /// The item (queued, later or parked) moved to done/<lane>/ with `mark`: its JSON with done {sha} or {version}; refused when that is no sha. A VIP's done
    /// file says so (its mark in state/vip-<lane>.json goes with it)
    pub fn done(&self, lane: &str, name: &str, mark: &str) -> Result<String, Error> {
        let from = self.where_is(lane, name, &["queued", "later", "parked"]);
        let vip = Vip(self).marks(lane).iter().any(|m| m["item"] == name);
        let done = if is_version(mark) {
            Done {
                sha: None,
                version: Some(mark.to_string()),
            }
        } else {
            Done {
                sha: Some(mark.to_string()),
                version: None,
            }
        };
        let went = self.mv(
            lane,
            name,
            from,
            "done",
            |i| Item {
                done: Some(done),
                vip: if vip { Some(true) } else { i.vip },
                ..i
            },
            &format!("done {mark}"),
        )?;
        if vip {
            let _ = Vip(self).done(lane, name); // the item is done either way: a mark left behind goes at the loop's next look
        }
        Ok(went)
    }

    /// Every item that is queued, later or parked, in every lane, with the state it waits in
    fn waiting(&self) -> Vec<(&'static str, Item)> {
        let lanes: Vec<&str> = lanes().map(|(l, _)| l).collect();
        ["queued", "later", "parked"]
            .into_iter()
            .flat_map(|state| {
                lanes
                    .iter()
                    .flat_map(move |lane| self.pairs.in_dir(&Queue::dir_of(state, lane)))
                    .map(move |i| (state, i))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// The needs on the items `ids` changed to `to` (a part need id#N too), or dropped when `to` is none; a need said twice stays once. A
    /// later or parked item that has no need left goes to the queue (`why` in the log). The titles of those that went
    fn retarget(&self, ids: &[&str], to: Option<&str>, why: &str) -> Vec<String> {
        let mut back = vec![];
        for (state, item) in self.waiting() {
            if !item.needs.iter().any(|n| ids.contains(&need_of(n).0)) {
                continue;
            }
            let mut needs: Vec<String> = vec![];
            for n in item.needs.iter().filter_map(|n| {
                if ids.contains(&need_of(n).0) {
                    to
                } else {
                    Some(n.as_str())
                }
            }) {
                if !needs.iter().any(|x| x == n) {
                    needs.push(n.to_string());
                }
            }
            let (lane, id, title) = (item.lane.clone(), item.id.clone(), item.title.clone());
            if self
                .pairs
                .write(
                    state,
                    &Item {
                        needs: needs.clone(),
                        ..item
                    },
                )
                .is_err()
                || !needs.is_empty()
                || state == "queued"
            {
                continue;
            }
            let went = if state == "parked" {
                self.unpark(&lane, &id, why)
            } else {
                self.mv(
                    &lane,
                    &id,
                    "later",
                    "queued",
                    |i| Item {
                        queued: Some(Queue::now()),
                        ..i
                    },
                    why,
                )
            };
            if went.is_ok() {
                back.push(title);
            }
        }
        back
    }

    /// The shas the queue branch names for the lane's item titled `title` (its "done: <title> (<sha>)" commits); none when it never
    /// went to done/ (it was `shippedShas` in runner/ts/queuedir.mjs)
    pub fn shipped_shas(&self, lane: &str, title: &str) -> Vec<String> {
        let log = self
            .branch
            .git(&["log", "--format=%s", "--", lane, &format!("done/{lane}")])
            .stdout;
        let done = |subject: &str| {
            let (named, sha) = subject
                .strip_prefix("done: ")?
                .strip_suffix(')')?
                .rsplit_once(" (")?;
            let hex = !sha.is_empty() && sha.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'));
            (hex && !named.is_empty() && no_dots(named) == no_dots(title)).then(|| sha.to_string())
        };
        log.lines().filter_map(done).collect()
    }

    /// The done item `name` leaves the disk (git keeps it in the done commit), except a text file another item lists; the items that
    /// waited for it are freed. The titles of those that went back into the queue
    pub fn shipped(&self, lane: &str, name: &str, title: &str) -> Vec<String> {
        let rel = Pairs::rel_of("done", lane, name);
        let Ok(item) = self.pairs.read(&rel) else {
            return vec![];
        };
        let listed: HashSet<String> = self
            .waiting()
            .iter()
            .flat_map(|(_, w)| Pairs::files_of("", w))
            .collect();
        for file in Pairs::files_of(&rel, &item)
            .iter()
            .filter(|p| !listed.contains(*p))
        {
            let _ = fs::remove_file(self.pairs.root.join(file));
        }
        self.retarget(&[name], None, &format!("waits for {title} done"))
    }

    /// A committed items/ file no item names (left by a hand edit that dropped its item) git removes; one not yet committed stays. How many
    fn drop_strays(&self) -> usize {
        if self.pairs.has_unknown_folder() {
            return 0;
        }
        let found = self.pairs.all();
        let owned: Vec<String> = found
            .refused
            .iter()
            .flat_map(|l| self.pairs.named_by(All::file_of(l)))
            .collect(); // a refused JSON still owns its .md
        let strays: Vec<&str> = found
            .orphans
            .iter()
            .filter_map(|l| l.strip_suffix(": no item names it"))
            .filter(|md| md.starts_with("items/") && md.ends_with(".md"))
            .filter(|md| !owned.iter().any(|o| o == md))
            .filter(|md| self.branch.git(&["ls-files", "--error-unmatch", md]).ok())
            .collect();
        if strays.is_empty() || strays.len() > MAX_STRAYS {
            return 0;
        }
        strays
            .iter()
            .for_each(|md| drop(self.branch.git(&["rm", "-q", "-f", md])));
        strays.len()
    }

    /// The files written by hand committed as one commit, the stray .md files removed first (their own commit); what does not fit (a
    /// refused file, an orphan, an old .item file) said in queue.log and as one "not queued:" line each, and left out: the good files
    /// written by hand are committed all the same. Then the branch pulled and pushed. The caller holds the lock
    pub fn sync(&self) -> bool {
        let there = self.pairs.root.join(".git").exists();
        let gone = if there { self.drop_strays() } else { 0 };
        if gone > 0 {
            return self.branch.save(&format!(
                "queue: {gone} items/ file(s) no item names removed"
            ));
        }
        if there {
            self.pairs.fix_lanes();
        }
        let found = self.pairs.all();
        let mds: Vec<String> = found
            .refused
            .iter()
            .flat_map(|f| self.pairs.named_by(All::file_of(f)))
            .collect(); // a refused JSON's .md is no orphan to say again
        let faults: Vec<&String> = found
            .refused
            .iter()
            .chain(
                found
                    .orphans
                    .iter()
                    .filter(|f| !mds.iter().any(|m| m == All::file_of(f))),
            )
            .collect();
        for fault in &faults {
            self.say(fault);
            self.not_queued(&format!("queue check: {fault}; left out of the commit"));
        }
        let left: HashSet<&str> = faults
            .iter()
            .map(|f| All::file_of(f))
            .chain(mds.iter().map(String::as_str))
            .collect();
        let mut names = vec![];
        for path in self
            .branch
            .by_hand()
            .into_iter()
            .filter(|p| !left.contains(p.as_str()))
        {
            if path.ends_with(".item") {
                self.not_queued(&format!(
                    "queue check: {path}: an old .item file is no item; add it with queue-add"
                ));
            } else {
                names.push(path);
            }
        }
        if names.is_empty() {
            return self.branch.pull_push();
        }
        let mut add = vec!["add", "--"];
        add.extend(names.iter().map(String::as_str));
        self.branch.git(&add);
        let list = names
            .iter()
            .map(|p| p.rsplit('/').next().unwrap_or(p))
            .collect::<Vec<_>>()
            .join(", ");
        self.branch.commit(&format!("queue: added by hand: {list}")) && self.branch.pull_push()
    }
}
