use crate::reading::Reading;
use std::borrow::Borrow;
use std::collections::BTreeMap;
use std::sync::mpsc::Receiver;

pub struct SaveLanded<K> {
    pub key: K,
    pub value: String,
    pub result: Result<String, String>,
    pub has_next: bool,
}

struct InFlight<K> {
    key: K,
    value: String,
    rx: Receiver<Result<String, String>>,
}

pub struct SaveQueue<K> {
    saving: Vec<InFlight<K>>,
    next: BTreeMap<K, String>,
}

impl<K> Default for SaveQueue<K> {
    fn default() -> Self {
        Self {
            saving: Vec::new(),
            next: BTreeMap::new(),
        }
    }
}

impl<K: Ord + Clone> SaveQueue<K> {
    pub fn is_empty(&self) -> bool {
        self.saving.is_empty() && self.next.is_empty()
    }

    pub fn is_saving<Q>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: Ord + ?Sized,
    {
        self.saving.iter().any(|item| item.key.borrow() == key) || self.next.contains_key(key)
    }

    pub fn send(
        &mut self,
        key: K,
        value: String,
        start: impl FnOnce(&K, String) -> Receiver<Result<String, String>>,
    ) {
        if self.saving.iter().any(|item| item.key == key) {
            self.next.insert(key, value);
            return;
        }
        let rx = start(&key, value.clone());
        self.saving.push(InFlight { key, value, rx });
    }

    pub fn poll(
        &mut self,
        mut start: impl FnMut(&K, String) -> Receiver<Result<String, String>>,
    ) -> Vec<SaveLanded<K>> {
        let mut landed = Vec::new();
        for item in std::mem::take(&mut self.saving) {
            let Some(result) = Reading::recv(&item.rx, "Saving") else {
                self.saving.push(item);
                continue;
            };
            let has_next = if let Some(next_value) = self.next.remove(&item.key) {
                let rx = start(&item.key, next_value.clone());
                self.saving.push(InFlight {
                    key: item.key.clone(),
                    value: next_value,
                    rx,
                });
                true
            } else {
                false
            };
            landed.push(SaveLanded {
                key: item.key,
                value: item.value,
                result,
                has_next,
            });
        }
        landed
    }
}
