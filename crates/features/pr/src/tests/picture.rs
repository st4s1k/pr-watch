use super::*;

#[test]
fn a_mark_names_the_newest_teammate_comment() {
    let say = |id, mine| Say {
        mine,
        id,
        ..Say::default()
    };
    let mut thread = Thread {
        id: "t-1".into(),
        ..Thread::default()
    };
    assert_eq!(thread.mark(), "t-1");
    thread.comments = vec![say(101, false), say(103, false), say(104, true)];
    assert_eq!(thread.mark(), "t-1@103");
    assert!(thread.named("t-1") && thread.named("103") && thread.named("c101"));
    assert!(!thread.named("999") && !thread.named("0"));
}

fn reviewed_at_nine() -> Picture {
    let head: prw_types::CommitSha = "aaaa001".parse().unwrap();
    Picture {
        head: Some(head.clone()),
        reviews: vec![Review {
            mine: true,
            head: Some(head),
            at: "2026-11-02T09:00:00Z".into(),
            ..Review::default()
        }],
        ..Picture::default()
    }
}

fn said(by: &str, at: &str) -> Said {
    Said {
        by: by.into(),
        at: at.into(),
        ..Said::default()
    }
}

#[test]
fn a_word_after_your_review_is_news_and_one_before_it_is_not() {
    let mut picture = reviewed_at_nine();
    picture.said = vec![
        said("eve", "2026-11-02T08:59:00Z"),
        said("bob", "2026-11-02T09:30:00Z"),
    ];
    assert_eq!(picture.news(), ["bob"]);
    assert!(!picture.reviewed());
    picture.said = vec![said("eve", "2026-11-02T08:59:00Z")];
    assert_eq!(picture.news(), Vec::<String>::new());
    assert!(picture.reviewed());
}

#[test]
fn the_pass_that_began_moves_the_line_and_lists_the_threads_it_found_resolved() {
    let mut picture = reviewed_at_nine();
    picture.said = vec![said("eve", "2026-11-02T09:30:00Z")];
    picture.resolved = vec![
        Resolved {
            id: "a".into(),
            by: "eve".into(),
            ..Default::default()
        },
        Resolved {
            id: "b".into(),
            by: "bob".into(),
            ..Default::default()
        },
    ];
    picture.marked = Mark {
        head: "aaaa001".parse().ok(),
        at: "2026-11-02T10:00:00Z".into(),
        resolved: vec!["a".into()],
        ..Default::default()
    };
    assert_eq!(
        picture.news(),
        ["bob"],
        "a is listed by the mark, eve's word is older than it"
    );
}

#[test]
fn your_own_pr_and_a_head_never_reviewed_have_no_news() {
    let mut picture = reviewed_at_nine();
    picture.said = vec![said("eve", "2026-11-02T09:30:00Z")];
    picture.mine = true;
    assert_eq!(picture.news(), Vec::<String>::new());
    picture.mine = false;
    picture.reviews.clear();
    assert_eq!(picture.news(), Vec::<String>::new());
}

#[test]
fn the_priority_picks_the_highest() {
    let busy = Picture {
        main_diff: MainDiff {
            conflicts: true,
            behind_main: true,
        },
        staged: StagedFlags {
            fixes: true,
            ..Default::default()
        },
        talk: TalkFlags {
            change_asked: true,
            ..Default::default()
        },
        checks: Checks {
            failing: 1,
            pending: 0,
            ..Checks::default()
        },
        findings: 1,
        head: "bbbb002".parse().ok(),
        ..approved(mine())
    };
    let mut p = busy.clone();
    let mut order = Vec::new();
    order.push(
        Picture {
            merged: true,
            ..p.clone()
        }
        .pick(),
    );
    order.push(
        Picture {
            closed: true,
            ..p.clone()
        }
        .pick(),
    );
    for clear in 0..7 {
        order.push(p.pick());
        match clear {
            0 => p.main_diff.conflicts = false,
            1 => p.staged.fixes = false,
            2 => p.main_diff.behind_main = false,
            3 => p.talk.change_asked = false,
            4 => p.checks.failing = 0,
            5 => p.findings = 0,
            _ => p.head = "aaaa000".parse().ok(),
        }
    }
    order.push(p.pick());
    assert_eq!(
        order,
        [
            Pr::Merged,
            Pr::Closed,
            Pr::ConflictsWithMain,
            Pr::Pushing,
            Pr::BehindMain,
            Pr::Reworking,
            Pr::CheckFailing,
            Pr::Fixing,
            Pr::InReview,
            Pr::Merging
        ]
    );
    p.talk.change_asked = true;
    assert_eq!(
        p.pick(),
        Pr::Reworking,
        "the merge holds while a change is open"
    );
}

