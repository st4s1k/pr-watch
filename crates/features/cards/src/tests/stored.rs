use std::sync::atomic::{AtomicU32, Ordering};

use prw_core::table::Who;
use prw_pr::engine::PrivateHead;
use prw_pr::item::ItemEvent;
use prw_pr::items::{PrItem, DETAIL};
use prw_pr::picture::{Picture, Review};
use prw_pr::pr::Pr;
use prw_pr::refusal::Refusal;
use prw_pr::request::PullRequest;
use serde_json::{json, Value};

use crate::seeded::Seeded;

pub(crate) const KEY: &str = "orders#7";

pub(crate) fn ready() -> Picture {
    let review = |by: &str, state: &str, mine: bool| Review {
        by: by.into(),
        state: state.into(),
        head: "a000167".parse().ok(),
        mine,
        by_a_person: !mine,
        url: String::new(),
        at: String::new(),
        lock: None,
    };
    let mut pic = Picture {
        mine: true,
        head: "a000167".parse().ok(),
        base: "main".into(),
        main: "main".into(),
        reviews: vec![
            review("me", "COMMENTED", true),
            review("ann", "APPROVED", false),
        ],
        ..Picture::default()
    };
    pic.merge_facts.review_decision = "APPROVED".into();
    pic
}

static RUNS: AtomicU32 = AtomicU32::new(0);

pub(crate) struct Stored {
    seeded: Seeded,
    now: i64,
}

impl Stored {
    pub(crate) fn new() -> Self {
        let run = RUNS.fetch_add(1, Ordering::Relaxed);
        let seeded = Seeded::watching_repos(&format!("prw-cards-stored-{run}"), &["orders"]);
        Self {
            seeded,
            now: Seeded::now(),
        }
    }

    pub(crate) fn own_pr(&mut self, path: &[Pr], pic: Picture) -> &mut Self {
        let pic = Picture {
            key: KEY.into(),
            mine: true,
            ..pic
        };
        let steps: Vec<(Pr, Who)> = path.iter().map(|&to| (to, Who::App)).collect();
        PrivateHead::set(&self.seeded.conn, KEY, pic.head_str()).unwrap();
        self.seeded.entered(&pic, self.now, &steps);
        self
    }

    pub(crate) fn refused(&mut self, why: &str, head: &str) -> &mut Self {
        for _ in 0..2 {
            Refusal::count(&mut self.seeded.conn, KEY, head, why).unwrap();
        }
        self
    }

    pub(crate) fn item(
        &mut self,
        kind: &str,
        id: &str,
        then: &[ItemEvent],
        said: &str,
    ) -> &mut Self {
        let mut ctx = self.seeded.ctx(self.now);
        let job = PullRequest::load(&ctx, KEY).unwrap().into_kept().job;
        PrItem::of(KEY, id)
            .of_kind(Some(kind))
            .advance(&mut ctx, ItemEvent::Found, Who::App, &job)
            .unwrap();
        for event in then {
            PrItem::of(KEY, id)
                .advance(&mut ctx, *event, Who::You, "")
                .unwrap();
        }
        if !said.is_empty() {
            PrItem::of(KEY, id).set_said(ctx.conn, said).unwrap();
        }
        self
    }

    pub(crate) fn ride(&mut self, id: &str, finding: &str) -> &mut Self {
        self.seeded
            .keep()
            .note_put(
                DETAIL,
                &format!("{KEY}/{id}"),
                &json!({"finding": finding}).to_string(),
            )
            .unwrap();
        self
    }

    pub(crate) fn shown(&self) -> Value {
        self.seeded.status_json(self.now, None)["myPrs"][0].clone()
    }

    pub(crate) fn own_card(&self) -> crate::owncard::OwnCard {
        self.seeded.status_state(self.now, None).my_prs.remove(0)
    }
}
