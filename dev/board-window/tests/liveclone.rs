use crate::clonekit::{write, CloneKit};
use crate::queueworld::{git, log, queue_of};
use prw_dev::ship::lane::Lane;
use prw_dev::ship::liveclone::LiveClone;
use prw_dev::ship::notes::Notes;
use prw_dev::ship::taken::Taken;
use prw_dev::ship::trylock::TryLock;
use prw_dev::ship::world::Real as Ship;
use std::fs;

fn take_main(m: &CloneKit) -> Taken {
    let mut ship = Ship::on(queue_of(&m.w.clone), Lane::of("bugs", "", "", ""));
    ship.work = m.w.tmp.join("work");
    ship.loud = false;
    LiveClone(&ship).take_main()
}

#[test]
fn notes_go_to_main() {
    let m = CloneKit::made(
        "notes",
        &[
            ("memory/a.md", "a\n"),
            ("memory/n.md", "top\nmiddle\nbottom\n"),
            ("README.md", "r\n"),
        ],
    );
    m.ahead(
        &[
            ("other.md", "o\n"),
            ("memory/n.md", "top main\nmiddle\nbottom\n"),
        ],
        "ahead",
    );
    write(&m.w.clone.join("dev/memory/a.md"), "a edited\n");
    write(&m.w.clone.join("dev/memory/new.md"), "new\n");
    write(
        &m.w.clone.join("dev/memory/n.md"),
        "top\nmiddle\nbottom mine\n",
    );
    write(&m.w.clone.join("dev/README.md"), "mine\n");
    assert_eq!(take_main(&m), Taken::Live, "{}", log(&m.w.q));
    let top = m.origin(&["show", "--stat", "--format=%s", "main"]);
    assert!(top.starts_with(Notes::COMMIT), "{top}");
    assert!(
        top.contains("a.md")
            && top.contains("new.md")
            && top.contains("n.md")
            && !top.contains("other.md")
            && !top.contains("README"),
        "{top}"
    );
    assert_eq!(
        m.origin(&["show", "main:dev/memory/n.md"]),
        "top main\nmiddle\nbottom mine"
    );
    assert_eq!(
        m.clone(&["rev-parse", "HEAD"]),
        m.origin(&["rev-parse", "main"]),
        "the clone took main"
    );
    assert_eq!(
        m.clone(&["status", "--porcelain", "--", "dev/memory", "dev/README.md"]),
        "M dev/README.md"
    );
    assert_eq!(
        (
            m.in_clone("dev/memory/a.md"),
            m.in_clone("dev/memory/new.md"),
            m.in_clone("dev/README.md")
        ),
        ("a edited\n".into(), "new\n".into(), "mine\n".into())
    );
    assert!(!m.w.tmp.join("work/tools-notes").exists() && !m.state(".ship.lock").exists());
}

#[test]
fn no_edited_note_takes_no_landing_lock() {
    let m = CloneKit::made("noedits", &[("memory/a.md", "a\n")]);
    m.ahead(&[("other.md", "o\n")], "ahead");
    let pid = m.state(".landing.lock").join("pid");
    write(&pid, "99999999");
    let took = take_main(&m);
    assert_eq!(
        fs::read_to_string(&pid).unwrap_or_default(),
        "99999999",
        "the landing lock is left alone"
    );
    assert_eq!(took, Taken::Live, "{}", log(&m.w.q));
    assert_eq!(
        m.clone(&["rev-parse", "HEAD"]),
        m.origin(&["rev-parse", "main"]),
        "the clone took main"
    );
    assert_eq!(m.in_clone("dev/other.md"), "o\n");
}

#[test]
fn an_edited_note_goes_to_main_under_the_landing_lock() {
    let m = CloneKit::made("editlock", &[("memory/a.md", "a\n")]);
    m.ahead(&[("other.md", "o\n")], "ahead");
    write(&m.state(".landing.lock").join("pid"), "99999999");
    write(&m.w.clone.join("dev/memory/a.md"), "a edited\n");
    assert_eq!(take_main(&m), Taken::Live, "{}", log(&m.w.q));
    assert_eq!(m.origin(&["show", "main:dev/memory/a.md"]), "a edited");
    assert!(
        !m.state(".landing.lock").exists(),
        "the dead lock was taken over and let go"
    );
}

#[test]
fn same_line_keeps_the_edit() {
    let m = CloneKit::made("sameline", &[("memory/n.md", "n\n")]);
    m.ahead(&[("memory/n.md", "main changed\n")], "ahead");
    write(&m.w.clone.join("dev/memory/n.md"), "my edit\n");
    write(&m.w.clone.join("dev/memory/b.md"), "b\n");
    let head = m.clone(&["rev-parse", "HEAD"]);
    assert_eq!(
        take_main(&m),
        Taken::Waits {
            why: "your edits to dev/memory/n.md in the clone clash with main".into(),
            behind: 1
        }
    );
    assert_eq!(
        (m.in_clone("dev/memory/n.md"), m.in_clone("dev/memory/b.md")),
        ("my edit\n".into(), "b\n".into())
    );
    assert_eq!(
        m.origin(&["log", "-1", "--format=%s", "main"]),
        "ahead",
        "nothing pushed"
    );
    assert_eq!(m.clone(&["rev-parse", "HEAD"]), head);
    assert!(!m.w.tmp.join("work/tools-notes").exists() && !m.state(".ship.lock").exists());
}

