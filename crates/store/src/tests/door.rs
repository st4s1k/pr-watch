use super::*;

fn history(steps: &[(&str, &str, i64)]) -> (Db, Kept) {
    let conn = rusqlite::Connection::open_in_memory().expect("memory db");
    conn.execute(
            "CREATE TABLE moves (id INTEGER PRIMARY KEY, tbl TEXT, key TEXT, frm TEXT, \"to\" TEXT, at INTEGER,
             version INTEGER, refused INTEGER)",
            [],
        )
        .expect("moves");
    for (n, (from, to, at)) in steps.iter().enumerate() {
        conn.execute(
                "INSERT INTO moves (tbl, key, frm, \"to\", at, version, refused) VALUES ('pr', 'r#1', ?1, ?2, ?3, ?4, 0)",
                params![from, to, at, i64::try_from(n).unwrap_or(i64::MAX) + 1],
            )
            .expect("move");
    }
    let (_, last, at) = steps[steps.len() - 1];
    let kept = Kept {
        state: last.into(),
        version: i64::try_from(steps.len()).unwrap_or(i64::MAX),
        since: at,
        job: String::new(),
        parked: false,
        why: String::new(),
    };
    (Db::from(conn), kept)
}

#[test]
fn a_trip_through_behind_main_keeps_the_first_entry() {
    let (conn, kept) = history(&[
        ("approved", "fixing", 100),
        ("fixing", "behind_main", 460),
        ("behind_main", "fixing", 477),
    ]);
    assert_eq!(
        kept.held_since(&conn, "pr", "r#1", "behind_main").unwrap(),
        100
    );
}

#[test]
fn a_trip_through_another_state_starts_again() {
    let (conn, kept) = history(&[
        ("approved", "fixing", 100),
        ("fixing", "waiting", 460),
        ("waiting", "fixing", 477),
    ]);
    assert_eq!(
        kept.held_since(&conn, "pr", "r#1", "behind_main").unwrap(),
        477
    );
}

fn step_row(moves: &[(&str, &str, &str, &str, bool)], parked: bool, why: &str) -> Db {
    let conn = rusqlite::Connection::open_in_memory().expect("memory db");
    conn.execute_batch(
            "CREATE TABLE states (tbl TEXT, key TEXT, state TEXT, version INTEGER, why TEXT, parked INTEGER,
             parked_at INTEGER, PRIMARY KEY (tbl, key));
             CREATE TABLE moves (id INTEGER PRIMARY KEY, tbl TEXT, key TEXT, event TEXT, frm TEXT, \"to\" TEXT,
             why TEXT, refused INTEGER)",
        )
        .expect("tables");
    for (event, from, to, why, refused) in moves {
        conn.execute(
                "INSERT INTO moves (tbl, key, event, frm, \"to\", why, refused) VALUES ('step', 'SHOP-12', ?1, ?2, ?3, ?4, ?5)",
                params![event, from, to, why, refused],
            )
            .expect("move");
    }
    conn.execute(
        "INSERT INTO states VALUES ('step', 'SHOP-12', 'done', 8, ?1, ?2, ?3)",
        params![why, parked, if parked { 500 } else { 0 }],
    )
    .expect("state");
    Db::from(conn)
}

fn park_and_why(conn: &Db) -> (bool, String) {
    conn.rx()
        .query_row(
            "SELECT parked + parked_at, why FROM states WHERE key = 'SHOP-12'",
            [],
            |row| Ok((row.get::<_, i64>(0)? != 0, row.get(1)?)),
        )
        .expect("row")
}

const REFUSAL: &str = "SHOP-12 is Done: claimed by you is not a next step from there";
const DELIVERED: (&str, &str, &str, &str, bool) = (
    "delivered",
    "finishing",
    "done",
    "its session reports done",
    false,
);

const CLAIMED: Refused = Refused {
    tbl: "step",
    event: "claimed",
};

