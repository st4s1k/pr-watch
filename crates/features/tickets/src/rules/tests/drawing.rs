use proptest::prelude::*;
use prw_core::jira::adf;
use prw_types::PrNumber;
use serde_json::Value;

use super::*;
use crate::rules::dev::Dev;
use crate::rules::known::Known;
use crate::rules::part::Part;
use crate::rules::pull::Pull;
use crate::rules::pullstate::PullState;
use crate::rules::storyfacts::StoryFacts;

const SITE: &str = "https://j.test/browse";
const HEAD: &str = "| Subtask | What | Pull request | State |\n|---|---|---|---|";

fn part(key: &str, status: &str, assignee: &str, mine: bool, over: bool) -> Part {
    Part {
        key: key.into(),
        url: format!("{SITE}/{key}"),
        title: format!("Title of {key}"),
        assignee: assignee.into(),
        status: status.into(),
        mine,
        over,
        by_hand: false,
    }
}

fn pull(repo: &str, number: u64, ticket: &str, state: PullState, mine: bool) -> Pull {
    Pull {
        repo: repo.into(),
        slug: format!("acme/{repo}"),
        number: PrNumber::new(number),
        url: format!("https://github.com/acme/{repo}/pull/{number}"),
        ticket: ticket.into(),
        title: format!("{ticket} Adds it"),
        state,
        mine,
    }
}

fn merged(sha: &str, dev: Dev) -> PullState {
    PullState::Merged {
        sha: sha.into(),
        dev,
    }
}

fn lone(part: Part, pulls: Vec<Pull>) -> StoryFacts {
    StoryFacts {
        key: "ABC-12".into(),
        url: format!("{SITE}/ABC-12"),
        title: "Adds the price".into(),
        parts: vec![part],
        pulls,
    }
}

fn story(parts: Vec<Part>, pulls: Vec<Pull>) -> StoryFacts {
    StoryFacts {
        key: "ABC-12".into(),
        url: format!("{SITE}/ABC-12"),
        title: "Adds the price".into(),
        parts,
        pulls,
    }
}

fn mine(status: &str, over: bool) -> Part {
    part("ABC-12", status, "Me", true, over)
}

fn known() -> Known {
    let words = |list: &[&str]| list.iter().map(|word| (*word).to_string()).collect();
    Known {
        statuses: words(&[
            "To Do",
            "In Progress",
            "Blocked",
            "Open",
            "Done",
            "Reopened",
        ]),
        people: words(&["Ana", "Ben", "Me"]),
    }
}

fn doc(rows: &str, waiting: &str, kept: &str) -> String {
    format!(
        "## Summary\nAdds the price.\n## Pull requests\n{HEAD}\n{rows}\n## Waiting on\n{waiting}\n## Not changed\n{kept}"
    )
}

fn link(pull: &str, url: &str) -> String {
    format!("[{pull}]({url})")
}

fn shop(number: u64) -> String {
    link(
        &format!("shop#{number}"),
        &format!("https://github.com/acme/shop/pull/{number}"),
    )
}

fn row(pull: &str, state: &str) -> String {
    format!("| [ABC-12]({SITE}/ABC-12) | Adds the price | {pull} | {state} |")
}

