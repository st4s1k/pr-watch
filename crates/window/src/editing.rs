use prw_answers::instructions::Instructions;

pub trait Draft: Clone + PartialEq {
    type Key: PartialEq;

    fn key(&self) -> Self::Key;

    fn is_removed(&self, listed: &Instructions) -> bool;
}

struct Opened<D> {
    draft: D,
    saved: Option<D>,
}

impl<D: Draft> Opened<D> {
    fn is_typed(&self) -> bool {
        self.saved.as_ref() != Some(&self.draft)
    }
}

#[derive(Default)]
pub struct Editing<D> {
    open: Option<Opened<D>>,
    sent: Option<D>,
    unsaved: Vec<Opened<D>>,
}

impl<D: Draft> Editing<D> {
    pub fn draft(&self) -> Option<&D> {
        self.open.as_ref().map(|open| &open.draft)
    }

    pub fn unsaved(&self, key: &D::Key) -> Option<&D> {
        self.unsaved
            .iter()
            .map(|left| &left.draft)
            .find(|draft| draft.key() == *key)
    }

    pub fn open(&mut self, fresh: D) {
        if let Some(left) = self.open.take() {
            if left.is_typed() && self.sent.as_ref() != Some(&left.draft) {
                self.unsaved.push(left);
            }
        }
        let key = fresh.key();
        let waiting = self
            .unsaved
            .iter()
            .position(|left| left.draft.key() == key)
            .map(|at| self.unsaved.remove(at));
        let on_its_way = self.sent.as_ref().filter(|sent| sent.key() == key);
        self.open = Some(match (waiting, on_its_way) {
            (Some(waiting), _) => waiting,
            (None, Some(sent)) => Opened {
                draft: sent.clone(),
                saved: None,
            },
            (None, None) => Opened {
                draft: fresh.clone(),
                saved: Some(fresh),
            },
        });
    }

    pub fn type_in(&mut self, draft: D) {
        if let Some(open) = &mut self.open {
            open.draft = draft;
        }
    }

    pub fn close(&mut self) {
        self.open = None;
    }

    pub fn send(&mut self, draft: D) {
        self.sent = Some(draft);
    }

    pub fn accepted(&mut self) {
        let Some(sent) = self.sent.take() else {
            return;
        };
        self.open.take_if(|open| open.draft == sent);
        for typed_since in self.open.iter_mut().chain(&mut self.unsaved) {
            if typed_since.draft.key() == sent.key() {
                typed_since.saved = Some(sent.clone());
            }
        }
    }

    pub fn refused(&mut self, listed: Option<&Instructions>) {
        let Some(sent) = self.sent.take() else {
            return;
        };
        let key = sent.key();
        let typed_since =
            self.unsaved(&key).is_some() || self.draft().is_some_and(|draft| draft.key() == key);
        if typed_since || listed.is_some_and(|listed| sent.is_removed(listed)) {
            return;
        }
        let refused = Opened {
            draft: sent,
            saved: None,
        };
        if self.open.is_none() {
            self.open = Some(refused);
        } else {
            self.unsaved.push(refused);
        }
    }

    pub fn removed(&mut self, key: &D::Key) {
        self.open.take_if(|open| open.draft.key() == *key);
        self.unsaved.retain(|left| left.draft.key() != *key);
    }

    pub fn drop_removed(&mut self, listed: &Instructions) {
        self.unsaved.retain(|left| !left.draft.is_removed(listed));
    }
}
