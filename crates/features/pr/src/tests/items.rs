use super::*;
use crate::engine::PR;
use prw_store::registry::Registry;
use prw_types::statedir::StateDir;

#[test]
fn a_word_for_an_item_another_pr_names_too_moves_only_this_prs() {
    let path = std::env::temp_dir().join(format!("prw-items-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let state_dir = StateDir::new(path.clone());
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    let (merged, open) = ("accounts#192", "accounts#193");
    for (pr, item) in [(merged, "h1"), (merged, "h2"), (open, "h1")] {
        keep::Keep::on(&conn).put_item(pr, item, "change").unwrap();
        PrItem::of(pr, item)
            .machine(&conn)
            .unwrap()
            .advance(ItemEvent::Found, Who::App)
            .send(&mut conn, &reg, 1)
            .unwrap();
    }
    for pr in [merged, open] {
        door::Call {
            tbl: PR,
            key: pr,
            event: "seen_open",
            by: "check",
            version: None,
            why: None,
            job_kind: None,
        }
        .send(&mut conn, &reg, 1)
        .unwrap();
    }
    let mut ctx = Ctx {
        conn: &mut conn,
        state_dir: &state_dir,
        reg: &reg,
        now: 2,
        settings: prw_core::config::Settings::of(&state_dir),
        auto_work: prw_store::check::AutoWork {
            fix: false,
            push: false,
        },
        auto_branch: prw_store::check::AutoBranch {
            merge: false,
            rebase: false,
        },
        pictures: crate::pictureshelf::PictureShelf::new(),
    };
    PrItem::close_all(&mut ctx, merged).unwrap();
    let state = |ctx: &Ctx, pr, item| PrItem::of(pr, item).machine(ctx.conn).unwrap().state();

    PrItem::of(open, "h1")
        .advance(&mut ctx, ItemEvent::MarkDone, Who::You, "")
        .unwrap();
    assert_eq!(state(&ctx, open, "h1"), Some(Item::Done));

    PrItem::of(merged, "h1")
        .advance(&mut ctx, ItemEvent::Reopen, Who::You, "")
        .unwrap();
    PrItem::of(open, "h1")
        .advance(&mut ctx, ItemEvent::Reopen, Who::You, "")
        .unwrap();
    assert_eq!(state(&ctx, merged, "h1"), Some(Item::Open));

    let refusal = PrItem::of(open, "h2")
        .advance(&mut ctx, ItemEvent::MarkDone, Who::You, "")
        .err()
        .unwrap();
    assert!(refusal.line.contains(merged), "{}", refusal.line);
    assert_eq!(state(&ctx, merged, "h2"), Some(Item::Done));
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
