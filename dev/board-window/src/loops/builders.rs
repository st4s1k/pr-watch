use crate::cmds::files::{object, update_record};
use crate::reader::items::same_title;
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::thread::JoinHandle;

pub struct Builder {
    claims: Option<(PathBuf, String)>,
    building: String,
    shipping: Option<(String, JoinHandle<String>)>,
}

impl Builder {
    pub fn taken_by(record: &Map<String, Value>, me: &str, title: &str) -> bool {
        let held_by_other = |held: &Value| {
            held.as_str().is_some_and(|held| {
                held.split(" · ")
                    .any(|piece| title.split(" · ").any(|mine| same_title(piece, mine)))
            })
        };
        record.iter().any(|(who, list)| {
            who != me
                && list
                    .as_array()
                    .is_some_and(|list| list.iter().any(held_by_other))
        })
    }

    pub fn new(claims: Option<(PathBuf, String)>, count: u32) -> Builder {
        let builder = Builder {
            claims,
            building: String::new(),
            shipping: None,
        };
        if let Some((file, _)) = &builder.claims {
            let _ = update_record(file, |record| {
                record.retain(|who, _| who.parse::<u32>().map_or(true, |n| n <= count))
            });
        }
        builder.note();
        builder
    }

    fn held<'a>(&'a self, building: &'a str) -> Vec<&'a str> {
        let shipping = self
            .shipping
            .as_ref()
            .map_or("", |(title, _)| title.as_str());
        let mut held: Vec<&str> = [building, shipping]
            .into_iter()
            .filter(|title| !title.is_empty())
            .collect();
        held.dedup();
        held
    }

    fn note(&self) {
        if let Some((file, me)) = &self.claims {
            let _ = update_record(file, |record| {
                drop(record.insert(me.to_string(), json!(self.held(&self.building))))
            });
        }
    }

    pub fn leave(&self) {
        if let Some((file, me)) = &self.claims {
            let _ = update_record(file, |record| drop(record.remove(me.as_str())));
        }
    }

    pub fn ship_title(&mut self) -> String {
        if self
            .shipping
            .as_ref()
            .is_some_and(|(title, ship)| !title.is_empty() && ship.is_finished())
        {
            self.shipping
                .iter_mut()
                .for_each(|(title, _)| title.clear());
            self.note();
        }
        self.shipping
            .as_ref()
            .map_or(String::new(), |(title, _)| title.clone())
    }

    pub fn taken_by_other(&self, title: &str) -> bool {
        let theirs = |(file, me): &(PathBuf, String)| Self::taken_by(&object(file), me, title);
        self.claims.as_ref().is_some_and(theirs)
    }

    pub fn claim(&mut self, item: &str) -> bool {
        self.ship_title();
        let mut ok = true;
        if let Some((file, me)) = &self.claims {
            let _ = update_record(file, |record| {
                ok = !Self::taken_by(record, me, item);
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

    pub fn ship(&mut self, title: String, ship: JoinHandle<String>) {
        self.shipping = Some((title, ship));
        self.note();
    }

    pub fn shipped(&mut self) -> String {
        let answer = self
            .shipping
            .take()
            .and_then(|(_, ship)| ship.join().ok())
            .unwrap_or_default();
        self.note();
        answer
    }
}

#[cfg(test)]
#[path = "tests/builders.rs"]
mod tests;
