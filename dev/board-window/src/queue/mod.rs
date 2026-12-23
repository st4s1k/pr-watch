pub mod all;
pub mod branch;
pub mod checks;
pub mod devbug;
pub mod fold;
pub mod found;
pub mod history;
pub mod joined;
pub mod landing;
pub mod listing;
pub mod pairs;
pub mod partfiles;
pub mod pictures;
pub mod priority;
pub mod queuegit;
pub mod ran;
pub mod scrub;
pub mod specs;
pub mod text;

use self::branch::Branch;
use self::fold::Fold;
use self::found::Found;
use self::history::History;
use self::listing::{Listed, Listing};
use self::pairs::Pairs;
use self::partfiles::PartFiles;
use self::priority::{Priorities, Setter};
use self::queuegit::QueueGit;
use self::text::{from_text, no_dots, slug, slug_of, title_of_text};
use crate::cmds::devhome::DevHome;
use crate::reader::handorder::HandOrder;
use crate::reader::items::{is_sha, is_version, lanes, Done, Item, Priority, Why};
use crate::reader::order::Order;
use crate::reader::parts::{need_of, total_of_item};
use crate::reader::Kept;
use crate::ship::shipenv::ShipEnv;
use crate::Error;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

pub const BRANCH: &str = "queue";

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
    pub(crate) history: History,
    pub(crate) git: QueueGit,
    pub(crate) fold: Fold,
}

impl Queue {
    pub fn save_locked(&self, message: &str) -> bool {
        self.git.save_locked(message)
    }

    pub fn at(tools: &Path) -> Queue {
        Queue::at_with(tools, &ShipEnv::from_process())
    }

    pub fn at_with(tools: &Path, env: &ShipEnv) -> Queue {
        Queue::new(
            tools,
            env.repo
                .clone()
                .unwrap_or_else(|| tools.parent().unwrap_or(tools).to_path_buf()),
            env.git
                .clone()
                .unwrap_or_else(|| PathBuf::from("/usr/bin/git")),
            Duration::from_millis(env.git_timeout_ms.unwrap_or(60000)),
        )
    }

    pub fn new(tools: &Path, repo: PathBuf, git_bin: PathBuf, timeout: Duration) -> Queue {
        let root = DevHome::of(tools).join(BRANCH);
        let branch = Branch {
            tools: tools.to_path_buf(),
            repo,
            root: root.clone(),
            bin: git_bin,
            timeout,
        };
        let pairs = Pairs { root };
        let history = History {
            tools: tools.to_path_buf(),
            branch: branch.clone(),
        };
        let git = QueueGit {
            tools: tools.to_path_buf(),
            branch: branch.clone(),
            pairs: pairs.clone(),
        };
        let fold = Fold {
            pairs: pairs.clone(),
        };
        Queue {
            tools: tools.to_path_buf(),
            branch,
            pairs,
            history,
            git,
            fold,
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
        self.history.say(line);
    }

    pub fn not_queued(&self, line: &str) {
        self.history.not_queued(line);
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
        let now = jiff::Timestamp::now();
        let turn = Order::saved_turn(
            &mut Kept::default(),
            &DevHome::of(&self.tools).join("state"),
            lane,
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
        self.fold.replace(self, lane, name, text, state)
    }

    pub fn replace_part(
        &self,
        lane: &str,
        name: &str,
        part: &str,
        text: &str,
        state: &str,
    ) -> Result<(), Error> {
        self.fold.replace_part(self, lane, name, part, text, state)
    }

    pub fn drop_part(&self, lane: &str, name: &str, part: &str, state: &str) -> Result<(), Error> {
        self.fold.drop_part(self, lane, name, part, state)
    }

    pub fn fold(&self, lane: &str, size: &str, title: &str, ids: &[&str]) -> Result<String, Error> {
        self.fold.fold(self, lane, size, title, ids)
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

    pub fn listed(&self, lane: &str, title: &str) -> Option<bool> {
        Listing::of(&self.pairs, &Queue::dir_of("queued", lane)).has(title)
    }

    pub fn listing(&self, lane: &str) -> Option<Listed> {
        Listing::of(&self.pairs, &Queue::dir_of("queued", lane)).read()
    }

    pub fn title_in(&self, lane: &str, name: &str, state: &str) -> String {
        self.items_in(state, lane)
            .into_iter()
            .find(|f| f.name == name)
            .map(|f| f.title)
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| name.to_string())
    }

    pub fn is_building(&self, lane: &str, title: &str) -> bool {
        self.history.is_building(lane, title)
    }

    pub fn is_held(&self, lane: &str, title: &str) -> bool {
        self.history.is_held(lane, title)
    }

    pub(crate) fn pair_at(&self, state: &str, lane: &str, name: &str) -> Result<String, Error> {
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
        self.history.moved(lane, title, from, to, why);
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
        if from == "parked" && to != "parked" {
            self.remove_delete_topic(name);
        }
        Ok(went)
    }

    fn remove_delete_topic(&self, name: &str) {
        let _ = fs::remove_file(DevHome::of(&self.tools).join(format!("topics/delete-{name}.md")));
    }

    pub fn parked_session_pids(
        &self,
        lane: &str,
        title: &str,
        is_ours: impl Fn(&Path, i32) -> bool,
    ) -> Vec<i32> {
        self.history.parked_session_pids(lane, title, is_ours)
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
        self.history.end_parked_sessions(lane, &title);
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
        let changed = self.branch.git(&status);
        if !changed.ok() {
            return Err(Error::Refused(format!(
                "{rel}: git could not check it for changes, kept"
            )));
        }
        if !changed.stdout.trim().is_empty() {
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
        if from == "parked" {
            self.remove_delete_topic(&item.id);
        }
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
        if is_sha(mark) {
            landing::Landing::of(self).check(mark)?;
        }
        let from = self.where_is(lane, name, &["queued", "later", "parked"]);
        let done = Done {
            sha: (!is_version(mark)).then(|| mark.to_string()),
            version: is_version(mark).then(|| mark.to_string()),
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

    pub(crate) fn waiting(&self) -> Vec<(&'static str, Item)> {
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

    pub(crate) fn retarget(&self, ids: &[&str], to: Option<&str>, why: &str) -> Vec<String> {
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
        self.history.shipped_shas(lane, title)
    }

    pub fn was_done(&self, lane: &str, start: &str) -> bool {
        self.history.was_done(lane, start)
    }

    pub fn shipped(&self, lane: &str, name: &str, title: &str) -> Vec<String> {
        self.history.shipped(self, lane, name, title)
    }

    pub fn sync(&self) -> bool {
        self.git.sync(&self.history)
    }
}