fn shown(nodes: &[Value]) -> String {
    let cell = |node: &Value| adf::plain(node).trim().to_string();
    let lines: Vec<String> = nodes
        .iter()
        .flat_map(|node| match node["type"].as_str() {
            Some("heading") => vec![format!("## {}", cell(node))],
            Some("table") => node["content"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|one| {
                    let cells: Vec<String> = one["content"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(cell)
                        .collect();
                    cells.join(" | ")
                })
                .collect(),
            Some("bulletList" | "orderedList") => node["content"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|item| format!("- {}", cell(item)))
                .collect(),
            _ => vec![cell(node)],
        })
        .collect();
    lines.join("\n")
}

fn nodes(markdown: &str) -> Vec<Value> {
    adf::to_adf(markdown)["content"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

struct Case<'a> {
    name: &'a str,
    facts: StoryFacts,
    before: Option<StoryFacts>,
    comment: String,
    expected: Option<String>,
}

fn run(cases: Vec<Case>) {
    let known = known();
    for case in cases {
        let drawing = Drawing {
            facts: &case.facts,
            before: case.before.as_ref(),
            known: &known,
            make: false,
        };
        let input = nodes(&case.comment);
        let drawn = drawing.of(&input);
        match (&case.expected, &drawn) {
            (None, None) => {}
            (None, Some(got)) => panic!("{}: expected no change, got\n{}", case.name, shown(got)),
            (Some(want), None) => panic!(
                "{}: expected\n{}\nbut nothing changed",
                case.name,
                shown(&nodes(want))
            ),
            (Some(want), Some(got)) => {
                assert_eq!(shown(got), shown(&nodes(want)), "{}", case.name);
                assert_eq!(drawing.of(got), None, "{}: drawn twice", case.name);
            }
        }
    }
}

fn case(name: &str, facts: StoryFacts, comment: String, expected: Option<String>) -> Case<'_> {
    Case {
        name,
        facts,
        before: None,
        comment,
        expected,
    }
}

fn after(
    name: &str,
    (before, facts): (StoryFacts, StoryFacts),
    comment: String,
    expected: Option<String>,
) -> Case<'_> {
    Case {
        name,
        facts,
        before: Some(before),
        comment,
        expected,
    }
}

fn over_part(key: &str, over: bool) -> Part {
    part(key, "In Progress", "Me", true, over)
}

#[test]
fn a_lone_ticket_whose_pull_merged_loses_its_review_line() {
    let running = lone(
        mine("Done", true),
        vec![pull(
            "shop",
            7,
            "ABC-12",
            merged("abc1234", Dev::Waits),
            true,
        )],
    );
    let green = lone(
        mine("Done", true),
        vec![pull("shop", 7, "ABC-12", merged("abc1234", Dev::In), true)],
    );
    run(vec![
        case(
            "row 3, main running",
            running,
            doc(
                &row(&shop(7), "Open"),
                &format!("Review of {}.", shop(7)),
                "Nothing.",
            ),
            Some(doc(
                &row("shop#7", "Merged (abc1234)"),
                "Main's run of shop#7.",
                "Nothing.",
            )),
        ),
        case(
            "row 3, main green",
            green,
            doc(
                &row(&shop(7), "Merged (`abc1234`)"),
                &format!("- Main's run of {}.", shop(7)),
                "Nothing.",
            ),
            Some(doc(
                &row("shop#7", "Merged (abc1234), in dev"),
                "Nothing.",
                "Nothing.",
            )),
        ),
    ]);
}

#[test]
fn nothing_is_not_said_while_a_teammates_part_is_blocked() {
    let facts = story(
        vec![
            over_part("ABC-13", true),
            part("ABC-14", "Blocked", "Ana", false, false),
        ],
        vec![],
    );
    run(vec![case(
        "row 12",
        facts,
        doc("", "Nothing.", "Nothing."),
        Some(doc("", "ABC-14, Ana: Blocked.", "Nothing.")),
    )]);
}

#[test]
fn an_old_owner_and_status_in_a_line_are_swapped() {
    let facts = story(
        vec![
            over_part("ABC-13", false),
            part("ABC-14", "Blocked", "Ben", false, false),
        ],
        vec![],
    );
    let old = format!(
        "- [ABC-13]({SITE}/ABC-13): In Progress.\n- [ABC-14]({SITE}/ABC-14), Ana: In Progress."
    );
    run(vec![case(
        "row 2",
        facts,
        doc("", &old, "Nothing."),
        Some(doc(
            "",
            "- ABC-13: In Progress.\n- ABC-14, Ben: Blocked.",
            "Nothing.",
        )),
    )]);
}

#[test]
fn a_merged_pull_long_gone_is_known_by_its_note() {
    let facts = lone(
        mine("Done", true),
        vec![Pull {
            title: String::new(),
            ..pull("shop", 7, "ABC-12", merged("", Dev::Unknown), true)
        }],
    );
    run(vec![case(
        "row 6",
        facts,
        doc(
            &row(&shop(7), "Open"),
            &format!("- Review of {}.", shop(7)),
            "Nothing.",
        ),
        Some(doc(&row("shop#7", "Merged"), "Nothing.", "Nothing.")),
    )]);
}

