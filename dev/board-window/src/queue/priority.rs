use super::found::Found;
use super::pairs::Pairs;
use super::text::no_dots;
use super::Queue;
use crate::cmds::devhome::DevHome;
use crate::cmds::files::{self, with_lock};
use crate::cmds::told::Told;
use crate::control::{refused, tag_of};
use crate::error::IoAt;
use crate::reader::doctors::{LANES, RUNNERS};
use crate::reader::handorder::{Dropped, HandOrder};
use crate::reader::items::{self, Item, Priority};
use crate::reader::order::Order;
use crate::reader::{priorityneeds, Kept};
use crate::Error;
use jiff::Timestamp;
use serde_json::Value;
use std::fs;
use std::path::Path;

#[derive(Clone, Copy)]
pub(crate) struct LaneRow {
    pub(crate) folder: &'static str,
    pub(crate) word: &'static str,
    pub(crate) who: &'static str,
}

pub const MAINTAINER: &str = "maintainer";
pub const DEV_CHAT: &str = "dev-chat";
pub const GROOM: &str = "groom";
pub const ARGS: &str =
    "<queue|bugs|testfix|tools|refactor> <item name or title start> <low|medium|high|urgent|groom>";
pub const MOVE_ARGS: &str = "<queue|bugs|testfix|tools|refactor> <id> before|after <id>";

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Setter {
    Maintainer,
    Agent(String),
}

impl Setter {
    pub fn of_env() -> Setter {
        let by = std::env::var("QUEUE_BY")
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| GROOM.into());
        Setter::Agent(by.trim_start_matches("the ").to_string())
    }

    pub(super) fn name(&self) -> &str {
        match self {
            Setter::Maintainer => MAINTAINER,
            Setter::Agent(name) => name,
        }
    }

    pub fn holds(by: Option<&str>) -> bool {
        matches!(by, Some(MAINTAINER | DEV_CHAT))
    }

    pub(super) fn refusal(&self, item: &Item, level: Priority) -> Option<String> {
        if *self == Setter::Maintainer {
            return None;
        }
        let dev_chat_urgent = self.name() == DEV_CHAT && level == Priority::Urgent;
        if level == Priority::Urgent && !dev_chat_urgent {
            return Some("only the maintainer sets urgent".to_string());
        }
        let by = item.priority_by.as_deref().filter(|_| !dev_chat_urgent);
        by.filter(|by| Setter::holds(Some(by)))
            .map(|by| format!("\"{}\" keeps the {by}'s priority", item.title))
    }
}

pub struct Priorities<'q> {
    q: &'q Queue,
}

