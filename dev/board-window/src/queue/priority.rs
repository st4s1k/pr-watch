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

pub(crate) type LaneRow = (&'static str, &'static str, &'static str);

pub const MAINTAINER: &str = "maintainer";
pub const ARGS: &str =
    "<queue|bugs|testfix|tools|refactor> <item name or title start> <low|medium|high|urgent>";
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
            .unwrap_or_else(|| "groom".into());
        Setter::Agent(by.trim_start_matches("the ").to_string())
    }

    pub(super) fn name(&self) -> &str {
        match self {
            Setter::Maintainer => MAINTAINER,
            Setter::Agent(name) => name,
        }
    }

    pub(super) fn refusal(&self, item: &Item, level: Priority) -> Option<String> {
        if *self == Setter::Maintainer {
            return None;
        }
        if level == Priority::Urgent {
            return Some("only the maintainer sets urgent".to_string());
        }
        (item.priority_by.as_deref() == Some(MAINTAINER))
            .then(|| format!("\"{}\" keeps the maintainer's priority", item.title))
    }
}

impl Item {
    pub(crate) fn with_priority(self, level: Priority, by: &str) -> Item {
        Item {
            priority: Some(level),
            priority_by: Some(by.to_string()),
            vip: None,
            ..self
        }
    }
}

impl Priority {
    pub(crate) fn lane_of(word: &str) -> Option<LaneRow> {
        let rows = &LANES[..RUNNERS];
        let word = if word == "features" { "app" } else { word };
        let row = rows
            .iter()
            .find(|l| l.1 == word)
            .or_else(|| rows.iter().find(|l| l.0 == word));
        row.map(|l| (l.0, l.1, l.3))
    }

    fn plain(text: &str) -> String {
        no_dots(&text.split_whitespace().collect::<Vec<_>>().join(" ")).to_lowercase()
    }