#[test]
fn a_second_pull_after_a_reopen_gets_its_row_and_its_wait() {
    let facts = lone(
        mine("Reopened", false),
        vec![
            pull("shop", 7, "ABC-12", merged("abc1234", Dev::In), true),
            pull("shop", 9, "ABC-12", PullState::Open, true),
        ],
    );
    let new_row = "| ABC-12 | Adds it | shop#9 | Open |";
    run(vec![case(
        "row 8",
        facts,
        doc(
            &row(&shop(7), "Merged (`abc1234`), in dev"),
            "Nothing.",
            "Nothing.",
        ),
        Some(doc(
            &format!("{}\n{new_row}", row("shop#7", "Merged (abc1234), in dev")),
            "Review and merge of shop#9.",
            "Nothing.",
        )),
    )]);
}

#[test]
fn a_pull_of_another_repo_with_no_row_gets_one() {
    let facts = lone(
        mine("Done", true),
        vec![
            pull("api", 3, "ABC-12", merged("def5678", Dev::In), true),
            pull("shop", 7, "ABC-12", merged("abc1234", Dev::In), true),
        ],
    );
    run(vec![case(
        "row 11",
        facts,
        doc(
            &row(&shop(7), "Merged (`abc1234`), in dev"),
            "Nothing.",
            "Nothing.",
        ),
        Some(doc(
            &format!(
                "{}\n| ABC-12 | Adds it | api#3 | Merged (def5678), in dev |",
                row("shop#7", "Merged (abc1234), in dev")
            ),
            "Nothing.",
            "Nothing.",
        )),
    )]);
}

#[test]
fn a_review_line_of_a_merged_pull_goes_in_each_of_its_forms() {
    let merged_in = |number| pull("shop", number, "ABC-12", merged("abc1234", Dev::In), true);
    let facts = lone(mine("Done", true), vec![merged_in(7), merged_in(12)]);
    let rows = format!(
        "{}\n{}",
        row(&shop(7), "Merged (abc1234), in dev"),
        row(&shop(12), "Merged (abc1234), in dev")
    );
    let lines = format!(
        "- Review of {}\n- A review of shop#7.\n- review of PR 12\n- [ABC-12]({SITE}/ABC-12): Review on shop#7.",
        shop(7)
    );
    let two = lone(
        mine("Done", true),
        vec![
            merged_in(12),
            pull("api", 12, "ABC-12", merged("abc1234", Dev::In), true),
        ],
    );
    let two_rows = format!(
        "{}\n{}",
        row(&shop(12), "Merged (abc1234), in dev"),
        row(
            &link("api#12", "https://github.com/acme/api/pull/12"),
            "Merged (abc1234), in dev"
        )
    );
    run(vec![
        case(
            "three forms",
            facts,
            doc(&rows, &lines, "Nothing."),
            Some(doc(
                &format!(
                    "{}\n{}",
                    row("shop#7", "Merged (abc1234), in dev"),
                    row("shop#12", "Merged (abc1234), in dev")
                ),
                "Nothing.",
                "Nothing.",
            )),
        ),
        case(
            "a bare PR number of two pulls stays",
            two,
            doc(&two_rows, "- review of PR 12", "Nothing."),
            None,
        ),
    ]);
}

#[test]
fn a_line_we_do_not_know_stays() {
    let merged_in = lone(
        mine("Done", true),
        vec![pull("shop", 7, "ABC-12", merged("abc1234", Dev::In), true)],
    );
    let rows = row(&shop(7), "Merged (`abc1234`), in dev");
    let stacked = lone(
        mine("In Progress", false),
        vec![
            pull("shop", 7, "ABC-12", merged("abc1234", Dev::In), true),
            pull("shop", 9, "ABC-12", PullState::Open, true),
        ],
    );
    let stacked_rows = format!("{}\n{}", rows, row(&shop(9), "Open"));
    run(vec![
        case(
            "unknown",
            merged_in.clone(),
            doc(&rows, "- Needs the design team's answer first.", "Nothing."),
            None,
        ),
        case(
            "nothing without a dot",
            merged_in,
            doc(&rows, "Nothing", "Nothing."),
            None,
        ),
        case(
            "merges before an open pull",
            stacked,
            doc(
                &stacked_rows,
                &format!("- {} merges before {}", shop(7), shop(9)),
                "Nothing.",
            ),
            None,
        ),
    ]);
}

