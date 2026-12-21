use serde_json::json;

use prw_types::PrNumber;

use super::Line;
use crate::rules::pull::Pull;
use crate::rules::pullref::PullRef;
use crate::rules::storyfacts::StoryFacts;

fn line(text: &str) -> Line {
    Line::of(&json!({
        "type": "paragraph",
        "content": [{"type": "text", "text": text}]
    }))
}

#[test]
fn a_ticket_key_is_a_capital_led_project_of_capitals_and_digits_then_a_number() {
    let said = line("See ABC-13, aBC-14, a-15, web-2, ABC-x and X2-9.");
    assert_eq!(said.keys(), vec!["ABC-13", "X2-9"]);
}

#[test]
fn a_line_reads_its_written_text_without_the_space_around_it() {
    assert_eq!(line("  Waiting on ABC-13.  ").text(), "Waiting on ABC-13.");
}

fn story_with_pull_seven() -> StoryFacts {
    StoryFacts {
        key: "ABC-12".into(),
        pulls: vec![Pull {
            repo: "shop".into(),
            number: PrNumber::new(7),
            ticket: "ABC-13".into(),
            ..Pull::default()
        }],
        ..StoryFacts::default()
    }
}

#[test]
fn pr_and_a_number_names_the_story_pull_of_that_number() {
    let facts = story_with_pull_seven();
    assert_eq!(
        line("Waiting on pr 7.").refs(&facts),
        vec![PullRef::Pull(0)]
    );
    assert_eq!(
        line("Waiting on pr 8.").refs(&facts),
        vec![PullRef::Other("#8".into())]
    );
}

#[test]
fn only_pr_followed_by_a_number_names_a_pull() {
    let facts = story_with_pull_seven();
    assert_eq!(line("The pr is in step 7.").refs(&facts), Vec::new());
}

#[test]
fn a_line_reads_every_pull_it_names_after_pr_and_a_number() {
    let facts = StoryFacts::default();
    assert_eq!(
        line("It waits on pr 7, shop#9 too.").refs(&facts),
        vec![PullRef::Other("#7".into()), PullRef::Other("shop#9".into())]
    );
}

#[test]
fn the_words_left_are_the_line_without_its_keys_pulls_and_numbers() {
    assert_eq!(
        line("It waits on pr 7 here, shop#9, ABC-13 and step 2.").words_left(),
        vec!["it", "waits", "on", "here", "and", "step"]
    );
}