    pub(crate) fn resolve(q: &Queue, lane: LaneRow, start: &str) -> Result<Found, Told> {
        let want = Priority::plain(start);
        let file_name = start.trim().trim_end_matches(".item");
        let all = q.items_in("queued", lane.0);
        let (exact, others): (Vec<Found>, Vec<Found>) = all
            .into_iter()
            .partition(|i| i.name == file_name || Priority::plain(&i.title) == want);
        let mut hits = if exact.is_empty() {
            others
                .into_iter()
                .filter(|i| !want.is_empty() && Priority::plain(&i.title).starts_with(&want))
                .collect()
        } else {
            exact
        };
        if hits.len() != 1 {
            let names: Vec<&str> = hits.iter().map(|h| h.name.as_str()).collect();
            let why = if hits.is_empty() {
                format!("no item called \"{start}\" in {}'s queue", lane.2)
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

    pub(crate) fn say(self, q: &Queue, folder: &str, title: &str, who: &str) {
        let tag = Priority::lane_of(folder).map_or(String::new(), |lane| tag_of(lane.1));
        files::say(
            &q.tools,
            &format!("{tag}priority {}: {title} (by {who})", self.word()),
        );
    }

    pub(crate) fn put(self, q: &Queue, folder: &str, id: &str, by: &str) -> Result<String, Error> {
        let state = q.where_is(folder, id, &["queued", "later"]);
        let item = q.pairs.read(&Pairs::rel_of(state, folder, id))?;
        let title = item.title.clone();
        q.pairs.write(state, &item.with_priority(self, by))?;
        Ok(title)
    }

    pub(crate) fn locked<T>(q: &Queue, work: impl FnOnce() -> T) -> Result<T, Error> {
        with_lock(
            &DevHome::of(&q.tools).join("state/queue-folder.lock.d"),
            work,
        )
    }

    fn usage() -> Told {
        Told::failed(2, format!("usage: prw-dev run priority {ARGS}"))
    }

    pub fn set(q: &Queue, args: &[String], setter: &Setter) -> Told {
        let Some((word, [lane, start @ ..])) = args.split_last() else {
            return Priority::usage();
        };
        let Some(level) = Priority::of_word(word).filter(|_| !start.is_empty()) else {
            return Priority::usage();
        };
        let Some(row) = Priority::lane_of(lane) else {
            let names: Vec<&str> = LANES[..RUNNERS].iter().map(|l| l.1).collect();
            return refused(format!("no build loop {lane}: {}", names.join(", ")));
        };
        let hit = match Priority::resolve(q, row, &start.join(" ")) {
            Ok(hit) => hit,
            Err(why) => return why,
        };
        let item = match q.pairs.read(&Pairs::rel_of("queued", row.0, &hit.name)) {
            Ok(item) => item,
            Err(why) => return Told::failed(1, why.to_string()),
        };
        if let Some(why) = setter.refusal(&item, level) {
            return refused(why);
        }
        if item.priority() == level && item.priority_by.as_deref() == Some(setter.name()) {
            return Told::said(format!("\"{}\" is already {word}\n", hit.title));
        }
        let wrote = Priority::locked(q, || {
            let title = level.put(q, row.0, &hit.name, setter.name())?;
            level.say(q, row.0, &title, setter.name());
            q.branch.save(&format!("priority {word}: {}", hit.title));
            Ok::<(), Error>(())
        })
        .and_then(|done| done);
        match wrote {
            Ok(()) => Told::said(format!("\"{}\" is now {word}\n", hit.title)),
            Err(why) => Told::failed(1, why.to_string()),
        }
    }

    fn shown(q: &Queue, row: LaneRow) -> Vec<(String, Priority)> {
        let state = DevHome::of(&q.tools).join("state");
        let mut kept = Kept::default();
        let items: Vec<Item> = items::folder(&mut kept, &q.pairs.root, row.0)
            .rows
            .into_iter()
            .map(|(item, ..)| item)
            .collect();
        let lifted = priorityneeds::lifted(&mut kept, &q.tools);
        let level =
            |at: usize| priorityneeds::level_of(&lifted, &items[at].id, items[at].priority());
        let hand = HandOrder::read(&mut kept, &state, row.0);
        let turn = Order::saved_turn(&mut kept, &state, row.0, row.1);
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

    pub fn move_row(q: &Queue, args: &[String], setter: &Setter) -> Told {
        let [lane, id, side, other] = args else {
            return Priority::move_usage();
        };
        let (Some(row), "before" | "after") = (Priority::lane_of(lane), side.as_str()) else {
            return Priority::move_usage();
        };
        let order = Priority::shown(q, row);
        let level_of = |id: &str| {
            order
                .iter()
                .find(|(queued, _)| queued == id)
                .map(|(_, level)| *level)
                .ok_or_else(|| refused(format!("no item called \"{id}\" in {}'s queue", row.2)))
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
        let wrote = Priority::locked(q, || {
            Priority::keep_drop(q, row.0, &order, level, (id, side, other))
        })
        .and_then(|done| done);
        if let Err(why) = wrote {
            return Told::failed(1, why.to_string());
        }
        files::say(
            &q.tools,
            &format!(
                "{}priority order: {id} {side} {other} (by {})",
                tag_of(row.1),
                setter.name()
            ),
        );
        Told::said(format!("\"{id}\" is now {side} \"{other}\"\n"))
    }

    fn keep_drop(
        q: &Queue,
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
        HandOrder::add(&DevHome::of(&q.tools).join("state"), folder, drop)
    }

    fn move_usage() -> Told {
        Told::failed(2, format!("usage: prw-dev run priority-move {MOVE_ARGS}"))
    }

    pub fn convert(q: &Queue) -> Result<(), Error> {
        let state = DevHome::of(&q.tools).join("state");
        let mut written = vec![];
        for (id, name, ..) in &LANES[..RUNNERS] {
            for word in [id, name] {
                let file = state.join(format!("vip-{word}.json"));
                if file.is_file() {
                    written.extend(Priority::convert_file(q, id, &file)?);
                }
            }
        }
        if written.is_empty() {
            return Ok(());
        }
        let mut add = vec!["add", "--"];
        add.extend(written.iter().map(String::as_str));
        q.branch.git(&add);
        q.branch.commit("queue: VIP marks are now priority high");
        Ok(())
    }

    fn convert_file(q: &Queue, lane: &str, file: &Path) -> Result<Vec<String>, Error> {
        let text = fs::read_to_string(file).at(file.display().to_string())?;
        let marks: Vec<Value> = serde_json::from_str(&text).unwrap_or_default();
        let mut written = vec![];
        for item in q.pairs.in_dir(lane) {
            if marks.iter().any(|m| m["item"] == item.id.as_str()) {
                let level = item.priority().max(Priority::High);
                let high = item.with_priority(level, MAINTAINER);
                written.push(q.pairs.write("queued", &high)?);
            }
        }
        fs::remove_file(file).at(file.display().to_string())?;
        Ok(written)
    }
}