#[test]
fn a_line_naming_an_over_and_an_open_part_stays() {
    let facts = story(
        vec![over_part("ABC-13", true), over_part("ABC-14", false)],
        vec![],
    );
    let before = story(
        vec![over_part("ABC-13", false), over_part("ABC-14", false)],
        vec![],
    );
    let waiting = "- ABC-13 must land before ABC-14 can start.\n- ABC-14: In Progress.";
    run(vec![
        after(
            "names both",
            (before.clone(), facts.clone()),
            doc("", waiting, "Nothing."),
            None,
        ),
        case(
            "first draw keeps a line of an over part",
            facts,
            doc(
                "",
                "- ABC-13 must reach each environment.\n- ABC-14: In Progress.",
                "Nothing.",
            ),
            None,
        ),
    ]);
}

#[test]
fn not_changed_loses_a_line_only_at_the_edge_and_never_for_its_subject() {
    let before = story(vec![over_part("ABC-13", false)], vec![]);
    let now = story(vec![over_part("ABC-13", true)], vec![]);
    let line = "- Adds the price like ABC-13.";
    run(vec![
        after(
            "at the edge",
            (before.clone(), now.clone()),
            doc("", "Nothing.", line),
            Some(doc("", "Nothing.", "Nothing.")),
        ),
        after(
            "after the edge",
            (now.clone(), now.clone()),
            doc("", "Nothing.", line),
            None,
        ),
        after(
            "its key leads the line",
            (before, now),
            doc("", "Nothing.", "- ABC-13: the old route is left out."),
            None,
        ),
    ]);
}

#[test]
fn a_draft_adds_no_row_and_a_closed_pull_loses_its_review_line() {
    let draft = lone(
        mine("In Progress", false),
        vec![pull("shop", 7, "ABC-12", PullState::Draft, true)],
    );
    let closed = lone(
        mine("In Progress", false),
        vec![pull("shop", 7, "ABC-12", PullState::Closed, true)],
    );
    run(vec![
        case(
            "draft",
            draft,
            doc("", "Nothing.", "Nothing."),
            Some(doc("", "ABC-12: In Progress.", "Nothing.")),
        ),
        case(
            "closed",
            closed,
            doc(
                &row(&shop(7), "Open"),
                &format!("- Review and merge of {}.", shop(7)),
                "Nothing.",
            ),
            Some(doc(
                &row("shop#7", "Closed"),
                "- ABC-12: In Progress.",
                "Nothing.",
            )),
        ),
    ]);
}

#[test]
fn a_reopened_part_is_open() {
    let facts = lone(
        mine("Reopened", false),
        vec![pull("shop", 7, "ABC-12", merged("abc1234", Dev::In), true)],
    );
    run(vec![case(
        "reopened",
        facts,
        doc(
            &row(&shop(7), "Merged (`abc1234`), in dev"),
            "Nothing.",
            "Nothing.",
        ),
        Some(doc(
            &row("shop#7", "Merged (abc1234), in dev"),
            "ABC-12: Reopened.",
            "Nothing.",
        )),
    )]);
}

#[test]
fn a_state_cell_keeps_what_it_knows_and_what_a_person_wrote() {
    let waits = lone(
        mine("Done", true),
        vec![pull(
            "shop",
            7,
            "ABC-12",
            merged("abc1234", Dev::Waits),
            true,
        )],
    );
    let unknown = lone(
        mine("Done", true),
        vec![pull(
            "shop",
            7,
            "ABC-12",
            merged("abc1234", Dev::Unknown),
            true,
        )],
    );
    let in_dev = lone(
        mine("Done", true),
        vec![pull("shop", 7, "ABC-12", merged("abc1234", Dev::In), true)],
    );
    let no_sha = lone(
        mine("Done", true),
        vec![pull("shop", 7, "ABC-12", merged("", Dev::Unknown), true)],
    );
    let open = lone(
        mine("In Progress", false),
        vec![pull("shop", 7, "ABC-12", PullState::Open, true)],
    );
    let run_line = format!("- Main's run of {}.", shop(7));
    run(vec![
        case(
            "main red on the merge commit",
            waits,
            doc(&row(&shop(7), "Merged (`abc1234`)"), &run_line, "Nothing."),
            None,
        ),
        case(
            "in dev stays when the fact says nothing",
            unknown.clone(),
            doc(
                &row(&shop(7), "Merged (`abc1234`), in dev"),
                "Nothing.",
                "Nothing.",
            ),
            None,
        ),
        case(
            "a person's words",
            unknown,
            doc(
                &row(&shop(7), "Merged, waiting for the release train"),
                "Nothing.",
                "Nothing.",
            ),
            None,
        ),
        case(
            "in dev written before the sha is another order and stays",
            in_dev,
            doc(
                &row(&shop(7), "Merged, in dev (abc1234)"),
                "Nothing.",
                "Nothing.",
            ),
            None,
        ),
        case(
            "the sha stays",
            no_sha,
            doc(&row(&shop(7), "Merged (`abc1234`)"), "Nothing.", "Nothing."),
            None,
        ),
        case(
            "merged never goes back to open",
            open,
            doc(
                &row(&shop(7), "Merged (`abc1234`)"),
                &format!("- Review and merge of {}.", shop(7)),
                "Nothing.",
            ),
            None,
        ),
    ]);
}

