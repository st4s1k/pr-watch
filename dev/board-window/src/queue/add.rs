// A new item put in the queue folder (the twin of queuedir.mjs's add, and of the place queue-add counts): the pair written as the
// runner will read it, and the place the queue rule gives it. Committing and pushing is `Queue::save`, called by cmds/queueadd.rs.
use super::pair::{pairs_in, write_pair};
use super::text::from_text;
use super::Queue;
use crate::Error;
use crate::reader::items::lanes;
use crate::reader::order::Order;
use crate::reader::Kept;

impl Queue {
    /// `text` (the old "**title** *(S · kind)*" text) as a new pair in the lane's queue, or in later/ when it is Placed last; the id
    /// it got (`name`, or `name-2`, `-3` ... when taken), or why not (nothing written)
    pub fn add(&self, lane: &str, name: &str, text: &str) -> Result<String, Error> {
        let id = self.fresh_id(name);
        let got = from_text(&id, lane, text, &self.titles_of(lane))?;
        if let Some(fault) = self.part_fault_of(&got.item.needs) {
            return Err(Error::Refused(format!("{id}: {fault}")));
        }
        write_pair(&self.root, if got.later { "later" } else { "queued" }, &got.item, &got.md)?;
        Ok(id)
    }

    /// Where `text` would stand among the lane's items as the runner reads them (the lane's saved turn): its place (1 for the top) and
    /// the titles of the other items in order. A text that makes no item, or one placed last, stands last
    pub fn place(&self, lane: &str, text: &str) -> (usize, Vec<String>) {
        let mut items = pairs_in(&self.root, lane);
        let count = items.len();
        let made = from_text("new-item", lane, text, &self.titles_of(lane)).ok();
        let last = made.as_ref().is_none_or(|m| m.later);
        if let Some(made) = made {
            items.push(made.item);
        }
        let ids = lanes().find(|(folder, _)| *folder == lane).unwrap_or((lane, lane));
        let now = jiff::Timestamp::now();
        let turn = Order::saved_turn(&mut Kept::default(), &self.tools.join("state"), ids.0, ids.1);
        let ordered = Order { items: &items, turn, now }.picks();
        let titles = ordered.iter().filter(|i| **i < count).map(|i| items[*i].title.clone()).collect::<Vec<_>>();
        let spot = if last { count + 1 } else { ordered.iter().position(|i| *i == count).map_or(count + 1, |p| p + 1) };
        (spot, titles)
    }
}
