pub mod all;
pub mod branch;
pub mod checks;
pub mod devbug;
pub mod found;
pub mod joined;
pub mod pairs;
pub mod partfiles;
pub mod pictures;
pub mod priority;
pub mod ran;
pub mod scrub;
pub mod specs;
pub mod text;

use self::all::All;
use self::branch::Branch;
use self::found::Found;
use self::pairs::Pairs;
use self::partfiles::PartFiles;
use self::priority::{Priorities, Setter};
use self::text::{from_text, no_dots, slug, slug_of, text_of, title_of_text};
use crate::cmds::devhome::DevHome;
use crate::cmds::files;
use crate::control::stopworld::RealEnds;
use crate::control::worker::LaneWorker;
use crate::reader::building::{held_item, open_start};
use crate::reader::handorder::HandOrder;
use crate::reader::items::{dots_off, is_version, lanes, same_title, Done, Item, Priority, Why};
use crate::reader::lanes::{split, stamp_at, start_item};
use crate::reader::order::Order;
use crate::reader::parts::{join_parts, lines_of, list_line, need_of, split_parts, total_of_item};
use crate::reader::Kept;
use crate::Error;
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

pub const BRANCH: &str = "queue";
const REPEAT_SECS: i64 = 12 * 3600;
const MAX_STRAYS: usize = 5;

static REPLACED: LazyLock<Option<fancy_regex::Regex>> = LazyLock::new(|| {
    fancy_regex::Regex::new(r"(?i)queued in the same commit|merged in the|merged into|folded into|split into|^split\b|move-out items dropped|re-planned|^unparked\b|passes on main|passes in|done, no session|^done\b|^fixed\b|\bbuilt (?:as|in [0-9a-f])\b|^built\b|(?<!drops a |\(|never |not )\bshipped\b|^in [0-9a-f]{7,40}\b")
        .ok()
});

static TITLED: LazyLock<&'static regex::Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^[ \t]+\*\((?:S|M|L|XL) · [a-z-]+\)\*"));

#[derive(Clone)]
pub struct Queue {
    pub tools: PathBuf,
    pub branch: Branch,
    pub pairs: Pairs,
}

impl Queue {
    pub fn save_locked(&self, message: &str) -> bool {
        let lock = DevHome::of(&self.tools).join("state/queue-folder.lock.d");
        files::with_lock(&lock, || self.branch.save(message)).unwrap_or(false)
    }

    pub fn at(tools: &Path) -> Queue {
        let env = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
        let ms = env("QUEUE_GIT_TIMEOUT_MS")
            .and_then(|v| v.to_str()?.parse::<u64>().ok())
            .filter(|n| *n > 0)
            .unwrap_or(60000);
        Queue::new(
            tools,
            env("PR_WATCH_REPO").map_or_else(
                || tools.parent().unwrap_or(tools).to_path_buf(),
                PathBuf::from,
            ),
            env("QUEUE_GIT").map_or_else(|| PathBuf::from("/usr/bin/git"), PathBuf::from),
            Duration::from_millis(ms),
        )
    }

    pub fn new(tools: &Path, repo: PathBuf, git_bin: PathBuf, timeout: Duration) -> Queue {
        let root = DevHome::of(tools).join(BRANCH);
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

    pub fn by() -> String {
        std::env::var("QUEUE_BY")
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "hand".to_string())
    }

    pub fn now() -> String {
        jiff::Zoned::now().strftime("%Y-%m-%d %H:%M").to_string()
    }

    pub fn iso_now() -> String {
        jiff::Zoned::now().strftime("%Y-%m-%dT%H:%M:%S").to_string()
    }

    pub fn say(&self, line: &str) {
        self.branch.say(line);
    }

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

    pub fn is_replaced(why: &str) -> bool {
        REPLACED
            .as_ref()
            .is_some_and(|re| re.is_match(why).unwrap_or(false))
    }