#[test]
fn a_row_naming_two_pulls_stays() {
    let facts = lone(
        mine("In Progress", false),
        vec![
            pull("shop", 7, "ABC-12", merged("abc1234", Dev::In), true),
            pull("shop", 9, "ABC-12", PullState::Open, true),
        ],
    );
    let both = format!("{} and {}", shop(7), shop(9));
    run(vec![case(
        "two pulls in a row",
        facts,
        doc(
            &row(&both, "Open"),
            &format!("- Review and merge of {}.", shop(9)),
            "Nothing.",
        ),
        None,
    )]);
}

#[test]
fn a_wait_is_added_as_an_item_to_a_list_and_as_a_paragraph_to_a_paragraph() {
    let facts = story(
        vec![
            over_part("ABC-13", true),
            part("ABC-14", "Blocked", "Ana", false, false),
            part("ABC-15", "Open", "Ben", false, false),
        ],
        vec![],
    );
    let first = format!("[ABC-14]({SITE}/ABC-14), Ana: Blocked.");
    run(vec![
        case(
            "list",
            facts.clone(),
            doc("", &format!("- {first}"), "Nothing."),
            Some(doc(
                "",
                "- ABC-14, Ana: Blocked.\n- ABC-15, Ben: Open.",
                "Nothing.",
            )),
        ),
        case(
            "paragraph",
            facts,
            doc("", &first, "Nothing."),
            Some(doc(
                "",
                "ABC-14, Ana: Blocked.\n\nABC-15, Ben: Open.",
                "Nothing.",
            )),
        ),
    ]);
}

#[test]
fn a_comment_missing_a_table_or_a_heading_is_drawn_where_it_can_be() {
    let facts = lone(
        mine("In Progress", false),
        vec![pull("shop", 7, "ABC-12", PullState::Open, true)],
    );
    let no_table = "## Waiting on\nNothing.\n## Not changed\nNothing.".to_string();
    let no_waiting = format!("## Pull requests\n{HEAD}\n## Not changed\nNothing.");
    run(vec![
        case(
            "no table",
            facts.clone(),
            no_table,
            Some("## Waiting on\nReview and merge of shop#7.\n## Not changed\nNothing.".into()),
        ),
        case(
            "no waiting heading",
            facts,
            no_waiting,
            Some(format!(
                "## Pull requests\n{HEAD}\n| ABC-12 | Adds it | shop#7 | Open |\n## Not changed\nNothing."
            )),
        ),
    ]);
}

#[test]
fn the_wait_of_a_part_by_hand_and_of_a_part_with_nobody_on_it() {
    let hand = Part {
        by_hand: true,
        ..part("ABC-13", "In Progress", "Me", true, false)
    };
    let facts = story(vec![hand, part("ABC-14", "Open", "", false, false)], vec![]);
    run(vec![case(
        "by hand, nobody",
        facts,
        doc("", "Nothing.", "Nothing."),
        Some(doc(
            "",
            "A part by hand of ABC-13.\n\nABC-14, nobody: Open.",
            "Nothing.",
        )),
    )]);
}