#[test]
fn an_answer_the_review_has_not_read_is_picked_before_fixing_and_a_debate_holds_the_merge() {
    let unread = Picture {
        findings: 1,
        debating: 1,
        talk: TalkFlags {
            debate_unread: true,
            ..Default::default()
        },
        ..approved(mine())
    };
    assert_eq!(
        unread.pick(),
        Pr::InReview,
        "the review reads the answer first"
    );
    let read = Picture {
        talk: TalkFlags::default(),
        findings: 0,
        ..unread.clone()
    };
    assert_eq!(
        read.pick(),
        Pr::WaitsForApproval,
        "a finding under debate is not ready to merge"
    );
    let settled = Picture {
        debating: 0,
        ..read
    };
    assert_eq!(settled.pick(), Pr::Merging);
    let fix_too = Picture {
        findings: 1,
        debating: 0,
        talk: TalkFlags::default(),
        ..unread
    };
    assert_eq!(
        fix_too.pick(),
        Pr::Fixing,
        "an open finding is still the fix session's"
    );
}

#[test]
fn a_pr_into_another_branch_or_before_the_default_branch_is_read_is_never_picked_to_merge() {
    let ready = Picture { ..approved(mine()) };
    assert_eq!(ready.pick(), Pr::Merging);
    for (base, main) in [("release/1.0", "main"), ("main", "")] {
        let held = Picture {
            base: base.into(),
            main: main.into(),
            ..ready.clone()
        };
        assert_eq!(held.pick(), Pr::WaitsForApproval, "{base} into {main:?}");
    }
}

pub(crate) fn mine() -> Picture {
    let head: prw_types::CommitSha = "aaaa000".parse().unwrap();
    Picture {
        mine: true,
        head: Some(head.clone()),
        base: "main".into(),
        main: "main".into(),
        pass: PassFlags {
            coming: true,
            ..Default::default()
        },
        reviews: vec![Review {
            mine: true,
            head: Some(head),
            ..Review::default()
        }],
        ..Picture::default()
    }
}

pub(crate) fn approval(by: &str, head: &str) -> Review {
    Review {
        by: by.into(),
        state: "APPROVED".into(),
        head: head.parse().ok(),
        by_a_person: true,
        ..Review::default()
    }
}

pub(crate) fn approved(mut picture: Picture) -> Picture {
    picture.approvals = 1;
    picture.merge_facts.review_decision = "APPROVED".into();
    let given = approval("ann", picture.head_str());
    picture.reviews.push(given);
    picture
}

#[test]
fn a_note_that_holds_no_time_counts_from_your_last_review() {
    let picture = reviewed_at_nine();
    let kept = Mark::default();
    assert_eq!(picture.counted_from(kept).at, "2026-11-02T09:00:00Z");
    let marked = Mark {
        head: "aaaa001".parse().ok(),
        at: "2026-11-02T09:10:00Z".into(),
        ..Default::default()
    };
    assert_eq!(picture.counted_from(marked.clone()), marked);
}

#[test]
fn a_mark_from_before_others_threads_makes_none_of_them_news() {
    let mut picture = reviewed_at_nine();
    picture.others_resolved = vec![Resolved {
        id: "a".into(),
        by: "lena".into(),
        ..Default::default()
    }];
    picture.marked = Mark {
        head: "aaaa001".parse().ok(),
        at: "2026-11-02T10:00:00Z".into(),
        ..Default::default()
    };
    assert_eq!(picture.news(), Vec::<String>::new());
    picture.marked.others = true;
    assert_eq!(picture.news(), ["lena"]);
}

#[test]
fn a_push_to_the_head_the_review_was_carried_to_stays_reviewed() {
    let carried = Picture {
        private_head: "aaaa000".parse().ok(),
        ..mine()
    };
    assert_eq!(carried.after(Outcome::Pushed).reviewed_now, None);
    let elsewhere = Picture {
        private_head: "cccc000".parse().ok(),
        ..mine()
    };
    assert_eq!(elsewhere.after(Outcome::Pushed).reviewed_now, Some(false));
}

#[test]
fn a_carried_push_keeps_the_findings_the_review_left_open() {
    let carried = Picture {
        private_head: "aaaa000".parse().ok(),
        findings: 1,
        teammate_comments: 2,
        handed: 3,
        ..approved(mine())
    };
    let after = carried.after(Outcome::Pushed);
    assert_eq!(
        (after.findings, after.teammate_comments, after.handed),
        (1, 2, 3)
    );
    assert_eq!(
        after.pick(),
        Pr::Fixing,
        "an open finding is not merged past"
    );
}