#[test]
fn checks_md_keeps_both_rows() {
    let m = CloneKit::made(
        "checksmd",
        &[("memory/a.md", "a\n"), ("memory/n.md", "n\n")],
    );
    m.ahead(
        &[("memory/checks.md", "| Rule | By |\n| main row | hook |\n")],
        "ahead",
    );
    write(
        &m.w.clone.join("dev/memory/checks.md"),
        "| Rule | By |\n| clone row | guard |\n",
    );
    assert_eq!(take_main(&m), Taken::Live, "{}", log(&m.w.q));
    let merged = m.origin(&["show", "main:dev/memory/checks.md"]);
    assert!(
        merged.contains("main row") && merged.contains("clone row"),
        "{merged}"
    );
    assert_eq!(m.in_clone("dev/memory/checks.md"), merged + "\n");
}

#[test]
fn clone_waits_for_own_edits() {
    let m = CloneKit::made(
        "ownedits",
        &[("devboard/x.ts", "start\n"), ("devboard/z.ts", "start\n")],
    );
    m.ahead(
        &[("devboard/x.ts", "main\n"), ("devboard/z.ts", "main\n")],
        "ahead",
    );
    write(
        &m.w.clone.join("dev/devboard/x.ts"),
        "mine, not committed\n",
    );
    let head = m.clone(&["rev-parse", "HEAD"]);
    assert_eq!(
        take_main(&m),
        Taken::Waits {
            why: "your edits to dev/devboard/x.ts in the clone".into(),
            behind: 1
        }
    );
    assert_eq!(
        m.clone(&["rev-parse", "HEAD"]),
        head,
        "the clone is left as it is"
    );
    assert_eq!(m.in_clone("dev/devboard/z.ts"), "start\n");
    git(&m.w.clone, &["checkout", "-q", "--", "dev/devboard/x.ts"]);
    assert_eq!(take_main(&m), Taken::Live);
    assert_eq!(
        (
            m.in_clone("dev/devboard/x.ts"),
            m.in_clone("dev/devboard/z.ts")
        ),
        ("main\n".into(), "main\n".into())
    );
    git(&m.w.clone, &["checkout", "-q", "-b", "side"]);
    assert_eq!(
        take_main(&m),
        Taken::Waits {
            why: "the clone is not on main".into(),
            behind: 0
        }
    );
}

#[test]
fn notes_strip_frontmatter_session_and_modified_but_keep_body_words() {
    let m = CloneKit::made("notes-meta", &[("memory/a.md", "a\n")]);
    m.ahead(&[("other.md", "o\n")], "ahead");
    write(
        &m.w.clone.join("dev/memory/a.md"),
        "---\nname: a\noriginSessionId: sess-99\nmodified: 2026-12-20T01:02:03Z\n---\n\nKeep originSessionId: and modified: in the body.\n",
    );
    let took = take_main(&m);
    assert_eq!(took, Taken::Live, "{}", log(&m.w.q));
    let committed = m.origin(&["show", "main:dev/memory/a.md"]) + "\n";
    let expected = "---\nname: a\n---\n\nKeep originSessionId: and modified: in the body.\n";
    assert_eq!(committed, expected);
    assert_eq!(m.in_clone("dev/memory/a.md"), expected);
}

#[test]
fn a_lane_that_finds_the_clone_taken_goes_on_and_the_note_goes_to_main_once() {
    let m = CloneKit::made("twolanes", &[("memory/a.md", "a\n")]);
    m.ahead(&[("other.md", "o\n")], "ahead");
    write(&m.w.clone.join("dev/memory/a.md"), "a edited\n");
    let turn = TryLock::guard(&m.state(LiveClone::TURN)).unwrap();
    assert_eq!(take_main(&m), Taken::Busy);
    assert_eq!(m.origin(&["log", "-1", "--format=%s", "main"]), "ahead");
    assert_eq!(m.in_clone("dev/memory/a.md"), "a edited\n");
    drop(turn);
    assert_eq!(take_main(&m), Taken::Live, "{}", log(&m.w.q));
    assert_eq!(take_main(&m), Taken::Live, "{}", log(&m.w.q));
    let subjects = m.origin(&["log", "--format=%s", "main"]);
    assert_eq!(subjects.matches(Notes::COMMIT).count(), 1, "{subjects}");
}