#[test]
fn a_status_word_that_is_also_english_is_swapped_only_in_a_line_naming_one_open_part() {
    let facts = story(
        vec![part("ABC-13", "In Progress", "Me", true, false)],
        vec![],
    );
    run(vec![
        case(
            "names one open part",
            facts.clone(),
            doc("", &format!("- [ABC-13]({SITE}/ABC-13): Open."), "Nothing."),
            Some(doc("", "- ABC-13: In Progress.", "Nothing.")),
        ),
        case(
            "names no part",
            facts,
            doc(
                "",
                &format!(
                    "- Open questions to the design team.\n- [ABC-13]({SITE}/ABC-13): In Progress."
                ),
                "Nothing.",
            ),
            None,
        ),
    ]);
}

#[test]
fn a_table_with_its_columns_in_another_order_and_no_state_column() {
    let facts = lone(
        mine("In Progress", false),
        vec![pull("shop", 7, "ABC-12", PullState::Open, true)],
    );
    let comment = "## Pull requests\n| Pull request | Subtask |\n|---|---|\n| shop#1 | ABC-1 |\n## Waiting on\n- Review and merge of shop#7.";
    run(vec![case(
        "other order",
        facts,
        comment.into(),
        Some(
            "## Pull requests\n| Pull request | Subtask |\n| shop#1 | ABC-1 |\n| shop#7 | ABC-12 |\n## Waiting on\n- Review and merge of shop#7."
                .into(),
        ),
    )]);
}

#[test]
fn a_lone_ticket_with_no_pull_is_left_as_it_is() {
    let facts = lone(mine("In Progress", false), vec![]);
    run(vec![
        case(
            "nothing",
            facts.clone(),
            doc("", "Nothing.", "Nothing."),
            None,
        ),
        case(
            "a person's line",
            facts,
            doc("", "- Needs the design team first.", "Nothing."),
            None,
        ),
    ]);
}

#[test]
fn a_teammates_pull_gets_its_state_and_no_row() {
    let facts = story(
        vec![
            over_part("ABC-13", true),
            part("ABC-14", "In Review", "Ana", false, true),
        ],
        vec![
            pull("shop", 5, "ABC-14", PullState::Open, false),
            pull("shop", 6, "ABC-14", PullState::Open, false),
        ],
    );
    run(vec![case(
        "teammate",
        facts,
        doc(&row(&shop(5), "Unknown"), "Nothing.", "Nothing."),
        Some(doc(&row("shop#5", "Open"), "Nothing.", "Nothing.")),
    )]);
}

#[test]
fn a_pull_title_starting_with_a_block_marker_stays_valid_paragraph_text() {
    let mut pr = pull("shop", 9, "ABC-12", PullState::Open, true);
    pr.title = "ABC-12 - Adds the price".into();
    let facts = lone(mine("In Progress", false), vec![pr]);
    let known = known();
    let input = nodes(&doc("", "Nothing.", "Nothing."));
    let drawn = Drawing {
        facts: &facts,
        before: None,
        known: &known,
        make: false,
    }
    .of(&input)
    .expect("row added");
    let table = drawn
        .iter()
        .find(|node| node["type"] == "table")
        .expect("table");
    let what_cell = &table["content"][1]["content"][1];
    let para = &what_cell["content"][0];
    assert_eq!(para["type"], "paragraph");
    let children = para["content"].as_array().expect("paragraph content");
    assert!(
        children.iter().all(|node| node["type"] == "text"),
        "paragraph holds non-inline nodes: {para}"
    );
    assert_eq!(adf::plain(para).trim(), "- Adds the price");
}

fn headings() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec![
        "Summary",
        "Pull requests",
        "Waiting on",
        "Not changed",
        "For QA",
        "Differs",
    ])
}

proptest! {
    #[test]
    fn paragraphs_we_do_not_know_come_back_unchanged_and_in_order(
        heading in headings(),
        lines in prop::collection::vec("zz[a-z]{3,9}( [a-z]{3,9}){0,4}", 1..5),
    ) {
        let facts = lone(
            mine("Done", true),
            vec![pull("shop", 7, "ABC-12", merged("abc1234", Dev::In), true)],
        );
        let before = lone(mine("In Progress", false), facts.pulls.clone());
        let known = known();
        let body = lines.join("\n\n");
        let comment = format!("## {heading}\n{body}");
        let input = nodes(&comment);
        let drawing = Drawing { facts: &facts, before: Some(&before), known: &known, make: false };
        let drawn = drawing.of(&input);
        prop_assert!(drawn.is_none());
    }
}