#[test]
fn moved_marks_the_new_heads_checks_and_approval_unread() {
    let path = std::env::temp_dir().join(format!("prw-picture-moved-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let mut conn = prw_store::store::open(&path.join("pr-watch.db")).unwrap();
    let key = "acme-orders#403";
    let approved_green = Picture {
        key: key.into(),
        head: "0000111".parse().ok(),
        checks: Checks {
            passed: 2,
            total: 2,
            ..Checks::default()
        },
        stale_main: Some(StaleMain {
            state: "red".into(),
            ..StaleMain::default()
        }),
        missing_checks: vec!["test".into()],
        main_diff: MainDiff {
            behind_main: true,
            ..Default::default()
        },
        reviews: vec![Review {
            mine: true,
            head: "0000111".parse().ok(),
            ..Review::default()
        }],
        behind_by: 3,
        ..approved(mine())
    };
    keep::Keep::on(&conn)
        .put_picture(PR, key, 0, &serde_json::to_string(&approved_green).unwrap())
        .unwrap();
    let reg = prw_store::registry::Registry::default();
    let state_dir = prw_types::statedir::StateDir::new(path.clone());
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, 1);
    ctx.auto_work.fix = true;
    ctx.auto_work.push = true;
    ctx.auto_branch.merge = true;
    let moved_sha: prw_types::CommitSha = "bbbb222".parse().unwrap();
    Picture::moved(&mut ctx, key, &moved_sha, true).unwrap();
    let after = Picture::kept(&conn, key).unwrap();
    assert_eq!(after.head, Some(moved_sha));
    assert_eq!(after.approvals, 0);
    assert_eq!(after.checks, Checks::default());
    assert!(after.stale_main.is_none());
    assert_eq!(after.missing_checks, Vec::<String>::new());
    assert!(!after.main_diff.behind_main);
    assert!(!after.main_diff.conflicts);
    assert_eq!(after.behind_by, 0);
    assert!(!after.ready_to_merge());

    let rebased = approved_green.after(Outcome::Rebased);
    assert!(!rebased.main_diff.behind_main);
    assert_eq!(rebased.behind_by, 0);
    let solved = approved_green.after(Outcome::Solved);
    assert!(!solved.main_diff.behind_main);
    assert_eq!(solved.behind_by, 0);

    let kept_same = approved_green.after(Outcome::FixNothing);
    assert_eq!(kept_same.approvals, 1);
    assert_eq!(kept_same.checks.passed, 2);

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

struct Left {
    picture: Picture,
    conn: Db,
    folder: std::path::PathBuf,
}

impl Left {
    fn alone(name: &str, kind: &str) -> Left {
        let folder =
            std::env::temp_dir().join(format!("prw-picture-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let conn =
            prw_store::store::open(&prw_types::statedir::StateDir::new(&folder).db()).unwrap();
        let key = "acme-orders#197";
        let note = format!("{key}/R-1");
        let store = keep::Keep::on(&conn);
        store
            .note_put("said", &note, "not changed: answered in the threads")
            .unwrap();
        store.note_put(Thread::SAID_FOR, &note, "R-1").unwrap();
        let picture = Picture {
            key: key.into(),
            teammate_comments: 1,
            threads: vec![Thread {
                id: "R-1".into(),
                kind: kind.into(),
                ..Thread::default()
            }],
            ..mine()
        };
        Left {
            picture,
            conn,
            folder,
        }
    }

    fn settle(&mut self) {
        self.picture.settle_closed(&self.conn);
    }
}

impl Drop for Left {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn a_review_note_left_not_changed_with_no_reply_is_settled() {
    let mut left = Left::alone("note", "review");
    left.settle();
    assert!(left.picture.threads[0].closed);
    assert_eq!(left.picture.teammate_comments, 0);
}

#[test]
fn an_inline_note_left_not_changed_waits_for_its_reply_to_post() {
    let mut left = Left::alone("inline", "");
    left.settle();
    assert!(!left.picture.threads[0].closed);
    assert_eq!(left.picture.teammate_comments, 1);
}

#[test]
fn a_push_whose_only_open_thing_was_a_review_note_left_not_changed_waits_for_github() {
    let mut left = Left::alone("push", "review");
    left.settle();
    left.picture.private_head = left.picture.head.clone();
    assert_eq!(
        Pr::Pushing.next(Outcome::Pushed, &left.picture),
        Some(Pr::WaitsForApproval)
    );
}

#[test]
fn pre_change_picture_sqlite_rows_roundtrip_ticket() {
    use prw_store::{keep, store};
    use prw_types::TicketKey;
    let conn = store::open(std::path::Path::new(":memory:")).unwrap();
    let keep = keep::Keep::on(&conn);
    keep.put_picture("pr", "orders#1", 1, r#"{"key":"orders#1","ticket":""}"#)
        .unwrap();
    keep.put_picture("pr", "orders#2", 1, r#"{"key":"orders#2"}"#)
        .unwrap();
    keep.put_picture(
        "pr",
        "orders#3",
        1,
        r#"{"key":"orders#3","ticket":"PRJ-1"}"#,
    )
    .unwrap();
    let p1: Picture =
        serde_json::from_str(&keep.picture("pr", "orders#1").unwrap().unwrap()).unwrap();
    let p2: Picture =
        serde_json::from_str(&keep.picture("pr", "orders#2").unwrap().unwrap()).unwrap();
    let p3: Picture =
        serde_json::from_str(&keep.picture("pr", "orders#3").unwrap().unwrap()).unwrap();
    assert_eq!(p1.ticket, None);
    assert_eq!(p2.ticket, None);
    assert_eq!(p3.ticket, Some("PRJ-1".parse::<TicketKey>().unwrap()));
    let saved_empty = serde_json::to_value(&p1).unwrap();
    assert_eq!(saved_empty["ticket"], "");
}

#[test]
fn an_old_stored_picture_that_still_holds_a_ticket_status_loads() {
    let conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    prw_store::keep::Keep::on(&conn)
        .put_picture(
            "pr",
            "orders#7",
            1,
            r#"{"key":"orders#7","title":"Add the order list","ticket":"PRJ-7","ticket_status":""}"#,
        )
        .unwrap();
    let loaded = Picture::kept(&conn, "orders#7").unwrap();
    assert_eq!(loaded.key, "orders#7");
    assert_eq!(loaded.title, "Add the order list");
    assert_eq!(loaded.ticket, "PRJ-7".parse().ok());
}

#[test]
fn opened_stores_a_typed_ticket_key_on_the_new_picture() {
    let mut conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let ticket: TicketKey = "PRJ-1".parse().unwrap();
    Picture::opened(&mut conn, "orders#42", &ticket, 100, false).unwrap();
    let saved = Picture::kept(&conn, "orders#42").unwrap();
    assert!(saved.mine);
    assert_eq!(saved.key, "orders#42");
    assert_eq!(saved.ticket, Some(ticket));
}

#[test]
fn comments_down_changes_nothing_for_other_ids_or_a_pr_with_no_picture() {
    let mut conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let key = "orders#42";
    let stored = serde_json::to_string(&Picture {
        key: key.into(),
        kept_comments: vec![("7001".into(), "<!-- marker -->".into())],
        ..Picture::default()
    })
    .unwrap();
    let as_read = format!(" {stored}");
    keep::Keep::on(&conn)
        .put_picture(PR, key, 100, &as_read)
        .unwrap();
    let reg = prw_store::registry::Registry::default();
    let state_dir = prw_types::statedir::StateDir::new("/nonexistent");
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, 200);

    for asked in [key, "orders#43"] {
        Picture::comments_down(&mut ctx, asked, &["7002".into()]).unwrap();
    }

    let kept = keep::Keep::on(&conn);
    assert_eq!(kept.picture(PR, key).unwrap(), Some(as_read));
    assert_eq!(kept.picture_at(PR, key).unwrap(), Some(100));
    assert_eq!(kept.picture(PR, "orders#43").unwrap(), None);
}

#[test]
fn pre_change_picture_sqlite_rows_roundtrip_commit_shas() {
    use prw_store::{keep, store};
    use prw_types::CommitSha;
    let conn = store::open(std::path::Path::new(":memory:")).unwrap();
    let keep = keep::Keep::on(&conn);
    keep.put_picture(
        "pr",
        "orders#1",
        1,
        r#"{"key":"orders#1","head":"","merge_commit":"","tip":"","forked":""}"#,
    )
    .unwrap();
    keep.put_picture("pr", "orders#2", 1, r#"{"key":"orders#2"}"#)
        .unwrap();
    keep.put_picture(
        "pr",
        "orders#3",
        1,
        r#"{"key":"orders#3","head":"1234567abcdef","merge_commit":"7654321","tip":"aaaa111","forked":"bbbb222","reviews":[{"head":"1234567abcdef"}]}"#,
    )
    .unwrap();
    keep.note_put("pass-mark", "orders#3", r#"{"head":"aaaa111"}"#)
        .unwrap();
    let p1: Picture =
        serde_json::from_str(&keep.picture("pr", "orders#1").unwrap().unwrap()).unwrap();
    let p2: Picture =
        serde_json::from_str(&keep.picture("pr", "orders#2").unwrap().unwrap()).unwrap();
    let p3: Picture =
        serde_json::from_str(&keep.picture("pr", "orders#3").unwrap().unwrap()).unwrap();
    let mark: Mark =
        serde_json::from_str(&keep.note_get("pass-mark", "orders#3").unwrap().unwrap()).unwrap();
    assert_eq!(
        (&p1.head, &p1.merge_commit, &p1.tip, &p1.forked),
        (&None, &None, &None, &None)
    );
    assert_eq!(
        (&p2.head, &p2.merge_commit, &p2.tip, &p2.forked),
        (&None, &None, &None, &None)
    );
    assert_eq!((&p1.compared, &p2.compared), (&None, &None));
    let head: CommitSha = "1234567abcdef".parse().unwrap();
    let tip: CommitSha = "aaaa111".parse().unwrap();
    assert_eq!(p3.head.as_ref(), Some(&head));
    assert_eq!(p3.merge_commit, "7654321".parse().ok());
    assert_eq!(p3.tip.as_ref(), Some(&tip));
    assert_eq!(p3.forked, "bbbb222".parse().ok());
    assert_eq!(p3.reviews[0].head.as_ref(), Some(&head));
    assert_eq!(mark.head.as_ref(), Some(&tip));
    let saved_empty = serde_json::to_value(&p1).unwrap();
    assert_eq!(saved_empty["head"], "");
    assert_eq!(saved_empty["merge_commit"], "");
    assert_eq!(saved_empty["tip"], "");
    assert_eq!(saved_empty["forked"], "");
}

#[test]
fn a_dismissed_lock_is_not_your_review() {
    let head: prw_types::CommitSha = "aaaa001".parse().unwrap();
    let picture = Picture {
        head: Some(head.clone()),
        reviews: vec![Review {
            mine: true,
            state: "DISMISSED".into(),
            head: Some(head),
            at: "2026-11-02T09:00:00Z".into(),
            lock: Some(crate::lockline::Lock {
                step: 3,
                of: 6,
                name: "Code".into(),
                ..crate::lockline::Lock::default()
            }),
            ..Review::default()
        }],
        ..Picture::default()
    };
    assert!(!picture.reviewed());
    assert!(!picture.approved_by_me() && !picture.asks_changes_by_me());
    assert_eq!(picture.my_last_review(), None);
}

const FINISHED_LOCK: &str = "**Reviewed** aaaa001 · 2 comments · finished 09:30 UTC";
const STOPPED_LOCK: &str = "**Stopped at step 3** · aaaa001 · stopped 09:30 UTC  \nThe review stopped early. A new push starts another review.";

fn on_aaaa001(reviews: &[(&str, &str)]) -> Picture {
    let head: prw_types::CommitSha = "aaaa001".parse().unwrap();
    Picture {
        head: Some(head.clone()),
        reviews: reviews
            .iter()
            .map(|(state, body)| Review {
                mine: true,
                state: (*state).into(),
                head: Some(head.clone()),
                lock: crate::lockline::of(body),
                ..Review::default()
            })
            .collect(),
        ..Picture::default()
    }
}

#[test]
fn an_approval_followed_by_a_dismissed_finished_lock_is_gone() {
    let picture = on_aaaa001(&[("APPROVED", ""), ("DISMISSED", FINISHED_LOCK)]);
    assert!(!picture.approved_by_me());
}

#[test]
fn an_approval_followed_by_a_dismissed_stopped_lock_is_gone() {
    let picture = on_aaaa001(&[("APPROVED", ""), ("DISMISSED", STOPPED_LOCK)]);
    assert!(!picture.approved_by_me());
}

#[test]
fn a_standing_stopped_lock_is_no_change_request_of_yours() {
    let picture = on_aaaa001(&[("CHANGES_REQUESTED", STOPPED_LOCK)]);
    assert!(!picture.asks_changes_by_me());
    assert!(!picture.reviewed());
}

#[test]
fn an_approval_or_a_change_request_alone_stands() {
    assert!(on_aaaa001(&[("APPROVED", "")]).approved_by_me());
    assert!(on_aaaa001(&[("CHANGES_REQUESTED", "Please rename it.")]).asks_changes_by_me());
}
