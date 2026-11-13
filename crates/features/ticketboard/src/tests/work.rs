use super::*;

const WORK: &str = include_str!("../../../../../plugins/ticketboard/ticketboard/tests/fixture/tickets/acme-invoices/ABC-100/WORK.md");

#[test]
fn the_fixtures_work_md_parses() {
    let work = Work::parse(WORK);
    assert_eq!(
        (work.code.as_str(), work.key.as_str()),
        ("INV-7", "ABC-100")
    );
    assert_eq!(work.title, "InvoiceIssued Reports the Revision It Reflects");
    assert_eq!(work.kind, "story");
    let table: Vec<&str> = work
        .table
        .iter()
        .map(|row| row["subtask"].as_str())
        .collect();
    assert_eq!(table, ["ABC-101", "ABC-102", "ABC-103"]);
    assert_eq!(work.order, ["ABC-101", "ABC-102", "ABC-103"]);
    assert!(work.blocker.is_none()); // "Blocker: none for the code"
}

#[test]
fn a_heading_gives_its_key_code_and_title() {
    let [key, code, title] = heading("# ABC-1 — INV-7: The `title`").expect("a heading");
    assert_eq!(
        (key.as_str(), code.as_str(), title.as_str()),
        ("ABC-1", "INV-7", "The `title`")
    );
    let [_, code, title] = heading("# ABC-1 - no code").expect("a heading");
    assert_eq!((code.as_str(), title.as_str()), ("", "no code"));
    assert!(heading("# nothing").is_none());
}

#[test]
fn sections_bullets_and_tables() {
    let secs = Work::sections("top\n## Done\n- [x] one\n  more\n- [ ] two\n- plain\n## Todo\n### ABC-1 (blocked on ABC-9) from `main`\n");
    assert_eq!(
        secs.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
        ["", "Done", "Todo"]
    );
    let items = Work::bullets(&secs[1].lines);
    assert_eq!(
        items.iter().map(|b| b.boxed).collect::<Vec<_>>(),
        [Some(true), Some(false), None]
    );
    assert_eq!(items[0].full, "one more");
    let rows = Work::table(
        &lines("| Subtask | Title |\n|---|---|\n| ABC-1 | A |\n| ABC-2 | B |\n\n| x |"),
        "subtask",
    );
    assert_eq!(
        rows.iter().map(|r| r["title"].as_str()).collect::<Vec<_>>(),
        ["A", "B"]
    );
    let work = Work::parse("# ABC-1 — T\n\n## Blocker / overlap\n\n- ABC-2 waits on a release. More.\n\n## Todo\n\n### ABC-1 (blocked on ABC-9) from `main`\n- [ ] x\n");
    let blocker = work.blocker.expect("a blocker");
    assert_eq!(blocker.keys, ["ABC-1", "ABC-2"]);
    assert_eq!(blocker.why["ABC-1"], "on ABC-9");
    assert_eq!(blocker.why["ABC-2"], "waits on a release");
    assert_eq!(work.todo["ABC-1"].base, "main");
}

#[test]
fn acs_are_mentioned_in_ranges_and_lists() {
    assert_eq!(
        Work::ac_mentions("AC 1–3, 7 and ACs 9 + 10, see AC 2"),
        [1, 2, 3, 7, 9, 10]
    );
    assert_eq!(Work::ac_numbers("AC 2 (note): first"), [2]);
    assert_eq!(Work::ac_numbers("covers AC 5 and AC 3 and AC 5"), [3, 5]);
    assert_eq!(Work::ranges(&[7, 1, 2, 3, 3]), "AC 1–3, 7");
}

#[test]
fn the_acceptance_table_reads_its_rows() {
    let work = Work::parse("# ABC-1 — T\n\n## Acceptance\n\n| AC | What | In | Proven by |\n|---|---|---|---|\n| AC 1 | the **thing** | ABC-2 | `FooTest#works`, `a.BarTest#fails` |\n| NFR | speed | | ignored: slow |\n");
    assert_eq!(work.acceptance.len(), 2);
    let first = &work.acceptance[0];
    assert_eq!(
        (
            first.n,
            first.what.as_str(),
            first.story.as_str(),
            first.tests.len()
        ),
        (1, "the thing", "ABC-2", 2)
    );
    assert_eq!(
        (
            first.tests[1].class.as_str(),
            first.tests[1].method.as_str()
        ),
        ("a.BarTest", "fails")
    );
    let nfr = &work.acceptance[1];
    assert_eq!(
        (
            nfr.n,
            nfr.nfr.as_str(),
            nfr.what.as_str(),
            nfr.ignored.as_str()
        ),
        (0, "NFR", "speed", "ignored: slow")
    );
    assert_eq!(work.ac_total, 1);
}
#[test]
fn a_blocker_says_why_in_short_and_in_its_own_words() {
    let text = "# ABC-1 — T\n\n## Blocker / overlap\n\n- **ABC-103 overlaps PR #68.** It adds the same rule.\n  Plan: when #68 merges, check the rule; if #68 drops it, add it here.\n";
    let blocker = Work::parse(text).blocker.expect("a blocker");
    assert_eq!(blocker.keys, ["ABC-103"]);
    assert_eq!(blocker.why["ABC-103"], "overlaps PR #68");
    assert_eq!(
            blocker.said["ABC-103"],
            "ABC-103 overlaps PR #68. It adds the same rule. Plan: when #68 merges, check the rule; if #68 drops it, add it here."
        );
    // a key in the heading holds the whole heading as its reason
    let head = Work::parse("# ABC-1 — T\n\n## Blocker: ABC-103 waits on the platform release\n")
        .blocker
        .expect("a blocker");
    assert_eq!(head.why["ABC-103"], "ABC-103 waits on the platform release");
    assert_eq!(
        head.said["ABC-103"],
        "ABC-103 waits on the platform release"
    );
    // none: no blocker
    assert!(
        Work::parse("# ABC-1 — T\n\n## Blocker: none for the code\n\n- ABC-2 waits\n")
            .blocker
            .is_none()
    );
    // the key must stand within the first 4 characters: an emoji counts two units, as in the TypeScript
    assert!(
        Work::parse("# ABC-1 — T\n\n## Blocker / x\n\n- 🚧🚧 ABC-2 waits\n")
            .blocker
            .is_none()
    );
}