#[test]
fn a_line_on_a_merged_pull_goes_only_when_it_says_nothing_but_review_words() {
    let merged_in = lone(
        mine("Done", true),
        vec![pull("shop", 7, "ABC-12", merged("abc1234", Dev::In), true)],
    );
    let rows = row(&shop(7), "Merged (`abc1234`), in dev");
    run(vec![
        case(
            "more than review words",
            merged_in.clone(),
            doc(
                &rows,
                &format!("- Review of {} by the design team.", shop(7)),
                "Nothing.",
            ),
            None,
        ),
        case(
            "no words at all",
            merged_in,
            doc(&rows, &format!("- {}.", shop(7)), "Nothing."),
            None,
        ),
    ]);
}

fn teammate_over() -> StoryFacts {
    story(
        vec![
            over_part("ABC-13", false),
            part("ABC-14", "Done", "Ana", false, true),
        ],
        vec![],
    )
}

#[test]
fn a_line_of_a_part_that_became_over_goes() {
    let before = story(
        vec![
            over_part("ABC-13", false),
            part("ABC-14", "In Progress", "Ana", false, false),
        ],
        vec![],
    );
    run(vec![after(
        "became over",
        (before, teammate_over()),
        doc(
            "",
            "- ABC-13: In Progress.\n- ABC-14 is with the design team.",
            "Nothing.",
        ),
        Some(doc("", "- ABC-13: In Progress.", "Nothing.")),
    )]);
}

#[test]
fn a_line_in_the_drawn_form_of_an_over_part_goes_only_with_a_known_status_and_person() {
    let kept = |line: &str| doc("", &format!("- ABC-13: In Progress.\n- {line}"), "Nothing.");
    let gone = || Some(doc("", "- ABC-13: In Progress.", "Nothing."));
    run(vec![
        case(
            "a known person",
            teammate_over(),
            kept("ABC-14, Ana: Blocked."),
            gone(),
        ),
        case(
            "nobody",
            teammate_over(),
            kept("ABC-14, nobody: Blocked."),
            gone(),
        ),
        case(
            "a person not known",
            teammate_over(),
            kept("ABC-14, Zed: Blocked."),
            None,
        ),
        case(
            "a status not known",
            teammate_over(),
            kept("ABC-14, Ana: Somewhere."),
            None,
        ),
    ]);
}

#[test]
fn a_line_naming_one_open_part_takes_its_current_status_and_owner() {
    let facts = story(
        vec![
            over_part("ABC-13", false),
            part("ABC-14", "Blocked", "Ben", false, false),
        ],
        vec![],
    );
    run(vec![case(
        "swapped in place",
        facts,
        doc(
            "",
            "- ABC-13: In Progress.\n- ABC-14 is In Progress with Ana, waiting for design.",
            "Nothing.",
        ),
        Some(doc(
            "",
            "- ABC-13: In Progress.\n- ABC-14 is Blocked with Ben, waiting for design.",
            "Nothing.",
        )),
    )]);
}

#[test]
fn a_wait_is_covered_only_by_a_line_naming_it_and_main_runs_never_by_other_words() {
    let running = lone(
        mine("Done", true),
        vec![pull(
            "shop",
            7,
            "ABC-12",
            merged("abc1234", Dev::Waits),
            true,
        )],
    );
    let rows = row(&shop(7), "Merged (`abc1234`)");
    run(vec![
        case(
            "a line naming nothing",
            teammate_over(),
            doc("", "Needs the design team's answer first.", "Nothing."),
            Some(doc(
                "",
                "Needs the design team's answer first.\n\nABC-13: In Progress.",
                "Nothing.",
            )),
        ),
        case(
            "other words on a running main",
            running,
            doc(&rows, &format!("{} waits on main.", shop(7)), "Nothing."),
            Some(doc(
                &row("shop#7", "Merged (abc1234)"),
                "shop#7 waits on main.\n\nMain's run of shop#7.",
                "Nothing.",
            )),
        ),
    ]);
}