#[test]
fn a_row_parked_by_a_refused_claim_loses_the_park_and_takes_back_its_last_why() {
    let mut conn = step_row(
        &[DELIVERED, ("claimed", "done", "", REFUSAL, true)],
        true,
        REFUSAL,
    );
    assert_eq!(CLAIMED.unpark(&mut conn).unwrap(), 1);
    assert_eq!(
        park_and_why(&conn),
        (false, "its session reports done".into())
    );
    assert_eq!(CLAIMED.unpark(&mut conn).unwrap(), 0);
    assert_eq!(
        park_and_why(&conn),
        (false, "its session reports done".into())
    );
}

#[test]
fn a_row_parked_for_another_reason_stays_parked() {
    let mut conn = step_row(
        &[DELIVERED, ("claimed", "done", "", REFUSAL, true)],
        true,
        "its session ended twice",
    );
    assert_eq!(CLAIMED.unpark(&mut conn).unwrap(), 0);
    assert_eq!(
        park_and_why(&conn),
        (true, "its session ended twice".into())
    );
}

#[test]
fn a_row_parked_with_a_line_loses_that_park_alone_and_takes_back_its_last_why() {
    let line = "Fixing for over 70 minutes: parked";
    let mut conn = step_row(&[DELIVERED], true, line);
    assert!(!ParkedLine {
        tbl: "step",
        key: "SHOP-12",
        line: "another line"
    }
    .unpark(&mut conn)
    .unwrap());
    assert_eq!(park_and_why(&conn), (true, line.into()));
    assert!(ParkedLine {
        tbl: "step",
        key: "SHOP-12",
        line
    }
    .unpark(&mut conn)
    .unwrap());
    assert_eq!(
        park_and_why(&conn),
        (false, "its session reports done".into())
    );
    assert!(!ParkedLine {
        tbl: "step",
        key: "SHOP-12",
        line
    }
    .unpark(&mut conn)
    .unwrap());
}

#[test]
fn unparking_a_row_clears_any_park_and_takes_back_its_last_why() {
    let mut conn = step_row(&[DELIVERED], true, "its session ended twice");
    assert!(Kept::unpark(&mut conn, "step", "SHOP-12", "question answered").unwrap());
    assert_eq!(
        park_and_why(&conn),
        (false, "its session reports done".into())
    );
    assert!(!Kept::unpark(&mut conn, "step", "SHOP-12", "question answered").unwrap());
}

const PR_KEY: &str = "orders#121";

struct ReviewedPr {
    conn: Db,
    reg: Registry,
}

impl ReviewedPr {
    fn with_dones(dones: &[(&str, &str, i64, bool)]) -> ReviewedPr {
        let conn = crate::store::open(std::path::Path::new(":memory:")).expect("memory db");
        let mut reg = Registry::default();
        for name in ["pass", "pr"] {
            reg.add(TableDef {
                name,
                states: Vec::new(),
                rows: Vec::new(),
                expects: Vec::new(),
                truth: Vec::new(),
            });
            conn.write(|tx| {
                tx.exec(
                    "INSERT INTO states (tbl, key, state, version, since, \"by\", why)
                     VALUES (?1, ?2, 'open', 1, 100, 'app', 'seen')",
                    params![name, PR_KEY],
                )
            })
            .expect("state");
        }
        for (job, outcome, at, taken) in dones {
            keep::Keep::on(&conn)
                .put_done(PR_KEY, job, outcome, *taken, *at)
                .expect("done");
        }
        ReviewedPr { conn, reg }
    }

    fn waiting(&self, tbl: Option<&str>) -> Vec<(String, String)> {
        KeyState::list(&self.conn, &self.reg, tbl)
            .expect("rows")
            .into_iter()
            .map(|row| (row.tbl, row.waiting))
            .collect()
    }
}

fn says(tbl: &str, waiting: &str) -> (String, String) {
    (tbl.into(), waiting.into())
}

#[test]
fn a_finished_job_that_waits_stands_on_the_prs_row_and_not_on_its_reviews_row() {
    let reviewed = ReviewedPr::with_dones(&[("j1", "pushed", 100, false)]);
    let words = "done pushed of j1 waits for its turn";
    assert_eq!(
        reviewed.waiting(None),
        [says("pass", ""), says("pr", words)]
    );
    assert_eq!(reviewed.waiting(Some("pr")), [says("pr", words)]);
    assert_eq!(reviewed.waiting(Some("pass")), [says("pass", "")]);
}

