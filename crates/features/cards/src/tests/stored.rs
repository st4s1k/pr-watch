use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use prw_core::table::Who;
use prw_pr::engine::{Ctx, PrivateHead, PR};
use prw_pr::event::PrEvent;
use prw_pr::item::ItemEvent;
use prw_pr::items::{PrItem, DETAIL};
use prw_pr::picture::{Picture, Review};
use prw_pr::pr::Pr;
use prw_pr::refusal::Refusal;
use prw_pr::request::PullRequest;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::{self, Db};
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::status::Status;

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
    dir: PathBuf,
    state_dir: StateDir,
    conn: Db,
    reg: Registry,
    now: i64,
}

impl Stored {
    pub(crate) fn new() -> Self {
        let run = RUNS.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("prw-cards-stored-{}-{run}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let state_dir = StateDir::new(&dir);
        std::fs::write(
            state_dir.config(),
            json!({"repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
        )
        .unwrap();
        let conn = store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        prw_pr::register(&mut reg);
        let now = clock::parse("2026-12-06T12:00:00Z").unwrap();
        Self {
            dir,
            state_dir,
            conn,
            reg,
            now,
        }
    }

    fn ctx(&mut self) -> Ctx<'_> {
        Ctx {
            conn: &mut self.conn,
            state_dir: &self.state_dir,
            reg: &self.reg,
            now: self.now,
            settings: prw_core::config::Settings::of(&self.state_dir),
            auto_work: prw_store::check::AutoWork::default(),
            auto_branch: prw_store::check::AutoBranch::default(),
            pictures: prw_pr::pictureshelf::PictureShelf::new(),
        }
    }

    pub(crate) fn own_pr(&mut self, path: &[Pr], pic: Picture) -> &mut Self {
        let pic = Picture {
            key: KEY.into(),
            mine: true,
            ..pic
        };
        keep::Keep::on(&self.conn)
            .put_picture(PR, KEY, self.now, &serde_json::to_string(&pic).unwrap())
            .unwrap();
        PrivateHead::set(&self.conn, KEY, pic.head_str()).unwrap();
        let mut ctx = self.ctx();
        PullRequest::first_seen(&mut ctx, KEY, PrEvent::SeenDraft, Pr::Draft).unwrap();
        for to in path {
            let pr = PullRequest::load(&ctx, KEY).unwrap();
            pr.enter(&mut ctx, *to, Who::App, "test").unwrap();
        }
        self
    }

    pub(crate) fn refused(&mut self, why: &str, head: &str) -> &mut Self {
        for _ in 0..2 {
            Refusal::count(&mut self.conn, KEY, head, why).unwrap();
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
        let mut ctx = self.ctx();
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
        keep::Keep::on(&self.conn)
            .note_put(
                DETAIL,
                &format!("{KEY}/{id}"),
                &json!({"finding": finding}).to_string(),
            )
            .unwrap();
        self
    }

    pub(crate) fn shown(&self) -> Value {
        let out = Status::of(&self.state_dir, &self.conn, &self.reg)
            .json(self.now, None, &|_| Vec::new())
            .unwrap();
        out["myPrs"][0].clone()
    }
}

impl Drop for Stored {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
