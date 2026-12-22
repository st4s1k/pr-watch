use prw_answers::instructions::Instructions;

pub trait Draft: Clone + PartialEq {
    type Key: PartialEq;

    fn key(&self) -> Self::Key;

    fn is_new(&self) -> bool;

    fn is_removed(&self, listed: &Instructions) -> bool;
}

struct Opened<D> {
    draft: D,
    saved: Option<D>,
    on_its_way: bool,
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

    pub fn sent(&self) -> Option<&D> {
        self.sent.as_ref()
    }

    pub fn unsaved(&self, key: &D::Key) -> Option<&D> {
        self.unsaved
            .iter()
            .map(|left| &left.draft)
            .find(|draft| draft.key() == *key)
    }

    fn is_unsaved(&self, left: &Opened<D>) -> bool {
        let kept = if left.on_its_way {
            &self.sent
        } else {
            &left.saved
        };
        kept.as_ref() != Some(&left.draft)
    }

    pub fn open(&mut self, fresh: D) {
        if let Some(left) = self.open.take() {
            if self.is_unsaved(&left) {
                self.unsaved.push(left);
            }
        }
        let key = fresh.key();
        let waiting = self
            .unsaved
            .iter()
            .position(|left| left.draft.key() == key)
            .map(|at| self.unsaved.remove(at));
        let on_its_way = self
            .sent
            .as_ref()
            .filter(|sent| !sent.is_new() && sent.key() == key);
        self.open = Some(match (waiting, on_its_way) {
            (Some(waiting), _) => waiting,
            (None, Some(sent)) => Opened {
                draft: sent.clone(),
                saved: None,
                on_its_way: true,
            },
            (None, None) => Opened {
                draft: fresh.clone(),
                saved: Some(fresh),
                on_its_way: false,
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
        if let Some(open) = &mut self.open {
            open.on_its_way = open.draft.key() == draft.key();
        }
        self.sent = Some(draft);
    }

    fn on_its_way(&mut self) -> impl Iterator<Item = &mut Opened<D>> {
        self.open
            .iter_mut()
            .chain(&mut self.unsaved)
            .filter(|kept| kept.on_its_way)
    }

    pub fn accepted(&mut self, list: impl Fn(&mut D)) {
        let Some(mut sent) = self.sent.take() else {
            return;
        };
        self.open
            .take_if(|open| open.on_its_way && open.draft == sent);
        list(&mut sent);
        for typed_since in self.on_its_way() {
            list(&mut typed_since.draft);
            typed_since.saved = Some(sent.clone());
            typed_since.on_its_way = false;
        }
    }

    pub fn refused(&mut self, listed: Option<&Instructions>) {
        let Some(sent) = self.sent.take() else {
            return;
        };
        let mut is_kept = false;
        for kept in self.on_its_way() {
            kept.on_its_way = false;
            is_kept = true;
        }
        if is_kept || listed.is_some_and(|listed| sent.is_removed(listed)) {
            return;
        }
        let refused = Opened {
            draft: sent,
            saved: None,
            on_its_way: false,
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
