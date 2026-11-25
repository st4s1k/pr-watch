// The lane's queue as a loop reads it (what both real worlds share, with pass.rs): the items it can build now by the queue
// rule (reader/order.rs, the rule the board shows), the picture check on a picked item (queue/pictures.rs), the VIP marks,
// the items added since the last look. The lane is the ship world's (`ship.lane`): its id is its queue folder, its stop and
// its key in the holds; its state name is the usage gate's, the turn's and the marks file's.
use super::pick::Pick;
use crate::cmds::devhome::DevHome;
use crate::cmds::lanemark::LaneMark;
use crate::cmds::queuedir;
use crate::queue::pictures::{drawn, named, Wait, Waits};
use crate::queue::vip::Vip;
use crate::queue::Queue;
use crate::reader::items::{self, Item};
use crate::reader::order::Order;
use crate::reader::parts::Parts;
use crate::reader::queue::{known, text_in, At};
use crate::reader::{parts, vipneeds, Kept};
use crate::room::plain;
use crate::ship::lane::Lane;
use crate::ship::world::Real as Ship;
use jiff::Timestamp;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;

/// The queue of one lane: the ship world it reads
pub struct LaneQueue<'a>(pub &'a Ship);

impl LaneQueue<'_> {
    /// The queued items of the lane that wait for no need and no missing picture, in file order (reader/queue.rs holds back the same rows;
    /// an item with the lane's "pause here" mark stays so `Nap::pause_here` stops before it)
    pub fn buildable(&self, kept: &mut Kept) -> Vec<Item> {
        let ship = self.0;
        let queue = &ship.q.pairs.root;
        let waits = Waits::read(&DevHome::of(&ship.q.tools).join("state"));
        self.ended_without_picture(&waits);
        let pause = plain(&self.pause_mark());
        let paused = |title: &str| !pause.is_empty() && plain(title) == pause;
        let found: Vec<Item> = items::folder(kept, queue, &ship.lane.folder)
            .rows
            .into_iter()
            .map(|(item, ..)| item)
            .filter(|item| !waits.contains_key(&item.id) || paused(&item.title))
            .collect();
        let known = found
            .iter()
            .any(|item| !item.needs.is_empty())
            .then(|| known(kept, queue)); // a lane with no needs reads nothing more
        let Some(known) = known else { return found };
        let done = |id: &str| known.get(id).is_some_and(|(_, at)| *at == At::Done);
        found
            .into_iter()
            .filter(|item| {
                parts::unmet(&item.needs, done, |id| text_in(kept, queue, &known, id)).is_empty()
            })
            .collect()
    }

    /// True when every picture `pick` names is there. When one is missing: writes the wait record, starts the mockup session once,
    /// says one queue.log line, and returns false. A record not written starts no session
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
            return false; // no record: nothing is started, the next pass tries again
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

    /// A mockup session that ended with a picture still missing: says so once and marks its wait "no agent" (the board then says to
    /// start it), so a failed or cut-off session is not silent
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

    /// The item as a loop takes it: its file, its title, its whole text and its size
    pub fn pick_of(&self, item: &Item) -> Pick {
        let ship = self.0;
        Pick {
            name: format!("{}.json", item.id),
            title: item.title.clone(),
            text: ship.words(&ship.lane.folder, &item.id).unwrap_or_default(),
            size: item.size.word().to_string(),
        }
    }

    /// `free` in the order the runner picks them, at the lane's saved turn
    pub fn ordered(&self, kept: &mut Kept, free: &[Item]) -> Vec<Pick> {
        let ship = self.0;
        let turn = Order::saved_turn(
            kept,
            &DevHome::of(&ship.q.tools).join("state"),
            &ship.lane.folder,
            Lane::state_of(&ship.lane.env),
        );
        Order {
            items: free,
            turn,
            now: Timestamp::now(),
        }
        .picks()
        .into_iter()
        .map(|at| self.pick_of(&free[at]))
        .collect()
    }

    /// The first item of the queue folder by the queue rule; none when no item can be built now
    pub fn first_item(&self) -> Option<Pick> {
        let mut kept = Kept::default();
        let free = self.buildable(&mut kept);
        self.ordered(&mut kept, &free).into_iter().next()
    }

    /// The first file of the queue folder that cannot be read as an item, in the read's own words; "" when each reads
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

    /// The first VIP item this lane can build now: a mark of its own or an item a mark of any lane needs (reader/vipneeds.rs), with
    /// no need of its own left and not one `skip` names by its title (being shipped, or the other builder's). The marks whose item
    /// left the queue are dropped first
    pub fn vip_item(&self, skip: &dyn Fn(&Pick) -> bool) -> Option<Pick> {
        self.vip_picks(skip).into_iter().next()
    }

    fn vip_picks(&self, skip: &dyn Fn(&Pick) -> bool) -> Vec<Pick> {
        let (q, lane) = (&self.0.q, self.0.lane.folder.as_str());
        let queued: Vec<String> = q
            .items_in("queued", lane)
            .into_iter()
            .map(|item| item.name)
            .collect();
        Vip(q).live(lane, &queued);
        let mut kept = Kept::default();
        let lifted = vipneeds::lifted(&mut kept, &q.tools);
        if lifted.is_empty() {
            return vec![];
        }
        let free = self.buildable(&mut kept);
        lifted
            .iter()
            .filter_map(|id| {
                free.iter()
                    .find(|item| item.id == *id)
                    .map(|item| self.pick_of(item))
                    .filter(|pick| !skip(pick))
            })
            .collect()
    }

    /// That item's build ended: its mark is gone, unless its text says more parts are to build
    pub fn vip_done(&self, name: &str) {
        let (ship, id) = (self.0, name.strip_suffix(".json").unwrap_or(name));
        let lane = ship.lane.folder.as_str();
        if !ship.words(lane, id).is_some_and(|text| Parts::more(&text)) {
            let _ = Vip(&ship.q).done(lane, id); // not written: the mark of an item gone is dropped at the next look
        }
    }

    /// The titles of the items added since the last look (hand-written ones committed first, the queue branch pulled and pushed);
    /// the first look only notes the files there are (state/queue-seen-<lane>.json)
    pub fn new_items(&self) -> Vec<String> {
        let (ship, q, lane) = (self.0, &self.0.q, self.0.lane.folder.as_str());
        if let Err(why) = queuedir::run_on(q, &["sync".to_string()]) {
            q.say(&why.to_string());
        }
        let all = q.items_in("queued", lane);
        let file = ship.state(&format!("queue-seen-{lane}.json"));
        let seen: Option<Vec<String>> = fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok());
        let names: Vec<&str> = all.iter().map(|item| item.name.as_str()).collect();
        let _ = fs::write(&file, serde_json::to_string(&names).unwrap_or_default());
        let Some(seen) = seen else { return vec![] };
        let stem = |name: &str| {
            name.strip_suffix(".item")
                .or_else(|| name.strip_suffix(".json"))
                .unwrap_or(name)
                .to_string()
        }; // a file turned into a pair is not new
        let seen: Vec<String> = seen.iter().map(|name| stem(name)).collect();
        all.into_iter()
            .filter(|item| !seen.contains(&item.name))
            .map(|item| item.title)
            .collect()
    }

    /// The lane's "pause here" title from its own marks file only (state/lane-<lane>.json, kind pause-here); "" when none
    pub fn pause_mark(&self) -> String {
        let ship = self.0;
        let state = DevHome::of(&ship.q.tools).join("state");
        let file = state.join(LaneMark::file_name(&state, Lane::state_of(&ship.lane.env)));
        let marks: Option<Value> = fs::read_to_string(file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok());
        marks
            .as_ref()
            .and_then(|marks| marks["pause-here"].as_str())
            .unwrap_or("")
            .to_string()
    }
}