#[test]
fn finished_jobs_that_wait_stand_on_the_prs_row_by_time_then_by_job() {
    let reviewed = ReviewedPr::with_dones(&[
        ("j1", "pushed", 200, false),
        ("j3", "staged", 100, false),
        ("j2", "failed", 100, false),
    ]);
    assert_eq!(
        reviewed.waiting(None),
        [
            says("pass", ""),
            says(
                "pr",
                "done failed of j2 waits for its turn; done staged of j3 waits for its turn; \
                 done pushed of j1 waits for its turn"
            ),
        ]
    );
}

#[test]
fn a_finished_job_whose_result_is_taken_is_not_shown() {
    let reviewed = ReviewedPr::with_dones(&[("j1", "pushed", 100, true)]);
    assert_eq!(reviewed.waiting(None), [says("pass", ""), says("pr", "")]);
}

const NOW: i64 = 400 * clock::DAY;
const KEEP_DAYS: u32 = 7;
const LONG_AGO: i64 = NOW - 30 * clock::DAY;
const YESTERDAY: i64 = NOW - clock::DAY;

struct Run<'a> {
    id: &'a str,
    kind: &'a str,
    pr: &'a str,
    state: &'a str,
    began: i64,
    last_event: i64,
}

impl<'a> Run<'a> {
    fn review(id: &'a str, state: &'a str, at: i64) -> Run<'a> {
        Run {
            id,
            kind: "review",
            pr: "",
            state,
            began: at,
            last_event: at,
        }
    }

    fn notes(&self) -> [(&'static str, String); 3] {
        [
            ("refs-session", self.id.to_string()),
            ("session-did", format!("{}/000000000100/000000001", self.id)),
            ("watchlog", self.id.to_string()),
        ]
    }
}

struct Pruned {
    conn: Db,
    reg: Registry,
}

impl Pruned {
    fn new() -> Pruned {
        let mut reg = Registry::default();
        reg.add(TableDef {
            name: "pr",
            states: vec![prw_core::table::StateDef::over("merged", "Merged")],
            ..TableDef::default()
        });
        Pruned {
            conn: crate::store::open(std::path::Path::new(":memory:")).unwrap(),
            reg,
        }
    }

    fn row(&self, tbl: &str, key: &str, state: &str, since: i64) {
        self.conn
            .write(|tx| {
                tx.exec(
                    "INSERT INTO states (tbl, key, state, version, since, \"by\", why) VALUES (?1, ?2, ?3, 1, ?4, 'app', '')",
                    params![tbl, key, state, since],
                )
            })
            .unwrap();
    }

    fn owned_by(&self, key: &str, job: &str) {
        self.conn
            .write(|tx| {
                tx.exec(
                    "UPDATE states SET owner_job = ?2 WHERE tbl = 'pr' AND key = ?1",
                    [key, job],
                )
            })
            .unwrap();
    }

    fn session(&self, id: &str, pr: &str, state: &str, began: i64) {
        self.add(&Run {
            id,
            kind: "fix",
            pr,
            state,
            began,
            last_event: 0,
        });
    }

    fn add(&self, run: &Run) {
        self.conn
            .write(|tx| {
                tx.exec(
                    "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, began, event_at)
                     VALUES (?1, ?2, '', ?3, 'j', 'h', 'c', ?5, ?4, ?5, ?6)",
                    params![run.id, run.kind, run.pr, run.state, run.began, run.last_event],
                )
            })
            .unwrap();
    }

    fn leftovers_line(&self) -> Option<String> {
        self.conn
            .write(|tx| LeftoverNotes::delete(tx, NOW - i64::from(KEEP_DAYS) * clock::DAY))
            .unwrap()
            .line()
    }

    fn note(&self, kind: &str, key: &str) {
        keep::Keep::on(&self.conn)
            .note_put(kind, key, "kept")
            .unwrap();
    }

    fn waits_for(&self, key: &str, first: &str) {
        keep::Keep::on(&self.conn)
            .note_put(keep::WAITS_FOR_PR, key, first)
            .unwrap();
    }

    fn keeps(&self, key: &str) -> bool {
        Kept::read(&self.conn, "pr", key).unwrap().is_some()
    }

