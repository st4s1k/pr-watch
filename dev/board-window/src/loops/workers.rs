use crate::cmds::files::{object, update_record};
use crate::control::worker::standing_tools;
use crate::error::Error;
use crate::reader::items::same_title;
use crate::session::waits::LOOK;
use crate::ship::flight::Flight;
use crate::standing::{Stage, Standing};
use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Claimed {
    Mine,
    Other,
    Unsaved { sleep: bool },
}

pub struct Worker {
    claims: Option<(PathBuf, String)>,
    building: String,
    shipping: Option<(String, JoinHandle<String>)>,
    unsaved_said: bool,
}

impl Worker {
    fn matches_title(held: &str, title: &str) -> bool {
        held.split(" · ")
            .any(|piece| title.split(" · ").any(|mine| same_title(piece, mine)))
    }

    fn lane_of(file: &Path) -> Option<&str> {
        file.file_name()?
            .to_str()?
            .strip_prefix("workers-")?
            .strip_suffix(".json")
    }

    fn tools_flight_item(path: &Path) -> Option<String> {
        let s = Standing::read(path)?;
        let item = s.item.trim();
        (!item.is_empty() && s.stage != Stage::Idle && s.stop.is_none()).then(|| item.to_string())
    }

    fn tools_flight_worker(name: &str) -> Option<u32> {
        if name == "standing-tools.json" {
            return Some(1);
        }
        let digits = name.strip_prefix("standing-tools")?.strip_suffix(".json")?;
        digits
            .parse::<u32>()
            .ok()
            .filter(|n| *n >= 2 && digits.bytes().all(|b| b.is_ascii_digit()))
    }

    fn shipping_titles(state: &Path, lane: &str) -> Vec<String> {
        let folder = crate::snapshot::Snapshot::folder(lane);
        let path = state.join(format!("shipping-{folder}.json"));
        let Ok(text) = fs::read_to_string(path) else {
            return Vec::new();
        };
        let Ok(flight) = serde_json::from_str::<Flight>(&text) else {
            return Vec::new();
        };
        let mut titles = flight.titles;
        if let Some(behind) = flight.behind {
            titles.extend(behind.titles);
        }
        titles
    }

    fn worker_has_flight(file: &Path, n: u32, list: &Value) -> bool {
        let (Some(state), Some(lane)) = (file.parent(), Self::lane_of(file)) else {
            return false;
        };
        if lane == "tools" {
            return Self::tools_flight_item(&state.join(standing_tools(n))).is_some();
        }
        let titles = Self::shipping_titles(state, lane);
        list.as_array().is_some_and(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .any(|held| titles.iter().any(|t| Self::matches_title(held, t)))
        })
    }

    fn in_other_flight(file: &Path, record: &Map<String, Value>, me: &str, title: &str) -> bool {
        let (Some(state), Some(lane)) = (file.parent(), Self::lane_of(file)) else {
            return false;
        };
        if lane == "tools" {
            return fs::read_dir(state)
                .into_iter()
                .flatten()
                .flatten()
                .any(|entry| {
                    let other = entry
                        .file_name()
                        .to_str()
                        .and_then(Self::tools_flight_worker)
                        .is_some_and(|n| n.to_string() != me);
                    other
                        && Self::tools_flight_item(&entry.path())
                            .is_some_and(|item| Self::matches_title(&item, title))
                });
        }
        let mine = record
            .get(me)
            .and_then(Value::as_array)
            .is_some_and(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .any(|held| Self::matches_title(held, title))
            });
        !mine
            && Self::shipping_titles(state, lane)
                .iter()
                .any(|t| Self::matches_title(t, title))
    }

    pub fn taken_by(record: &Map<String, Value>, me: &str, title: &str) -> bool {
        let held_by_other = |held: &Value| {
            held.as_str()
                .is_some_and(|held| Self::matches_title(held, title))
        };
        record.iter().any(|(who, list)| {
            who != me
                && list
                    .as_array()
                    .is_some_and(|list| list.iter().any(held_by_other))
        })
    }

    pub fn new(claims: Option<(PathBuf, String)>, count: u32) -> Worker {
        let worker = Worker {
            claims,
            building: String::new(),
            shipping: None,
            unsaved_said: false,
        };
        if let Some((file, _)) = &worker.claims {
            let _ = update_record(file, |record| {
                record.retain(|who, list| {
                    who.parse::<u32>().map_or(true, |n| {
                        n <= count || Self::worker_has_flight(file, n, list)
                    })
                });
            });
        }
        worker.note();
        worker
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
                drop(record.insert(me.clone(), json!(self.held(&self.building))));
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
        let theirs = |(file, me): &(PathBuf, String)| {
            let record = object(file);
            Self::taken_by(&record, me, title) || Self::in_other_flight(file, &record, me, title)
        };
        self.claims.as_ref().is_some_and(theirs)
    }

    pub fn claim(&mut self, item: &str) -> Result<bool, Error> {
        self.ship_title();
        let mut ok = true;
        let mut failed = None;
        if let Some((file, me)) = &self.claims {
            let saved = update_record(file, |record| {
                ok = !Self::taken_by(record, me, item)
                    && !Self::in_other_flight(file, record, me, item);
                if ok {
                    record.insert(me.clone(), json!(self.held(item)));
                }
            });
            if let Err(why) = saved {
                failed = Some(why);
            }
        }
        if item.is_empty() {
            self.building.clear();
        }
        if let Some(why) = failed {
            return Err(why);
        }
        if ok {
            self.building = item.to_string();
        }
        Ok(ok)
    }

    pub fn try_claim(&mut self, item: &str, say: impl FnOnce(&str)) -> Claimed {
        match self.claim(item) {
            Ok(true) => {
                self.unsaved_said = false;
                Claimed::Mine
            }
            Ok(false) => Claimed::Other,
            Err(why) => {
                if !self.unsaved_said {
                    self.unsaved_said = true;
                    let line = if item.is_empty() {
                        format!("the claim release could not be saved ({why})")
                    } else {
                        format!(
                            "the claim on \"{item}\" could not be saved ({why}): looked at again every {LOOK} s"
                        )
                    };
                    say(&line);
                }
                Claimed::Unsaved {
                    sleep: !item.is_empty(),
                }
            }
        }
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