    fn dir_of(state: &str, lane: &str) -> String {
        if state == "queued" {
            lane.to_string()
        } else {
            format!("{state}/{lane}")
        }
    }

    fn unmarked(i: Item) -> Item {
        Item {
            parked: None,
            cut: None,
            retry: None,
            ..i
        }
    }

    fn in_needs_order(parts: &[Item]) -> Vec<usize> {
        fn place(parts: &[Item], at: usize, order: &mut Vec<usize>, seen: &mut Vec<bool>) {
            if std::mem::replace(&mut seen[at], true) {
                return;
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

    fn no_parts_line(text: &str) -> String {
        text.lines()
            .filter(|l| !(l.starts_with("Built in ") && l.contains(" parts")))
            .fold(String::new(), |mut out, l| {
                let _ = writeln!(out, "{l}");
                out
            })
    }

    fn part_index(id: &str, part: &str, total: usize) -> Result<usize, Error> {
        let n = (!part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
            .then(|| part.parse::<usize>().ok())
            .flatten()
            .filter(|&n| n >= 1 && n <= total);
        n.map(|n| n - 1).ok_or_else(|| {
            Error::Refused(format!("{id}: no part '{part}' (its parts: 1..={total})"))
        })
    }

    pub fn add(&self, lane: &str, text: &str) -> Result<String, Error> {
        let id = self.fresh_id(&slug(&title_of_text(text)));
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

    pub(crate) fn titles_of(&self, lane: &str) -> HashMap<String, String> {
        self.items_in("queued", lane)
            .into_iter()
            .map(|f| (no_dots(&f.title), f.name))
            .collect()
    }

    pub(crate) fn fresh_id(&self, name: &str) -> String {
        let mut id = name.to_string();
        let mut n = 2;
        let taken = |id: &str| {
            self.pairs.root.join(Pairs::md_rel(id)).exists()
                || lanes().any(|(l, _)| {
                    Pairs::FOLDERS
                        .iter()
                        .any(|d| self.pairs.root.join(format!("{d}{l}/{id}.json")).exists())
                })
        };
        while taken(&id) {
            id = format!("{name}-{n}");
            n += 1;
        }
        id
    }

    pub(crate) fn part_fault_of(&self, needs: &[String]) -> Option<String> {
        let total_of = |id: &str| {
            lanes()
                .flat_map(|(lane, _)| Pairs::FOLDERS.map(|d| format!("{d}{lane}")))
                .find_map(|dir| self.pairs.in_dir(&dir).into_iter().find(|i| i.id == id))
                .map(|own| total_of_item(&self.pairs.md(&own)))
        };
        needs.iter().find_map(|need| {
            let (id, part) = need_of(need);
            let Some(total) = total_of(id) else {
                return Some(format!("needs {need}: no item named {id}"));
            };
            let part = part?;
            if total.is_some_and(|t| part <= t) {
                return None;
            }
            Some(format!(
                "needs {need}: {id} has {}",
                total.map_or("no parts".to_string(), |t| format!("{t} parts"))
            ))
        })
    }

    pub fn is_titled(text: &str) -> bool {
        let Some(first) = text.lines().find(|l| !l.trim().is_empty()) else {
            return false;
        };
        let rest = first.trim_start();
        let rest = rest
            .strip_prefix("- ")
            .or_else(|| {
                let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
                (digits > 0)
                    .then(|| rest[digits..].strip_prefix(". "))
                    .flatten()
            })
            .unwrap_or(rest);
        let Some(after_open) = rest.strip_prefix("**") else {
            return false;
        };
        let Some(close) = (1..after_open.len())
            .filter(|i| after_open.is_char_boundary(*i))
            .find(|i| after_open[*i..].starts_with("**") && !after_open[..*i].ends_with(' '))
        else {
            return false;
        };
        TITLED.is_match(&after_open[close + 2..])
    }

    pub fn replace(&self, lane: &str, name: &str, text: &str, state: &str) -> Result<(), Error> {
        let rel = self.pair_at(state, lane, name)?;
        let legacy = self.pairs.named_by(&rel);
        let old = self.pairs.read(&rel)?;
        let headed = if Self::is_titled(text) {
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
            later_by: got.item.later_by.or(old.later_by),
            parked: got.item.parked.or(old.parked),
            cut: got.item.cut.or(old.cut),
            done: got.item.done.or(old.done),
            group: old.group,
            priority: old.priority,
            priority_by: old.priority_by,
            vip: old.vip,
            steps: old.steps,
            ..got.item
        };
        self.pairs.write_pair(state, &item, &got.md)?;
        self.remove_legacy(&item.id, &legacy);
        Ok(())
    }

    fn remove_legacy(&self, id: &str, legacy: &[String]) {
        let keep = Pairs::md_rel(id);
        for path in legacy {
            if path != &keep {
                let _ = std::fs::remove_file(self.pairs.root.join(path));
            }
        }
    }

    pub fn replace_part(
        &self,
        lane: &str,
        name: &str,
        part: &str,
        text: &str,
        state: &str,
    ) -> Result<(), Error> {
        let rel = self.pair_at(state, lane, name)?;
        let legacy = self.pairs.named_by(&rel);
        let old = self.pairs.read(&rel)?;
        let mut parts = split_parts(&self.pairs.md(&old));
        if parts.is_empty() {
            parts.push(String::new());
        }
        let at = Queue::part_index(&old.id, part, parts.len())?;
        parts[at] = text.to_string();
        self.pairs.write_pair(state, &old, &join_parts(&parts))?;
        self.remove_legacy(&old.id, &legacy);
        Ok(())
    }

    pub fn drop_part(&self, lane: &str, name: &str, part: &str, state: &str) -> Result<(), Error> {
        let rel = self.pair_at(state, lane, name)?;
        let legacy = self.pairs.named_by(&rel);
        let old = self.pairs.read(&rel)?;
        let md = self.pairs.md(&old);
        let mut parts = split_parts(&md);
        let old_len = parts.len();
        let at = Queue::part_index(&old.id, part, old_len.max(1))?;
        if old_len < 2 {
            return Err(Error::Refused(format!(
                "{}: '{part}' is its last part; remove the item instead",
                old.id
            )));
        }
        parts.remove(at);
        for p in &mut parts {
            *p = Queue::no_parts_line(p);
        }
        if !list_line(&md).is_empty() && parts.len() >= 2 {
            let own: Vec<String> = lines_of(&md).into_iter().map(|l| l.words).collect();
            let line = if own.len() == old_len && own.iter().any(|t| !t.is_empty()) {
                let list: Vec<String> = own
                    .into_iter()
                    .enumerate()
                    .filter(|(i, _)| *i != at)
                    .enumerate()
                    .map(|(n, (_, t))| format!("({}) {t}", n + 1))
                    .collect();
                format!("Built in {} parts: {}.\n", parts.len(), list.join("; "))
            } else {
                format!("Built in {} parts.\n", parts.len())
            };
            parts[0].push_str(&line);
        }
        self.pairs.write_pair(state, &old, &join_parts(&parts))?;
        self.remove_legacy(&old.id, &legacy);
        Ok(())
    }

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
        let id = self.fresh_id(&slug(title));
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
        let top = parts
            .iter()
            .max_by_key(|p| (p.priority(), p.priority_by.as_deref() == Some("maintainer")))
            .map(|p| p.clone().modern());
        let made = Item {
            id: id.clone(),
            title: title.to_string(),
            size,
            kind: parts[0].kind.clone(),
            lane: lane.to_string(),
            queued: parts.iter().filter_map(|p| p.queued.clone()).min(),
            retry: None,
            confirmed: joined(|p| p.confirmed.clone()),
            waits: joined(|p| p.waits.clone()),
            needs,
            group: None,
            steps: parts.iter().flat_map(|p| p.steps.clone()).collect(),
            valuable: None,
            later_by: None,
            parked: None,
            cut: None,
            done: None,
            priority: top.as_ref().and_then(|p| p.priority),
            priority_by: top.and_then(|p| p.priority_by),
            vip: None,
            legacy_content: vec![],
        };
        let merged = self.merged_md(&parts);
        self.pairs.write_pair("queued", &made, &merged)?;
        for part in ids {
            self.pairs.delete(&Pairs::rel_of("queued", lane, part));
        }
        self.retarget(ids, Some(&id), &format!("folded into {title}"));
        self.say(&format!(
            "{lane}: folded {} items into {title} by {}",
            ids.len(),
            Queue::by()
        ));
        Ok(id)
    }

    fn merged_md(&self, parts: &[Item]) -> String {
        let mut titles: Vec<String> = vec![];
        let mut segments: Vec<String> = vec![];
        for p in parts {
            let md = self.pairs.md(p);
            let mut segs = split_parts(&md);
            if segs.is_empty() {
                segs.push(String::new());
            }
            let own: Vec<String> = lines_of(&md).into_iter().map(|l| l.words).collect();
            if segs.len() > 1 && own.len() == segs.len() {
                titles.extend(own);
            } else {
                titles.extend((0..segs.len()).map(|_| dots_off(&p.title)));
            }
            for s in segs {
                segments.push(Queue::no_parts_line(&s));
            }
        }
        let list: Vec<String> = titles
            .iter()
            .enumerate()
            .map(|(i, t)| format!("({}) {t}", i + 1))
            .collect();
        let line = format!("Built in {} parts: {}.\n", titles.len(), list.join("; "));
        if let Some(first) = segments.first_mut() {
            first.push_str(&line);
        }
        join_parts(&segments)
    }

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
        let names = fs::read_dir(self.pairs.root.join(&dir)).map_or_else(
            |_| vec![],
            |e| {
                e.filter_map(|e| e.ok()?.file_name().into_string().ok())
                    .collect()
            },
        );
        for file in names.into_iter().filter(|n| {
            Path::new(n).extension().is_some_and(|e| e == "item") && !n.starts_with('.')
        }) {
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

    pub fn exact(&self, lane: &str, title: &str) -> Vec<String> {
        let want = no_dots(title);
        self.items_in("queued", lane)
            .into_iter()
            .filter(|f| no_dots(&f.title) == want)
            .map(|f| f.name)
            .collect()
    }

    pub fn title_in(&self, lane: &str, name: &str, state: &str) -> String {
        self.items_in(state, lane)
            .into_iter()
            .find(|f| f.name == name)
            .map(|f| f.title)
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| name.to_string())
    }

    fn any_lane_log(&self, lane: &str, check: impl Fn(&[String]) -> bool) -> bool {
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
                *key == state || LaneWorker::of_key(key).is_some_and(|b| b.row.1 == state)
            })
            .any(|(_, lines)| check(lines))
    }

    pub fn is_building(&self, lane: &str, title: &str) -> bool {
        self.any_lane_log(lane, |lines| {
            open_start(lines).is_some_and(|at| no_dots(&start_item(&lines[at])) == no_dots(title))
        })
    }

    pub fn is_held(&self, lane: &str, title: &str) -> bool {
        self.any_lane_log(lane, |lines| {
            held_item(lines).is_some_and(|(item, _, _)| no_dots(&item) == no_dots(title))
        })
    }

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

    pub fn where_is<'a>(&self, lane: &str, name: &str, states: &[&'a str]) -> &'a str {
        states
            .iter()
            .find(|s| self.pairs.root.join(Pairs::rel_of(s, lane, name)).exists())
            .copied()
            .unwrap_or(states[0])
    }

    fn moved(&self, lane: &str, title: &str, from: &str, to: &str, why: &str) {
        self.say(&format!(
            "{lane}: {title}: {from} → {to} ({why}) by {}",
            Queue::by()
        ));
    }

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
            title.clone_from(&i.title);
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

    pub fn retry(&self, lane: &str, name: &str, why: &str) -> Result<String, Error> {
        let by = Setter::of_env();
        let mut raised = false;
        let went = self.mv(
            lane,
            name,
            "queued",
            "queued",
            |i| {
                let item = Item {
                    retry: Some(why.to_string()),
                    ..i
                };
                raised =
                    item.priority() < Priority::High && by.refusal(&item, Priority::High).is_none();
                if raised {
                    item.with_priority(Priority::High, by.name())
                } else {
                    item
                }
            },
            &format!("retry alone: {why}"),
        )?;
        if raised {
            let title = self.title_in(lane, name, "queued");
            Priorities::of(self).say(Priority::High, lane, &title, by.name());
        }
        Ok(went)
    }

    pub fn later(&self, lane: &str, name: &str, why: &str) -> Result<String, Error> {
        let from = self.where_is(lane, name, &["queued", "parked"]);
        self.mv(
            lane,
            name,
            from,
            "later",
            |i| Item {
                valuable: Some(why.to_string()),
                later_by: Some("maintainer".to_string()),
                ..Queue::unmarked(i)
            },
            why,
        )
    }

    pub fn queue_it(&self, lane: &str, name: &str) -> Result<String, Error> {
        self.mv(
            lane,
            name,
            "later",
            "queued",
            |i| Item {
                queued: Some(Queue::now()),
                later_by: None,
                ..i
            },
            "queued again",
        )
    }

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

    pub fn remove(&self, lane: &str, name: &str, why: &str) -> Result<(), Error> {
        let from = self.where_is(lane, name, &["queued", "later", "parked"]);
        let pair = self.pair_at(from, lane, name)?;
        self.delete_saved(lane, &pair, from, why)
    }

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
                .map(|()| "deleted");
        }
        self.mv(lane, name, "queued", "later", |i| i, why)
            .map(|_| "later")
    }

    pub fn done(&self, lane: &str, name: &str, mark: &str) -> Result<String, Error> {
        let from = self.where_is(lane, name, &["queued", "later", "parked"]);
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
                ..i
            },
            &format!("done {mark}"),
        )?;
        HandOrder::forget(&DevHome::of(&self.tools).join("state"), lane, name)?;
        Ok(went)
    }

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
            let maintainer_later =
                state == "later" && item.later_by.as_deref() == Some("maintainer");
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
                || maintainer_later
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

    pub fn was_done(&self, lane: &str, start: &str) -> bool {
        let file = Pairs::rel_of("done", lane, start);
        !self.shipped_shas(lane, start).is_empty()
            || !self
                .branch
                .git(&["log", "-1", "--format=%H", "--", &file])
                .stdout
                .trim()
                .is_empty()
    }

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

    fn drop_strays(&self) -> usize {
        if self.pairs.has_unknown_folder() {
            return 0;
        }
        let found = self.pairs.all();
        let owned: Vec<String> = found
            .refused
            .iter()
            .flat_map(|l| self.pairs.named_by(All::file_of(l)))
            .collect();
        let strays: Vec<&str> = found
            .orphans
            .iter()
            .filter_map(|l| l.strip_suffix(": no item names it"))
            .filter(|md| {
                md.starts_with("items/") && Path::new(md).extension().is_some_and(|e| e == "md")
            })
            .filter(|md| !owned.iter().any(|o| o == md))
            .filter(|md| self.branch.git(&["ls-files", "--error-unmatch", md]).ok())
            .collect();
        if strays.is_empty() || strays.len() > MAX_STRAYS {
            return 0;
        }
        for md in &strays {
            drop(self.branch.git(&["rm", "-q", "-f", md]));
        }
        strays.len()
    }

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
            .collect();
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
            if Path::new(&path).extension().is_some_and(|e| e == "item") {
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