    fn add_with_notes(&self, run: &Run) {
        self.add(run);
        for (kind, key) in run.notes() {
            self.note(kind, &key);
        }
    }

    fn kinds_left(&self, run: &Run) -> Vec<&'static str> {
        let notes = run.notes().into_iter();
        notes
            .filter(|(kind, key)| self.has(kind, key))
            .map(|(kind, _)| kind)
            .collect()
    }

    fn has(&self, kind: &str, key: &str) -> bool {
        keep::Keep::on(&self.conn)
            .note_get(kind, key)
            .unwrap()
            .is_some()
    }

    fn prune(&mut self) -> usize {
        Kept::prune(&mut self.conn, &self.reg, NOW, KEEP_DAYS).unwrap()
    }
}

#[test]
fn a_forgotten_pr_takes_every_note_that_names_it() {
    let mut db = Pruned::new();
    db.row("pr", "orders#7", "merged", LONG_AGO);
    let notes = [
        ("pushed", "orders#7"),
        ("said", "orders#7/t1"),
        ("review-run", "orders#7@2026-12-01T00:00:00Z"),
        ("fixoff", "orders#7-2"),
        ("fixstarts", "fix-orders#7-2"),
        ("rerun-of", "orders#7 abc"),
    ];
    for (kind, key) in notes {
        db.note(kind, key);
    }

    assert_eq!(db.prune(), 1);

    for (kind, key) in notes {
        assert!(!db.has(kind, key), "{kind} {key} stayed");
    }
}

#[test]
fn a_pr_that_keeps_its_row_keeps_its_notes_when_another_is_forgotten() {
    let mut db = Pruned::new();
    db.row("pr", "orders#7", "merged", LONG_AGO);
    db.row("pr", "orders#8", "merged", YESTERDAY);
    db.row("pr", "orders#9", "reviewing", LONG_AGO);
    db.row("pr", "orders#77", "reviewing", LONG_AGO);
    for key in ["orders#7/t1", "orders#8/t1", "orders#9/t1", "orders#77/t1"] {
        db.note("said", key);
    }

    db.prune();

    assert!(!db.has("said", "orders#7/t1"));
    for key in ["orders#8/t1", "orders#9/t1", "orders#77/t1"] {
        assert!(db.has("said", key), "{key} went");
    }
}

#[test]
fn an_open_prs_job_keeps_its_notes() {
    let mut db = Pruned::new();
    db.row("pr", "orders#9", "fixing", LONG_AGO);
    db.row("pr", "fix-tools#9", "fixing", LONG_AGO);
    let notes = [
        ("fixstarts", "fix-orders#9-2"),
        ("fixstarts", "fix-fix-tools#9-2"),
        ("said", "fix-tools#9/t1"),
    ];
    for (kind, key) in notes {
        db.note(kind, key);
    }

    db.prune();

    for (kind, key) in notes {
        assert!(db.has(kind, key), "{kind} {key} went");
    }
}

#[test]
fn a_running_job_keeps_its_counts_after_its_pr_moved_to_a_new_name() {
    let mut db = Pruned::new();
    let counts = [
        ("fixstarts", "fix-old#7-2"),
        ("fixoff", "fix-old#7-2"),
        ("fixblocked", "fix-old#7-2"),
        ("fixfails", "fix-old#7-2"),
    ];
    db.row("pr", "shop#7", "fixing", LONG_AGO);
    db.owned_by("shop#7", "fix-old#7-2");
    for (kind, key) in counts {
        db.note(kind, key);
    }
    db.note("fixstarts", "fix-old#7-1");
    db.note("said", "old#7/t1");

    db.prune();

    for (kind, key) in counts {
        assert!(db.has(kind, key), "{kind} {key} went");
    }
    assert!(!db.has("fixstarts", "fix-old#7-1"));
    assert!(!db.has("said", "old#7/t1"));

    db.owned_by("shop#7", "");
    db.prune();

    for (kind, key) in counts {
        assert!(!db.has(kind, key), "{kind} {key} stayed");
    }
}

