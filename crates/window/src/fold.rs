use std::borrow::Borrow;
use std::cmp::Ordering;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
pub struct Fold<'a>([&'a str; 4]);

impl<'a> Fold<'a> {
    pub fn of(pieces: [&'a str; 4]) -> Self {
        Fold(pieces)
    }

    pub fn joined(&self) -> String {
        self.0.concat()
    }

    pub fn find(&self, kept: &BTreeMap<String, bool>) -> Option<bool> {
        let key: &dyn Pieces = self;
        kept.get(key).copied()
    }
}

trait Pieces {
    fn pieces(&self) -> [&str; 4];
}

impl Pieces for String {
    fn pieces(&self) -> [&str; 4] {
        [self, "", "", ""]
    }
}

impl Pieces for Fold<'_> {
    fn pieces(&self) -> [&str; 4] {
        self.0
    }
}

impl<'a> Borrow<dyn Pieces + 'a> for String {
    fn borrow(&self) -> &(dyn Pieces + 'a) {
        self
    }
}

impl dyn Pieces + '_ {
    fn bytes(&self) -> impl Iterator<Item = u8> + '_ {
        self.pieces().into_iter().flat_map(str::bytes)
    }
}

impl Ord for dyn Pieces + '_ {
    fn cmp(&self, other: &Self) -> Ordering {
        self.bytes().cmp(other.bytes())
    }
}

impl PartialOrd for dyn Pieces + '_ {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for dyn Pieces + '_ {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for dyn Pieces + '_ {}
