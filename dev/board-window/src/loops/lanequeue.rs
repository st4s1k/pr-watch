// The lane's queue as a loop reads it (what both real worlds share, with pass.rs): the items it can build now by the queue
// rule (reader/order.rs, the rule the board shows), the VIP marks, the items added since the last look. The lane is the ship
// world's (`ship.lane`): its id is its queue folder, its stop and its key in the holds; its state name is the usage gate's, the
// turn's and the marks file's.
use super::pick::Pick;
use crate::cmds::lanemark::LaneMark;
use crate::cmds::queuedir;
use crate::queue::vip::Vip;
use crate::reader::items::{self, Item};
use crate::reader::order::Order;
use crate::reader::parts::Parts;
use crate::reader::queue::{known, text_in, At};
use crate::reader::{parts, vipneeds, Kept};
use crate::ship::lane::Lane;
use crate::ship::world::Real as Ship;
use jiff::Timestamp;
use serde_json::Value;
use std::fs;

/// The queue of one lane: the ship world it reads
pub struct LaneQueue<'a>(pub &'a Ship);

impl LaneQueue<'_> {
    /// The queued items of the lane that wait for no need, in file order (reader/queue.rs holds back the same rows)
    pub fn buildable(&self, kept: &mut Kept) -> Vec<Item> {
        let ship = self.0;
        let queue = &ship.q.pairs.root;
        let found: Vec<Item> = items::folder(kept, queue, &ship.lane.folder).rows.into_iter().map(|(item, ..)| item).collect();
        let known = found.iter().any(|item| !item.needs.is_empty()).then(|| known(kept, queue)); // a lane with no needs reads nothing more
        let Some(known) = known else { return found };
        let done = |id: &str| known.get(id).is_some_and(|(_, at)| *at == At::Done);
        found.into_iter().filter(|item| parts::unmet(&item.needs, done, |id| text_in(kept, queue, &known, id)).is_empty()).collect()
    }

    /// The item as a loop takes it: its file, its title, its whole text and its size
    pub fn pick_of(&self, item: &Item) -> Pick {
        let ship = self.0;
        Pick { name: format!("{}.json", item.id), title: item.title.clone(), text: ship.words(&ship.lane.folder, &item.id).unwrap_or_default(), size: item.size.word().to_string() }
    }

    /// `free` in the order the runner picks them, at the lane's saved turn
    pub fn ordered(&self, kept: &mut Kept, free: &[Item]) -> Vec<Pick> {
        let ship = self.0;
        let turn = Order::saved_turn(kept, &ship.q.tools.join("state"), &ship.lane.folder, Lane::state_of(&ship.lane.env));
        Order { items: free, turn, now: Timestamp::now() }.picks().into_iter().map(|at| self.pick_of(&free[at])).collect()
    }

    /// The first item of the queue folder by the queue rule; none when no item can be built now
    pub fn first_item(&self) -> Option<Pick> {
        let mut kept = Kept::default();
        let free = self.buildable(&mut kept);
        self.ordered(&mut kept, &free).into_iter().next()
    }

    /// The first file of the queue folder that cannot be read as an item, in the read's own words; "" when each reads
    pub fn unread_line(&self) -> String {
        items::folder(&mut Kept::default(), &self.0.q.pairs.root, &self.0.lane.folder).bad.into_iter().next().unwrap_or_default()
    }

    /// The first VIP item this lane can build now: a mark of its own or an item a mark of any lane needs (reader/vipneeds.rs), with
    /// no need of its own left and not one `skip` names by its title (being shipped, or the other builder's). The marks whose item
    /// left the queue are dropped first
    pub fn vip_item(&self, skip: &dyn Fn(&str) -> bool) -> Option<Pick> {
        let (q, lane) = (&self.0.q, self.0.lane.folder.as_str());
        let queued: Vec<String> = q.items_in("queued", lane).into_iter().map(|item| item.name).collect();
        Vip(q).live(lane, &queued);
        let mut kept = Kept::default();
        let lifted = vipneeds::lifted(&mut kept, &q.tools);
        if lifted.is_empty() {
            return None;
        }
        let free = self.buildable(&mut kept);
        lifted.iter().find_map(|id| free.iter().find(|item| item.id == *id && !skip(&item.title))).map(|item| self.pick_of(item))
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
        let seen: Option<Vec<String>> = fs::read_to_string(&file).ok().and_then(|text| serde_json::from_str(&text).ok());
        let names: Vec<&str> = all.iter().map(|item| item.name.as_str()).collect();
        let _ = fs::write(&file, serde_json::to_string(&names).unwrap_or_default());
        let Some(seen) = seen else { return vec![] };
        let stem = |name: &str| name.strip_suffix(".item").or_else(|| name.strip_suffix(".json")).unwrap_or(name).to_string(); // a file turned into a pair is not new
        let seen: Vec<String> = seen.iter().map(|name| stem(name)).collect();
        all.into_iter().filter(|item| !seen.contains(&item.name)).map(|item| item.title).collect()
    }

    /// The lane's "pause here" title from its own marks file only (state/lane-<lane>.json, kind pause-here); "" when none
    pub fn pause_mark(&self) -> String {
        let ship = self.0;
        let state = ship.q.tools.join("state");
        let file = state.join(LaneMark::file_name(&state, Lane::state_of(&ship.lane.env)));
        let marks: Option<Value> = fs::read_to_string(file).ok().and_then(|text| serde_json::from_str(&text).ok());
        marks.as_ref().and_then(|marks| marks["pause-here"].as_str()).unwrap_or("").to_string()
    }
}
