// Which item each builder of a lane holds (it was runner/ts/builders.ts's takenBy and buildworld.mjs's claims; the Refactor
// lane builds two at once: the maintainer, 2026-11-03: "go with A"). state/builders-refactor.json holds each builder's titles,
// its build and its ship, written only under the record's lock: at a builder's start, at a claim, at a ship's start, and when a
// look finds the ship ended. Other lanes have one builder: they write nothing and claim all.
use crate::cmds::files::{object, update_record};
use crate::reader::items::same_title;
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::thread::JoinHandle;

/// One builder of a lane: the item it claimed last, the ship in flight (its item's title, "" once it ended) and, for the
/// Refactor lane, the claims file with its name in it
pub struct Builder {
    claims: Option<(PathBuf, &'static str)>,
    building: String,
    shipping: Option<(String, JoinHandle<String>)>,
}

/// The other builder holds `title`: its list in `record` ({"1": [titles], "2": [titles]}) has it; a pair or a part ("A · B")
/// counts by each of its pieces
pub fn taken_by(record: &Map<String, Value>, me: &str, title: &str) -> bool {
    let held_by_other = |held: &Value| held.as_str().is_some_and(|held| held.split(" · ").any(|piece| title.split(" · ").any(|mine| same_title(piece, mine))));
    record.iter().any(|(who, list)| who != me && list.as_array().is_some_and(|list| list.iter().any(held_by_other)))
}

impl Builder {
    /// A builder that holds nothing; `claims`: the Refactor lane's file and this builder's name in it. A start clears its
    /// earlier claim
    pub fn new(claims: Option<(PathBuf, &'static str)>) -> Builder {
        let builder = Builder { claims, building: String::new(), shipping: None };
        builder.note();
        builder
    }

    /// The titles a builder of `building` holds: that one, then its ship's
    fn held<'a>(&'a self, building: &'a str) -> Vec<&'a str> {
        let shipping = self.shipping.as_ref().map_or("", |(title, _)| title.as_str());
        let mut held: Vec<&str> = [building, shipping].into_iter().filter(|title| !title.is_empty()).collect();
        held.dedup();
        held
    }

    /// What it holds, written for the other builder
    fn note(&self) {
        if let Some((file, me)) = &self.claims {
            let _ = update_record(file, |record| drop(record.insert(me.to_string(), json!(self.held(&self.building))))); // not written: the next look writes it
        }
    }

    /// The title being shipped, "" when no ship runs. A ship that ended hides its item from no pick any more
    pub fn ship_title(&mut self) -> String {
        if self.shipping.as_ref().is_some_and(|(title, ship)| !title.is_empty() && ship.is_finished()) {
            self.shipping.iter_mut().for_each(|(title, _)| title.clear());
            self.note();
        }
        self.shipping.as_ref().map_or(String::new(), |(title, _)| title.clone())
    }

    /// No pick takes `title`: it is being shipped (`shipping`), or the other builder has it
    pub fn taken(&self, shipping: &str, title: &str) -> bool {
        let theirs = |(file, me): &(PathBuf, &str)| taken_by(&object(file), me, title);
        (!shipping.is_empty() && same_title(shipping, title)) || self.claims.as_ref().is_some_and(theirs)
    }

    /// `item` taken to build, unless the other builder holds it: whether it was taken
    pub fn claim(&mut self, item: &str) -> bool {
        self.ship_title();
        let mut ok = true;
        if let Some((file, me)) = &self.claims {
            let _ = update_record(file, |record| {
                ok = !taken_by(record, me, item);
                if ok {
                    record.insert(me.to_string(), json!(self.held(item)));
                }
            });
        }
        if ok {
            self.building = item.to_string();
        }
        ok
    }

    /// A ship of the item `title` started
    pub fn ship(&mut self, title: String, ship: JoinHandle<String>) {
        self.shipping = Some((title, ship));
        self.note();
    }

    /// That ship waited for: its answer, "" when it gave none
    pub fn shipped(&mut self) -> String {
        let answer = self.shipping.take().and_then(|(_, ship)| ship.join().ok()).unwrap_or_default();
        self.note();
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::taken_by;
    use serde_json::json;

    #[test]
    fn the_other_builder_holds_an_item_by_any_of_its_pieces() {
        let record = json!({"1": ["First one.", "A pair · Its part"], "2": ["Second one"]});
        let record = record.as_object().unwrap();
        assert!(taken_by(record, "2", "First one") && !taken_by(record, "1", "First one."));
        assert!(taken_by(record, "2", "Its part.") && taken_by(record, "1", "Second one. · Other"));
        assert!(!taken_by(record, "2", "Third one.") && !taken_by(json!({"1": "no list"}).as_object().unwrap(), "2", "no list"));
    }
}
