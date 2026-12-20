use crate::common;
use common::{ago, at, commit_at, commit_by, git, Tools};
use jiff::tz::TimeZone;
use prw_dev::reader::parts::{PartLine, PartMark};
use prw_dev::reader::partsrow::{PartsItem, PartsRow, Where};
use prw_dev::reader::Kept;
use std::fmt::Write;
use std::path::Path;

fn read(t: &Tools, md: &str, title: &str) -> PartsRow {
    read_since(t, md, title, "14:26")
}

fn read_since(t: &Tools, md: &str, title: &str, since: &str) -> PartsRow {
    let repo = t.path().parent().unwrap();
    let plans = t.path().join("state/plans");
    let w = Where {
        repo,
        plans: &plans,
        lane: "tools",
        tip: "",
        checks: false,
    };
    w.read(
        &mut Kept::default(),
        &PartsItem {
            id: "oak-table",
            md,
            title,
        },
        &[],
        since,
        at("2026-10-30 14:30"),
    )
    .expect("an item in parts")
}

fn on_main(t: &Tools) {
    let repo = t.path().parent().unwrap();
    git(
        repo,
        &ago(0),
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
}

fn stamp(iso: &str) -> String {
    iso.parse::<jiff::Timestamp>()
        .unwrap()
        .to_zoned(TimeZone::system())
        .strftime("%m-%d %H:%M")
        .to_string()
}

#[test]
fn a_done_part_finds_its_commit_by_number() {
    let t = Tools::new("part-commits");
    let (t1, t2) = (ago(30), ago(10));
    let first = commit_at(&t, &t1, "The oak table, part 1: legs", &[("a.txt", "1")]);
    let second = commit_at(
        &t,
        &t2,
        "Sand the top\n\nThe oak table, part 2: top",
        &[("b.txt", "2")],
    );
    let _other = commit_at(
        &t,
        &ago(5),
        "The birch bench, part 1: seat",
        &[("c.txt", "3")],
    );
    on_main(&t);
    let md = "Built in 3 parts: (1) the legs; (2) the top; (3) the drawer.\n\
        Part 1 built 2026-10-27: the legs.\n\
        Part 2 built 2026-10-28: the top.\n";
    let p = read(&t, md, "The oak table: legs, top and drawer");
    assert_eq!(p.unread, None);
    assert_eq!(
        p.list,
        vec![
            PartLine {
                n: 1,
                mark: PartMark::Done,
                when: stamp(&t1),
                commit: first[..7].into(),
                words: "the legs".into(),
                size: String::new(),
                at: t1.parse::<jiff::Timestamp>().unwrap().as_second(),
            },
            PartLine {
                n: 2,
                mark: PartMark::Done,
                when: stamp(&t2),
                commit: second[..7].into(),
                words: "the top".into(),
                size: String::new(),
                at: t2.parse::<jiff::Timestamp>().unwrap().as_second(),
            },
            PartLine {
                n: 3,
                mark: PartMark::Hand,
                when: String::new(),
                commit: String::new(),
                words: "the drawer".into(),
                size: String::new(),
                at: 0,
            },
        ]
    );
}

#[test]
fn the_plan_goal_names_the_part_in_hand() {
    let t = Tools::new("plan-goal");
    commit_at(
        &t,
        &ago(10),
        "The oak table, part 1: legs",
        &[("a.txt", "1")],
    );
    on_main(&t);
    t.file(
        "state/plans/tools-the-oak-table-legs-and-top.md",
        "# Plan\n\n- **Goal:** sand the elm top.\n",
    );
    let md = "Built in 2 parts: (1) the legs; (2) the top.\nPart 1 built 2026-10-27: the legs.\n";
    let p = read(&t, md, "The oak table: legs and top");
    assert_eq!(p.list[1].words, "the top");
    let md = "Built in 2 parts: (1) the legs.\nPart 1 built 2026-10-27: the legs.\n";
    let p = read(&t, md, "The oak table: legs and top");
    assert_eq!(p.list[1].words, "Goal: sand the elm top.");
}

#[test]
fn an_older_plan_is_not_used() {
    let t = Tools::new("old-plan");
    t.file(
        "state/plans/tools-the-oak-table-legs-and-top.md",
        "Goal: the legs from the part before.\n",
    );
    commit_at(
        &t,
        &ago(-5),
        "The oak table, part 1: legs",
        &[("a.txt", "1")],
    );
    on_main(&t);
    let md = "Built in 2 parts: (1) the legs; (2) the top.\nPart 1 built 2026-10-27: the legs.\n";
    let p = read(&t, md, "The oak table: legs and top");
    assert_eq!(p.list[1].words, "the top");
    commit_at(
        &t,
        &ago(10),
        "The birch bench, part 1: seat",
        &[("b.txt", "2")],
    );
    on_main(&t);
    t.file(
        "state/plans/tools-the-birch-bench-seat-and-back.md",
        "Goal: shape the birch back.\n",
    );
    let md = "Built in 2 parts: (1) the legs.\nPart 1 built 2026-10-27: the legs.\n";
    let p2 = read(&t, md, "The birch bench: seat and back");
    assert_eq!(p2.list[1].words, "Goal: shape the birch back.");
}

#[test]
fn a_failed_git_read_is_a_red_line() {
    let t = Tools::new("bad-git");
    let plans = t.path().join("state/plans");
    let w = Where {
        repo: Path::new("/nonexistent/repo"),
        plans: &plans,
        lane: "tools",
        tip: "",
        checks: false,
    };
    let md = "Built in 2 parts: (1) the legs; (2) the top.\nPart 1 built 2026-10-27: the legs.\n";
    let p = w
        .read(
            &mut Kept::default(),
            &PartsItem {
                id: "oak-table",
                md,
                title: "The oak table",
            },
            &[],
            "14:26",
            at("2026-10-30 14:30"),
        )
        .unwrap();
    assert!(
        p.unread
            .as_deref()
            .is_some_and(|u| u.contains("git log of the item's parts failed")),
        "{:?}",
        p.unread
    );
    assert_eq!(p.list[0].when, "10-27");
    assert_eq!(p.list[0].words, "the legs");
}

#[test]
fn a_commit_that_shortens_a_long_title_is_found() {
    let t = Tools::new("short-head");
    let first = commit_at(
        &t,
        &ago(30),
        "The oak table, part 1: legs",
        &[("a.txt", "1")],
    );
    on_main(&t);
    let md = "Built in 2 parts: (1) the legs; (2) the top.\nPart 1 built 2026-10-27: the legs.\n";
    let p = read(&t, md, "The oak table, with legs and a top for the hall");
    assert_eq!(p.list[0].commit, first[..7]);
    let other = read(&t, md, "The oak tables of the hall");
    assert_eq!(
        other.list[0].commit, "",
        "a title that only starts with the same letters is not the item"
    );
}

#[test]
fn a_commit_with_the_whole_title_wins_over_a_shortened_one() {
    let t = Tools::new("whole-head");
    let own = commit_at(
        &t,
        &ago(30),
        "The oak table errors, part 1: legs",
        &[("a.txt", "1")],
    );
    commit_at(
        &t,
        &ago(10),
        "The oak table, part 1: seat",
        &[("b.txt", "2")],
    );
    on_main(&t);
    let md = "Built in 2 parts: (1) the legs; (2) the top.\nPart 1 built 2026-10-27: the legs.\n";
    let p = read(&t, md, "The oak table errors");
    assert_eq!(p.list[0].commit, own[..7], "the shorter item's commit won");
}

#[test]
fn a_plan_is_not_used_when_a_done_part_has_no_commit() {
    let t = Tools::new("no-commit");
    t.file(
        "state/plans/tools-the-oak-table-legs-and-top.md",
        "Goal: the legs from the part before.\n",
    );
    commit_at(
        &t,
        &ago(10),
        "The birch bench, part 1: seat",
        &[("b.txt", "2")],
    );
    on_main(&t);
    let md = "Built in 2 parts: (1) the legs; (2) the top.\nPart 1 built 2026-10-27: the legs.\n";
    let p = read(&t, md, "The oak table: legs and top");
    assert_eq!(p.list[1].words, "the top");
}

#[test]
fn no_build_in_hand_reads_no_goal() {
    let t = Tools::new("no-hand");
    commit_at(
        &t,
        &ago(10),
        "The oak table, part 1: legs",
        &[("a.txt", "1")],
    );
    on_main(&t);
    t.file(
        "state/plans/tools-the-oak-table-legs-and-top.md",
        "- **Goal:** sand the elm top.\n",
    );
    let md = "Built in 2 parts: (1) the legs; (2) the top.\nPart 1 built 2026-10-27: the legs.\n";
    let repo = t.path().parent().unwrap();
    let plans = t.path().join("state/plans");
    let w = Where {
        repo,
        plans: &plans,
        lane: "tools",
        tip: "",
        checks: false,
    };
    let p = w
        .read(
            &mut Kept::default(),
            &PartsItem {
                id: "oak-table",
                md,
                title: "The oak table: legs and top",
            },
            &[],
            "",
            at("2026-10-30 14:30"),
        )
        .unwrap();
    assert_eq!(
        p.list[1].words, "the top",
        "a part not in hand read a plan's Goal"
    );
}

#[test]
fn another_item_s_push_between_two_parts_is_not_counted() {
    let t = Tools::new("own-pushes");
    let (t1, t2) = (ago(30), ago(10));
    let first = commit_at(&t, &t1, "The oak table, part 1: legs", &[("a.txt", "1")]);
    let second = commit_at(&t, &t2, "The oak table, part 2: top", &[("b.txt", "2")]);
    on_main(&t);
    let push = |at: &str, sha: &str| format!("{at}   pushed {} to main", &sha[..7]);
    let lines = [
        push("2026-10-30 09:00", &first),
        push("2026-10-30 09:10", "9999999aaaa"),
        push("2026-10-30 09:20", &second),
        push("2026-10-30 09:30", &second),
    ];
    let repo = t.path().parent().unwrap();
    let plans = t.path().join("state/plans");
    let w = Where {
        repo,
        plans: &plans,
        lane: "tools",
        tip: "",
        checks: false,
    };
    let md = "Built in 3 parts: (1) the legs; (2) the top; (3) the drawer.\nPart 1 built 2026-10-27: the legs.\nPart 2 built 2026-10-28: the top.\n";
    let p = w
        .read(
            &mut Kept::default(),
            &PartsItem {
                id: "oak-table",
                md,
                title: "The oak table: legs, top and drawer",
            },
            &lines,
            "14:26",
            at("2026-10-30 14:30"),
        )
        .unwrap();
    assert_eq!(p.pushes, 2);
    assert_eq!(
        p.last_push,
        Some((stamp(&t2)[6..].to_string(), second[..7].to_string())),
        "the last push is part 2's commit time"
    );
}

#[test]
fn the_plan_gives_each_part_its_size() {
    let t = Tools::new("plan-sizes");
    commit_at(
        &t,
        &ago(10),
        "The oak table, part 1: legs",
        &[("a.txt", "1")],
    );
    on_main(&t);
    t.file(
        "state/plans/tools-the-oak-table-legs-and-top.md",
        "shared\n## Part 1 (S): legs\nx\n## Part 2 (L): top\ny\n",
    );
    let md = "Built in 2 parts: (1) the legs; (2) the top.\nPart 1 built 2026-10-27: the legs.\n";
    let p = read(&t, md, "The oak table: legs and top");
    let sizes: Vec<&str> = p.list.iter().map(|l| l.size.as_str()).collect();
    assert_eq!(sizes, ["S", "L"]);
}

const SANDED: &str = "The oak table is sanded";

fn sanded(built: u32) -> String {
    let mut notes = String::new();
    for n in 1..=built {
        let _ = writeln!(notes, "Part {n} built 2026-10-27: step {n}.");
    }
    format!("Built in 13 parts.\n{notes}")
}

fn marked(p: &PartsRow, mark: PartMark) -> Vec<u32> {
    p.list
        .iter()
        .filter(|l| l.mark == mark)
        .map(|l| l.n)
        .collect()
}

fn sanded_world(name: &str) -> Tools {
    let t = Tools::new(name);
    commit_at(
        &t,
        &ago(10),
        "The birch bench, part 1: seat",
        &[("a.txt", "1")],
    );
    on_main(&t);
    t
}

#[test]
fn a_running_build_holds_every_unbuilt_part() {
    let t = sanded_world("every-hand");
    let p = read_since(&t, &sanded(5), SANDED, "12:23");
    assert_eq!(marked(&p, PartMark::Done), [1, 2, 3, 4, 5]);
    assert_eq!(marked(&p, PartMark::Hand), [6, 7, 8, 9, 10, 11, 12, 13]);
    assert_eq!((p.part, p.last), (6, 13));
    assert_eq!(p.words(false).0, "Parts 6-13 of 13");
}

#[test]
fn one_part_left_is_one_part_in_hand() {
    let t = sanded_world("one-hand");
    let p = read_since(&t, &sanded(12), SANDED, "12:23");
    assert_eq!(marked(&p, PartMark::Hand), [13]);
    assert_eq!((p.part, p.last), (13, 0));
    assert_eq!(p.words(false).0, "Part 13 of 13");
}

#[test]
fn no_build_keeps_next_and_to_come() {
    let t = sanded_world("no-build");
    let p = read_since(&t, &sanded(5), SANDED, "");
    assert_eq!(marked(&p, PartMark::Hand), Vec::<u32>::new());
    assert_eq!(marked(&p, PartMark::ToCome), [6, 7, 8, 9, 10, 11, 12, 13]);
    assert_eq!(p.words(false).0, "Part 6 of 13");
}

#[test]
fn a_part_on_main_during_the_build_reads_done() {
    let t = Tools::new("part-lands");
    let when = ago(2);
    let sha = commit_at(
        &t,
        &when,
        "The oak table is sanded, part 6: legs",
        &[("a.txt", "1")],
    );
    on_main(&t);
    let p = read_since(&t, &sanded(5), SANDED, "12:23");
    let six = &p.list[5];
    assert_eq!(
        (six.mark, six.commit.as_str(), six.when.as_str()),
        (PartMark::Done, &sha[..7], stamp(&when).as_str())
    );
    assert_eq!(marked(&p, PartMark::Hand), [7, 8, 9, 10, 11, 12, 13]);
    assert_eq!(p.words(false).0, "Parts 7-13 of 13");
}

const DAY: &str = "2026-11-30";
const TITLE: &str = "The oak table is sanded";
const LIST: &str = "Built in 5 parts: 1 legs; 2 top; 3 drawer; 4 doors; 5 a second pass.\n";

fn author(time: &str) -> String {
    format!("{DAY}T{time}:00+00:00")
}

fn branch_world(name: &str) -> (Tools, Vec<String>) {
    let t = Tools::new(name);
    commit_at(&t, &ago(900), "A base", &[("base.txt", "0")]);
    on_main(&t);
    let later = format!("{DAY}T23:00:00+00:00");
    let shas = [
        ("02:07", "legs"),
        ("02:18", "top"),
        ("02:26", "drawer"),
        ("10:43", "doors"),
    ]
    .iter()
    .enumerate()
    .map(|(i, (time, what))| {
        let subject = format!("{TITLE}, part {}: {what}", i + 1);
        commit_by(&t, &author(time), &later, &subject)
    })
    .collect();
    t.file(
        "state/plans/tools-the-oak-table-is-sanded.md",
        "# Plan\n\nGoal: sand every oak part.\n\n## Part 1\n## Part 2\n## Part 3\n## Part 4\n## Part 5\n## Part 6\n",
    );
    (t, shas)
}

fn read_tip(t: &Tools, md: &str, tip: &str, checks: bool) -> PartsRow {
    let repo = t.path().parent().unwrap();
    let plans = t.path().join("state/plans");
    let w = Where {
        repo,
        plans: &plans,
        lane: "tools",
        tip,
        checks,
    };
    w.read(
        &mut Kept::default(),
        &PartsItem {
            id: "oak-table",
            md,
            title: TITLE,
        },
        &[],
        "03:31",
        at("2026-12-03 14:30"),
    )
    .expect("an item in parts")
}

fn marks(p: &PartsRow) -> Vec<PartMark> {
    p.list.iter().map(|l| l.mark).collect()
}

#[test]
fn a_check_reads_the_branch_parts() {
    let (t, shas) = branch_world("check-branch");
    let p = read_tip(&t, LIST, &shas[3], true);
    assert_eq!(
        marks(&p),
        [
            PartMark::Done,
            PartMark::Done,
            PartMark::Done,
            PartMark::Check,
            PartMark::Hand
        ]
    );
    for (i, time) in ["02:07", "02:18", "02:26", "10:43"].iter().enumerate() {
        let iso = author(time);
        assert_eq!(p.list[i].commit, shas[i][..7], "part {}", i + 1);
        assert_eq!(p.list[i].when, stamp(&iso));
        assert_eq!(
            p.list[i].at,
            iso.parse::<jiff::Timestamp>().unwrap().as_second()
        );
    }
    let words: Vec<&str> = p.list.iter().map(|l| l.words.as_str()).collect();
    assert_eq!(words, ["legs", "top", "drawer", "doors", "a second pass"]);
    assert_eq!((p.part, p.last, p.total), (4, 0, Some(5)));
    assert_eq!(p.list[4].commit, "");
}

#[test]
fn a_running_build_reads_its_branch_parts() {
    let (t, shas) = branch_world("running-branch");
    let p = read_tip(&t, LIST, &shas[3], false);
    assert_eq!(
        marks(&p),
        [
            PartMark::Done,
            PartMark::Done,
            PartMark::Done,
            PartMark::Done,
            PartMark::Hand
        ]
    );
    assert_eq!((p.part, p.last), (5, 0));
}

#[test]
fn the_head_trusts_the_item_list() {
    let (t, shas) = branch_world("head-list");
    let p = read_tip(&t, LIST, &shas[3], true);
    assert_eq!(p.words(false).0, "Part 4 of 5");
    let md = "Part 1 built 2026-10-27: the legs.\n";
    let p = read_tip(&t, md, "", false);
    assert_eq!(p.words(false).0, "Part 2");
}

#[test]
fn main_wins_over_the_branch() {
    let t = Tools::new("main-wins");
    commit_at(&t, &ago(900), "A base", &[("base.txt", "0")]);
    let on = commit_at(
        &t,
        &ago(800),
        &format!("{TITLE}, part 1: legs"),
        &[("a.txt", "1")],
    );
    on_main(&t);
    commit_at(
        &t,
        &ago(700),
        &format!("{TITLE}, part 1: legs again"),
        &[("b.txt", "2")],
    );
    let tip = git(t.path().parent().unwrap(), &ago(0), &["rev-parse", "HEAD"]);
    let p = read_tip(&t, LIST, &tip, false);
    assert_eq!(p.list[0].commit, on[..7]);
}

#[test]
fn a_new_plan_with_more_parts_names_the_part_that_builds() {
    let t = Tools::new("new-plan-parts");
    let title = "The oak table";
    let names = [
        "legs", "top", "drawer", "doors", "shelf", "varnish", "handles",
    ];
    for (n, name) in (1_i64..).zip(names) {
        commit_at(
            &t,
            &ago(80 - n * 5),
            &format!("{title}, part {n}: {name}"),
            &[(&format!("p{n}.txt"), name)],
        );
    }
    on_main(&t);
    let md = "Built in 7 parts: (1) legs; (2) top; (3) drawer; (4) doors; (5) shelf; (6) varnish; (7) handles.\n";
    let plans = t.path().join("state/plans");
    std::fs::create_dir_all(&plans).unwrap();
    let mut plan = String::new();
    for (i, name) in names.iter().enumerate() {
        let _ = writeln!(plan, "## Part {} (S): {name}", i + 1);
    }
    plan.push_str("## Part 8 (M): felt pads\n");
    std::fs::write(plans.join("tools-the-oak-table.md"), plan).unwrap();
    let p = read(&t, md, title);
    assert_eq!(p.words(false).0, "Part 8 of 8");
    assert_eq!(p.list.len(), 8);
    assert_eq!(p.list[7].mark, PartMark::Hand);
    assert_eq!(p.list[7].words, "felt pads");
    assert_eq!(p.list[7].size, "M");
}

#[test]
fn a_first_plan_still_names_its_part_and_total() {
    let (t, shas) = branch_world("first-plan-parts");
    let plans = t.path().join("state/plans");
    std::fs::create_dir_all(&plans).unwrap();
    std::fs::write(
        plans.join("tools-the-oak-table.md"),
        "## Part 1 (S): legs\n## Part 2 (S): top\n## Part 3 (M): drawer\n## Part 4 (S): doors\n## Part 5 (S): shelf\n",
    )
    .unwrap();
    let p = read_tip(&t, LIST, &shas[2], true);
    assert_eq!(p.words(false).0, "Part 3 of 5");
}

#[test]
fn a_second_read_with_nothing_changed_parses_no_part_again() {
    let t = Tools::new("parts-kept");
    commit_at(
        &t,
        &ago(30),
        "The oak table, part 1: legs",
        &[("a.txt", "1")],
    );
    on_main(&t);
    let repo = t.path().parent().unwrap();
    let plans = t.path().join("state/plans");
    let w = Where {
        repo,
        plans: &plans,
        lane: "tools",
        tip: "",
        checks: false,
    };
    let oak = "Built in 2 parts: (1) the legs; (2) the top.\nPart 1 built 2026-10-27: the legs.\n";
    let elm = "Built in 2 parts: (1) the seat; (2) the back.\n";
    let item = |md| PartsItem {
        id: "oak-table",
        md,
        title: "The oak table: legs and top",
    };
    let now = at("2026-10-30 14:30");
    let mut kept = Kept::default();
    let first = w.queued(&mut kept, &item(oak), now);
    let _ = w.queued(&mut kept, &item(elm), now);
    let parsed = kept.parsed;
    assert!(parsed > 0, "the first read parses");
    let again = w.queued(&mut kept, &item(oak), now);
    let _ = w.queued(&mut kept, &item(elm), now);
    assert_eq!(kept.parsed, parsed, "nothing changed: no parse");
    assert_eq!(again, first);
    let fresh = w.queued(&mut Kept::default(), &item(oak), now);
    assert_eq!(again, fresh, "a kept read reads as a fresh one");
    let edited = format!("{oak}Part 2 built 2026-10-28: the top.\n");
    let _ = w.queued(&mut kept, &item(&edited), now);
    let one_item = kept.parsed - parsed;
    assert!(one_item > 0, "an edited item parses again");
    let top = commit_at(
        &t,
        &ago(10),
        "The oak table, part 2: top",
        &[("b.txt", "2")],
    );
    on_main(&t);
    let moved = w.queued(&mut kept, &item(oak), now).unwrap();
    assert!(
        kept.parsed > parsed + one_item,
        "a new main commit parses again"
    );
    assert_eq!(moved.list[1].commit, top[..7]);
}