#[test]
fn notes_an_older_version_left_go_when_no_key_is_forgotten() {
    let mut db = Pruned::new();
    db.note("review-run", "orders#5@2026-11-01T00:00:00Z");
    db.note("pushed", "orders#5");

    assert_eq!(db.prune(), 0);

    assert!(!db.has("review-run", "orders#5@2026-11-01T00:00:00Z"));
    assert!(!db.has("pushed", "orders#5"));
}

#[test]
fn a_note_that_is_no_prs_stays() {
    let mut db = Pruned::new();
    let notes = [
        ("ticket-work", "KIT-143"),
        ("asking", "review-orders-7"),
        ("read-tried", "orders"),
        ("merge-after-read", "https://example.com/orders#7"),
        ("reminded", "pr:orders#7"),
        ("mainred", "orders:release#7"),
        ("said", "orders#7abc"),
        ("said", "orders#"),
        ("said", "#7"),
    ];
    for (kind, key) in notes {
        db.note(kind, key);
    }
    keep::Keep::on(&db.conn).serve_put("power", "on").unwrap();

    db.prune();

    for (kind, key) in notes {
        assert!(db.has(kind, key), "{kind} {key} went");
    }
    let power = keep::Keep::on(&db.conn).serve_get("power").unwrap();
    assert_eq!(power.as_deref(), Some("on"));
}

#[test]
fn a_pr_with_no_row_keeps_its_notes_while_something_else_of_it_is_kept() {
    let mut db = Pruned::new();
    db.session("fix-1", "orders#1", "working", LONG_AGO);
    db.session("fix-2", "orders#2", "ended", YESTERDAY);
    db.session("fix-3", "orders#3", "ended", LONG_AGO);
    db.row("pass", "orders#4", "done", LONG_AGO);
    keep::Keep::on(&db.conn)
        .put_picture("pr", "orders#5", LONG_AGO, "{}")
        .unwrap();
    for number in 1..=5 {
        db.note("said", &format!("orders#{number}/t1"));
    }

    db.prune();

    let kept: Vec<i32> = (1..=5)
        .filter(|number| db.has("said", &format!("orders#{number}/t1")))
        .collect();
    assert_eq!(kept, [1, 2, 4, 5]);
}

#[test]
fn an_ended_pr_is_kept_while_an_open_pr_waits_for_it() {
    let mut db = Pruned::new();
    db.row("pr", "orders#167", "reviewing", LONG_AGO);
    db.row("pr", "orders#168", "merged", LONG_AGO);
    db.row("pr", "orders#169", "merged", LONG_AGO);
    db.waits_for("orders#167", "orders#168");

    assert_eq!(db.prune(), 1);
    assert!(db.keeps("orders#168"));
    assert!(!db.keeps("orders#169"));

    keep::Keep::on(&db.conn)
        .note_del(keep::WAITS_FOR_PR, "orders#167")
        .unwrap();
    assert_eq!(db.prune(), 1);
    assert!(!db.keeps("orders#168"));
}

#[test]
fn an_ended_pr_that_itself_waited_for_another_is_forgotten() {
    let mut db = Pruned::new();
    db.row("pr", "orders#167", "merged", LONG_AGO);
    db.waits_for("orders#167", "orders#168");

    assert_eq!(db.prune(), 1);
    assert!(!db.keeps("orders#167"));
}

const EIGHT_DAYS_AGO: i64 = NOW - 8 * clock::DAY;
const ALL_THREE: [&str; 3] = ["refs-session", "session-did", "watchlog"];

#[test]
fn a_session_that_ended_before_the_kept_days_takes_its_notes() {
    let mut db = Pruned::new();
    let ended = Run::review("orders-7-review", "ended", EIGHT_DAYS_AGO);
    db.add_with_notes(&ended);
    db.note("a-kind-added-later", ended.id);

    db.prune();

    assert_eq!(db.kinds_left(&ended), [""; 0]);
    assert!(!db.has("a-kind-added-later", ended.id));
}

#[test]
fn a_session_that_runs_or_ended_lately_and_a_chat_keep_their_notes() {
    let mut db = Pruned::new();
    let kept = [
        Run::review("ended-yesterday", "ended", YESTERDAY),
        Run {
            began: LONG_AGO,
            ..Run::review("ran-for-weeks", "ended", YESTERDAY)
        },
        Run::review("runs", "working", LONG_AGO),
        Run {
            kind: "chat",
            ..Run::review("old-chat", "ended", LONG_AGO)
        },
    ];
    for run in &kept {
        db.add_with_notes(run);
    }

    db.prune();

    for run in &kept {
        assert_eq!(db.kinds_left(run), ALL_THREE, "{}", run.id);
    }
}