impl<'q> Priorities<'q> {
    pub fn of(q: &'q Queue) -> Priorities<'q> {
        Priorities { q }
    }

    pub(crate) fn lane_of(word: &str) -> Option<LaneRow> {
        let rows = &LANES[..RUNNERS];
        let word = if word == "features" { "app" } else { word };
        let row = rows
            .iter()
            .find(|l| l.1 == word)
            .or_else(|| rows.iter().find(|l| l.0 == word));
        row.map(|l| LaneRow {
            folder: l.0,
            word: l.1,
            who: l.3,
        })
    }

    fn plain(text: &str) -> String {
        no_dots(&text.split_whitespace().collect::<Vec<_>>().join(" ")).to_lowercase()
    }

    pub(crate) fn resolve(&self, lane: LaneRow, start: &str) -> Result<Found, Told> {
        let want = Priorities::plain(start);
        let file_name = start.trim().trim_end_matches(".item");
        let all = self.q.items_in("queued", lane.folder);
        let (exact, others): (Vec<Found>, Vec<Found>) = all
            .into_iter()
            .partition(|i| i.name == file_name || Priorities::plain(&i.title) == want);
        let mut hits = if exact.is_empty() {
            others
                .into_iter()
                .filter(|i| !want.is_empty() && Priorities::plain(&i.title).starts_with(&want))
                .collect()
        } else {
            exact
        };
        if hits.len() != 1 {
            let names: Vec<&str> = hits.iter().map(|h| h.name.as_str()).collect();
            let why = if hits.is_empty() {
                format!("no item called \"{start}\" in {}'s queue", lane.who)
            } else {
                format!(
                    "more than one item starts \"{start}\": {}",
                    names.join(", ")
                )
            };
            return Err(refused(why));
        }
        Ok(hits.remove(0))
    }

    pub(crate) fn say(&self, level: Priority, folder: &str, title: &str, who: &str) {
        self.say_word(level.word(), folder, title, who);
    }

    fn say_word(&self, word: &str, folder: &str, title: &str, who: &str) {
        let tag = Priorities::lane_of(folder).map_or(String::new(), |lane| tag_of(lane.word));
        files::say(
            &self.q.tools,
            &format!("{tag}priority {word}: {title} (by {who})"),
        );
    }

    pub(crate) fn put(
        &self,
        level: Priority,
        folder: &str,
        id: &str,
        by: &str,
    ) -> Result<String, Error> {
        let state = self.q.where_is(folder, id, &["queued", "later"]);
        let item = self.q.pairs.read(&Pairs::rel_of(state, folder, id))?;
        let title = item.title.clone();
        self.q.pairs.write(state, &item.with_priority(level, by))?;
        Ok(title)
    }

    pub(crate) fn locked<T>(&self, work: impl FnOnce() -> T) -> Result<T, Error> {
        with_lock(
            &DevHome::of(&self.q.tools).join("state/queue-folder.lock.d"),
            work,
        )
    }

    fn usage() -> Told {
        Told::failed(2, format!("usage: prw-dev run priority {ARGS}"))
    }

    pub fn set(&self, args: &[String], setter: &Setter) -> Told {
        let Some((word, [lane, start @ ..])) = args.split_last() else {
            return Priorities::usage();
        };
        let level = if word == GROOM {
            None
        } else {
            let Some(level) = Priority::of_word(word) else {
                return Priorities::usage();
            };
            Some(level)
        };
        if start.is_empty() {
            return Priorities::usage();
        }
        let Some(row) = Priorities::lane_of(lane) else {
            let names: Vec<&str> = LANES[..RUNNERS].iter().map(|l| l.1).collect();
            return refused(format!("no build loop {lane}: {}", names.join(", ")));
        };
        let hit = match self.resolve(row, &start.join(" ")) {
            Ok(hit) => hit,
            Err(why) => return why,
        };
        let item = match self
            .q
            .pairs
            .read(&Pairs::rel_of("queued", row.folder, &hit.name))
        {
            Ok(item) => item,
            Err(why) => return Told::failed(1, why.to_string()),
        };
        let Some(level) = level else {
            return self.hand_back(row, &hit, &item, setter);
        };
        if let Some(why) = setter.refusal(&item, level) {
            return refused(why);
        }
        if item.priority() == level && item.priority_by.as_deref() == Some(setter.name()) {
            return Told::said(format!("\"{}\" is already {word}\n", hit.title));
        }
        let wrote = self
            .locked(|| {
                let title = self.put(level, row.folder, &hit.name, setter.name())?;
                self.say(level, row.folder, &title, setter.name());
                self.q
                    .branch
                    .save(&format!("priority {word}: {}", hit.title));
                Ok::<(), Error>(())
            })
            .and_then(|done| done);
        match wrote {
            Ok(()) => Told::said(format!("\"{}\" is now {word}\n", hit.title)),
            Err(why) => Told::failed(1, why.to_string()),
        }
    }

    fn hand_back(&self, row: LaneRow, hit: &Found, item: &Item, setter: &Setter) -> Told {
        if *setter != Setter::Maintainer {
            return refused("only the maintainer hands a priority back to the groom".to_string());
        }
        if item.priority() == Priority::Urgent {
            return refused("urgent is the maintainer's only".to_string());
        }
        if !Setter::holds(item.priority_by.as_deref()) {
            return Told::said(format!("the groom already decides \"{}\"\n", hit.title));
        }
        let wrote = self
            .locked(|| {
                let title = self.put(item.priority(), row.folder, &hit.name, GROOM)?;
                self.say_word(GROOM, row.folder, &title, setter.name());
                self.q
                    .branch
                    .save(&format!("priority {GROOM}: {}", hit.title));
                Ok::<(), Error>(())
            })
            .and_then(|done| done);
        match wrote {
            Ok(()) => Told::said(format!("the groom now decides \"{}\"\n", hit.title)),
            Err(why) => Told::failed(1, why.to_string()),
        }
    }

    fn shown(&self, row: LaneRow) -> Vec<(String, Priority)> {
        let state = DevHome::of(&self.q.tools).join("state");
        let mut kept = Kept::default();
        let items: Vec<Item> = items::folder(&mut kept, &self.q.pairs.root, row.folder)
            .rows
            .into_iter()
            .map(|(item, ..)| item)
            .collect();
        let lifted = priorityneeds::lifted(&mut kept, &self.q.tools);
        let level =
            |at: usize| priorityneeds::level_of(&lifted, &items[at].id, items[at].priority());
        let hand = HandOrder::read(&mut kept, &state, row.folder);
        let turn = Order::saved_turn(&mut kept, &state, row.folder, row.word);
        let picks = Order {
            items: &items,
            turn,
            now: Timestamp::now(),
        }
        .picks();
        let rows = picks.into_iter().map(|at| {
            let (id, level) = (items[at].id.clone(), level(at));
            (level, id.clone(), (id, level))
        });
        hand.arrange(rows.collect())
    }

    pub fn move_row(&self, args: &[String], setter: &Setter) -> Told {
        let [lane, id, side, other] = args else {
            return Priorities::move_usage();
        };
        let (Some(row), "before" | "after") = (Priorities::lane_of(lane), side.as_str()) else {
            return Priorities::move_usage();
        };
        let order = self.shown(row);
        let level_of = |id: &str| {
            order
                .iter()
                .find(|(queued, _)| queued == id)
                .map(|(_, level)| *level)
                .ok_or_else(|| refused(format!("no item called \"{id}\" in {}'s queue", row.who)))
        };
        let (level, target) = match (level_of(id), level_of(other)) {
            (Ok(level), Ok(target)) => (level, target),
            (Err(why), _) | (_, Err(why)) => return why,
        };
        if level != target {
            return refused(format!(
                "\"{id}\" is {}, \"{other}\" is {}: a row moves inside its own priority",
                level.word(),
                target.word()
            ));
        }
        if id == other {
            return Told::said(format!("\"{id}\" stays where it is\n"));
        }
        let wrote = self
            .locked(|| self.keep_drop(row.folder, &order, level, (id, side, other)))
            .and_then(|done| done);
        if let Err(why) = wrote {
            return Told::failed(1, why.to_string());
        }
        files::say(
            &self.q.tools,
            &format!(
                "{}priority order: {id} {side} {other} (by {})",
                tag_of(row.word),
                setter.name()
            ),
        );
        Told::said(format!("\"{id}\" is now {side} \"{other}\"\n"))
    }

    fn keep_drop(
        &self,
        folder: &str,
        order: &[(String, Priority)],
        level: Priority,
        (id, side, other): (&str, &str, &str),
    ) -> Result<(), Error> {
        let mut rest: Vec<String> = order
            .iter()
            .filter(|(queued, own)| *own == level && queued != id)
            .map(|(queued, _)| queued.clone())
            .collect();
        let at = rest.iter().position(|x| x == other).unwrap_or(0);
        let drop = Dropped {
            id: id.to_string(),
            level,
            ahead_of: rest.split_off(at + usize::from(side == "after")),
        };
        HandOrder::add(&DevHome::of(&self.q.tools).join("state"), folder, drop)
    }

    fn move_usage() -> Told {
        Told::failed(2, format!("usage: prw-dev run priority-move {MOVE_ARGS}"))
    }

    pub fn convert(&self) -> Result<(), Error> {
        let state = DevHome::of(&self.q.tools).join("state");
        let mut written = vec![];
        for (id, name, ..) in &LANES[..RUNNERS] {
            for word in [id, name] {
                let file = state.join(format!("vip-{word}.json"));
                if file.is_file() {
                    written.extend(self.convert_file(id, &file)?);
                }
            }
        }
        if written.is_empty() {
            return Ok(());
        }
        let mut add = vec!["add", "--"];
        add.extend(written.iter().map(String::as_str));
        self.q.branch.git(&add);
        self.q
            .branch
            .commit("queue: VIP marks are now priority high");
        Ok(())
    }

    fn convert_file(&self, lane: &str, file: &Path) -> Result<Vec<String>, Error> {
        let text = fs::read_to_string(file).at(file.display().to_string())?;
        let marks: Vec<Value> = serde_json::from_str(&text).unwrap_or_default();
        let mut written = vec![];
        for item in self.q.pairs.in_dir(lane) {
            if marks.iter().any(|m| m["item"] == item.id.as_str()) {
                let level = item.priority().max(Priority::High);
                let high = item.with_priority(level, MAINTAINER);
                written.push(self.q.pairs.write("queued", &high)?);
            }
        }
        fs::remove_file(file).at(file.display().to_string())?;
        Ok(written)
    }
}
