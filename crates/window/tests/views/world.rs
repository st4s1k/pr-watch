use super::view::Fill;
use crate::long::Long;
use serde::de::DeserializeOwned;

pub const ROWS: usize = 60;

#[derive(Clone, Copy)]
pub struct World {
    json: &'static str,
    emptied: &'static [&'static str],
    grown: &'static [&'static str],
    told_apart: Option<Apart>,
}

#[derive(Clone, Copy)]
enum Apart {
    Named {
        list: &'static str,
        field: &'static str,
    },
    Numbered {
        list: &'static str,
    },
}

impl World {
    pub const fn fixed(json: &'static str) -> World {
        World::of(json, &[])
    }

    pub const fn of(json: &'static str, lists: &'static [&'static str]) -> World {
        World {
            json,
            emptied: lists,
            grown: lists,
            told_apart: None,
        }
    }

    pub const fn growing(self, grown: &'static [&'static str]) -> World {
        World { grown, ..self }
    }

    pub const fn named_apart(self, list: &'static str, field: &'static str) -> World {
        World {
            told_apart: Some(Apart::Named { list, field }),
            ..self
        }
    }

    pub const fn numbered(self, list: &'static str) -> World {
        World {
            told_apart: Some(Apart::Numbered { list }),
            ..self
        }
    }

    pub fn filled(&self, fill: Fill) -> &'static str {
        match fill {
            Fill::Full => self.json,
            Fill::Empty => Self::sized(self.json, self.emptied, 0),
            Fill::Long => {
                let grown = Self::sized(self.json, self.grown, ROWS);
                Long::worded(match self.told_apart {
                    Some(Apart::Named { list, field }) => Long::unique(grown, list, field),
                    Some(Apart::Numbered { list }) => Long::numbered(grown, list),
                    None => grown,
                })
            }
        }
    }

    pub fn read<T: DeserializeOwned>(&self, fill: Fill) -> T {
        serde_json::from_str(self.filled(fill)).expect("a world the window can read")
    }

    fn sized(json: &str, lists: &[&str], rows: usize) -> &'static str {
        let sizes: Vec<(&str, usize)> = lists.iter().map(|list| (*list, rows)).collect();
        Long::world(json, &sizes)
    }
}