#[test]
fn a_session_whose_name_starts_like_an_ended_one_keeps_its_notes() {
    let mut db = Pruned::new();
    let ended = Run::review("a-review", "ended", EIGHT_DAYS_AGO);
    let runs = Run::review("a-review-2", "working", YESTERDAY);
    db.add_with_notes(&ended);
    db.add_with_notes(&runs);

    db.prune();

    assert_eq!(db.kinds_left(&ended), [""; 0]);
    assert_eq!(db.kinds_left(&runs), ALL_THREE);
}

#[test]
fn a_note_whose_key_is_no_sessions_id_stays_when_a_session_goes() {
    let mut db = Pruned::new();
    db.add_with_notes(&Run::review("a-review", "ended", EIGHT_DAYS_AGO));
    let notes = [
        ("ticket-work", "KIT-143"),
        ("read-tried", "orders"),
        ("merge-after-read", "https://example.com/a-review"),
        ("worklog", "a-review:KIT-143"),
    ];
    for (kind, key) in notes {
        db.note(kind, key);
    }

    db.prune();

    for (kind, key) in notes {
        assert!(db.has(kind, key), "{kind} {key} went");
    }
}

#[test]
fn an_ended_session_that_was_resumed_keeps_its_notes() {
    let mut db = Pruned::new();
    let resumed = Run::review("orders-7-review", "ended", EIGHT_DAYS_AGO);
    db.add_with_notes(&resumed);
    db.conn
        .write(|tx| {
            tx.exec(
                "UPDATE sessions SET state = 'starting' WHERE id = ?1",
                [resumed.id],
            )
        })
        .unwrap();

    db.prune();

    assert_eq!(db.kinds_left(&resumed), ALL_THREE);
}

#[test]
fn the_time_an_ended_session_still_owes_jira_stays() {
    let mut db = Pruned::new();
    let ended = Run::review("orders-7-fix", "ended", EIGHT_DAYS_AGO);
    db.add_with_notes(&ended);
    db.note(keep::OWED_TIME, ended.id);

    db.prune();

    assert_eq!(db.kinds_left(&ended), [""; 0]);
    assert!(db.has(keep::OWED_TIME, ended.id));
}

#[test]
fn the_marks_of_the_short_looks_go_with_a_forgotten_pr_and_stay_with_an_open_one() {
    let mut db = Pruned::new();
    db.row("pr", "orders#7", "reviewing", EIGHT_DAYS_AGO);
    let marks = [
        ("short-done", "checks"),
        ("short-done-before", "checks"),
        ("short-comment", "conflict"),
    ];
    for (kind, look) in marks {
        db.note(kind, &format!("orders#7/{look}"));
        db.note(kind, &format!("orders#5/{look}"));
    }

    db.prune();

    for (kind, look) in marks {
        assert!(db.has(kind, &format!("orders#7/{look}")), "{kind} went");
        assert!(!db.has(kind, &format!("orders#5/{look}")), "{kind} stayed");
    }
}

#[test]
fn the_leftovers_line_names_only_what_went() {
    let db = Pruned::new();
    assert_eq!(db.leftovers_line(), None);

    db.note("said", "orders#5/t1");
    assert_eq!(
        db.leftovers_line().as_deref(),
        Some("1 notes of 1 forgotten PRs deleted")
    );

    db.add_with_notes(&Run::review("a-review", "ended", EIGHT_DAYS_AGO));
    assert_eq!(
        db.leftovers_line().as_deref(),
        Some("3 notes of 1 ended sessions deleted")
    );

    db.note("said", "orders#5/t1");
    db.note("said", "orders#6/t1");
    db.note("watchlog", "a-review");
    assert_eq!(
        db.leftovers_line().as_deref(),
        Some("2 notes of 2 forgotten PRs, 1 notes of 1 ended sessions deleted")
    );
}
