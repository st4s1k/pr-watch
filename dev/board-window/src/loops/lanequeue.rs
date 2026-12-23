use super::handholds::HandHolds;
use super::pick::Pick;
use crate::cmds::devhome::DevHome;
use crate::cmds::files;
use crate::cmds::lanemark::LaneMark;
use crate::cmds::queuedir;
use crate::queue::pictures::{drawn, named, Wait, Waits};
use crate::queue::text::no_dots;
use crate::queue::Queue;
use crate::reader::handorder::HandOrder;
use crate::reader::items::{self, Item, Priority};
use crate::reader::order::Order;
use crate::reader::queue::{known, text_in, At};
use crate::reader::{parts, priorityneeds, Kept};
use crate::ship::lane::Lane;
use crate::ship::trylock::TryLock;
use crate::ship::world::Real as Ship;
use jiff::Timestamp;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub struct LaneQueue<'a>(pub &'a Ship);

impl LaneQueue<'_> {
    pub fn buildable(&self, kept: &mut Kept) -> Vec<Item> {
        let ship = self.0;
        let queue = &ship.q.pairs.root;
        let state = DevHome::of(&ship.q.tools).join("state");
        let waits = Waits::read(&state);
        self.ended_without_picture(&waits);
        let pause = self.pause_mark();
        let pause = pause.trim();
        let paused = |id: &str| !pause.is_empty() && id == pause;
        let found: Vec<Item> = items::folder(kept, queue, &ship.lane.folder)
            .rows
            .into_iter()
            .map(|(item, ..)| item)
            .filter(|item| !waits.contains_key(&item.id) || paused(&item.id))
            .filter(|item| !HandHolds::holds(&state, &item.id))
            .collect();
        let known = found
            .iter()
            .any(|item| !item.needs.is_empty())
            .then(|| known(kept, queue));
        let Some(known) = known else { return found };
        let done = |id: &str| known.get(id).is_some_and(|(_, at)| *at == At::Done);
        found
            .into_iter()
            .filter(|item| {
                parts::unmet(&item.needs, done, |id| text_in(kept, queue, &known, id)).is_empty()
            })
            .collect()
    }

    pub fn picture_ready(&self, pick: &Pick) -> bool {
        let ship = self.0;
        let state = DevHome::of(&ship.q.tools).join("state");
        let id = pick.name.strip_suffix(".json").unwrap_or(&pick.name);
        if Waits::read(&state).contains_key(id) {
            return false;
        }
        let missing: Vec<String> = named(&pick.text, &ship.home)
            .into_iter()
            .filter(|(_, full)| !full.is_file())
            .map(|(written, _)| written)
            .collect();
        if missing.is_empty() {
            return true;
        }
        let joined = missing.join(", ");
        let wait = Wait {
            title: pick.title.clone(),
            lane: ship.lane.folder.clone(),
            missing,
            at: Queue::now(),
            agent: false,
        };
        if let Err(why) = Waits::put(&state, id, wait.clone()) {
            ship.q.say(&format!("{}: needs a picture, {joined} is missing; the wait could not be written ({why}), no mockup agent started", pick.title));
            return false;
        }
        let brief = format!(
            "Follow `dev/agents/mockup.md`. Draw the picture again at `{joined}`, from this item's text. Report its path.\n\n{}",
            pick.text
        );
        let agent = (ship.draw)(ship, id, &brief);
        if agent {
            let _ = Waits::put(&state, id, Wait { agent, ..wait });
        }
        let tail = if agent {
            "the mockup agent draws it again"
        } else {
            "the mockup agent did not start"
        };
        ship.q.say(&format!(
            "{}: needs a picture, {joined} is missing; {tail}",
            pick.title
        ));
        false
    }

    fn ended_without_picture(&self, waits: &BTreeMap<String, Wait>) {
        let ship = self.0;
        let state = DevHome::of(&ship.q.tools).join("state");
        for (id, wait) in waits
            .iter()
            .filter(|(_, w)| w.agent && !drawn(w, &ship.home))
        {
            if Waits::end_file(&state, id).is_file() {
                let _ = Waits::put(
                    &state,
                    id,
                    Wait {
                        agent: false,
                        ..wait.clone()
                    },
                );
                ship.q.say(&format!(
                    "{}: the mockup agent ended and {} is still missing",
                    wait.title,
                    wait.missing.join(", ")
                ));
            }
        }
    }

    pub fn pick_of(&self, item: &Item) -> Pick {
        let ship = self.0;
        Pick {
            name: format!("{}.json", item.id),
            title: item.title.clone(),
            text: ship.words(&ship.lane.folder, &item.id).unwrap_or_default(),
            size: item.size.word().to_string(),
            level: item.priority(),
        }
    }

    pub fn ordered(&self, kept: &mut Kept, free: &[Item]) -> Vec<Pick> {
        let ship = self.0;
        let turn = Order::saved_turn(
            kept,
            &DevHome::of(&ship.q.tools).join("state"),
            &ship.lane.folder,
        );
        let lifted = priorityneeds::lifted(kept, &ship.q.tools);
        let level = |at: usize| priorityneeds::level_of(&lifted, &free[at].id, free[at].priority());
        let picks = Order {
            items: free,
            turn,
            now: Timestamp::now(),
        }
        .picks();
        let state = DevHome::of(&ship.q.tools).join("state");
        let hand = HandOrder::read(kept, &state, &ship.lane.folder);
        let rows = picks
            .into_iter()
            .map(|at| (level(at), free[at].id.clone(), at));
        hand.arrange(rows.collect())
            .into_iter()
            .map(|at| Pick {
                level: level(at),
                ..self.pick_of(&free[at])
            })
            .collect()
    }

    pub fn first_item(&self) -> Option<Pick> {
        let mut kept = Kept::default();
        let free = self.buildable(&mut kept);
        self.ordered(&mut kept, &free).into_iter().next()
    }

    pub fn unread_line(&self) -> String {
        items::folder(
            &mut Kept::default(),
            &self.0.q.pairs.root,
            &self.0.lane.folder,
        )
        .bad
        .into_iter()
        .next()
        .unwrap_or_default()
    }

    pub fn first_lifted(&self, skip: &dyn Fn(&Pick) -> bool) -> Option<Pick> {
        let mut kept = Kept::default();
        if priorityneeds::lifted(&mut kept, &self.0.q.tools).is_empty() {
            return None;
        }
        let free = self.buildable(&mut kept);
        self.ordered(&mut kept, &free)
            .into_iter()
            .find(|pick| pick.level >= Priority::High && !skip(pick))
    }

    pub fn is_urgent(&self, title: &str) -> bool {
        let want = no_dots(title);
        self.urgent_items()
            .iter()
            .any(|item| no_dots(&item.title) == want)
    }

    pub fn urgent_ids(&self) -> Vec<String> {
        self.urgent_items()
            .into_iter()
            .map(|item| item.id)
            .collect()
    }

    fn urgent_items(&self) -> Vec<Item> {
        let mut kept = Kept::default();
        let lifted = priorityneeds::lifted(&mut kept, &self.0.q.tools);
        items::folder(&mut kept, &self.0.q.pairs.root, &self.0.lane.folder)
            .rows
            .into_iter()
            .map(|(item, ..)| item)
            .filter(|item| {
                priorityneeds::level_of(&lifted, &item.id, item.priority()) == Priority::Urgent
            })
            .collect()
    }

    fn stem(name: &str) -> String {
        name.strip_suffix(".item")
            .or_else(|| name.strip_suffix(".json"))
            .unwrap_or(name)
            .to_string()
    }

    pub fn new_items(&self) -> Vec<String> {
        let (ship, q, lane) = (self.0, &self.0.q, self.0.lane.folder.as_str());
        if let Err(why) = queuedir::run_on(q, &["sync".to_string()]) {
            q.say(&why.to_string());
        }
        let mut all = vec![];
        let file = ship.state(&format!("queue-seen-{lane}.json"));
        let lock = ship.state(&format!("queue-seen-{lane}.lock"));
        let look = Self::seen_and_listed(&lock, &file, || {
            let listed = q.listing(lane)?;
            all.clone_from(&listed.items);
            Some(listed)
        });
        let Some((Some(seen), _)) = look else {
            return vec![];
        };
        let seen: Vec<String> = seen.iter().map(|name| Self::stem(name)).collect();
        all.into_iter()
            .filter(|item| !seen.contains(&item.name))
            .map(|item| item.title)
            .collect()
    }

    pub fn seen_and_listed(
        lock: &Path,
        file: &Path,
        list: impl FnOnce() -> Option<crate::queue::listing::Listed>,
    ) -> Option<(Option<Vec<String>>, Vec<String>)> {
        let _guard = TryLock::guard(lock)?;
        let listed = list()?;
        let seen: Option<Vec<String>> = fs::read_to_string(file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok());
        let mut names: Vec<String> = listed.items.into_iter().map(|item| item.name).collect();
        if let Some(prev) = &seen {
            let prev: Vec<String> = prev.iter().map(|name| Self::stem(name)).collect();
            for name in listed.unread {
                if prev.contains(&name) && !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        let _ = files::put_unique(file, &serde_json::to_string(&names).unwrap_or_default());
        Some((seen, names))
    }

    pub fn pause_mark(&self) -> String {
        let ship = self.0;
        let state = DevHome::of(&ship.q.tools).join("state");
        LaneMark::pause_here(&state, Lane::state_of(&ship.lane.env))
    }
}
