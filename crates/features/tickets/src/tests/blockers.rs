use super::*;

fn one(word: &str, key: &str, status: &str) -> Value {
    json!({"key": key, "word": word, "status": status, "url": format!("https://jira.example.test/browse/{key}")})
}

fn jira(list: &[Value]) -> Value {
    Blockers {
        list,
        prefix: "Jira: ",
        status_with_more: false,
    }
    .line()
    .expect("a line")
}

#[test]
fn one_blocker_names_its_key_and_its_status() {
    let line = jira(&[one("blocked by", "PRJ-9", "Blocked")]);
    assert_eq!(line["text"], "Jira: blocked by PRJ-9 · Blocked");
    assert_eq!(
        (&line["lead"], &line["key"], &line["rest"]),
        (
            &json!("Jira: blocked by "),
            &json!("PRJ-9"),
            &json!(" · Blocked")
        )
    );
    assert_eq!(line["url"], "https://jira.example.test/browse/PRJ-9");
    assert_eq!(line["hover"], "", "one blocker is all on its line");
}

#[test]
fn several_blockers_cut_to_one_and_a_count() {
    let line = jira(&[
        one("blocked by", "PRJ-9", "Blocked"),
        one("blocked by", "PRJ-10", "In Progress"),
        one("depends on", "PRJ-11", "Testing"),
        one("depends on", "PRJ-12", "To Do"),
    ]);
    assert_eq!(line["text"], "Jira: blocked by PRJ-9 and 3 more");
    assert_eq!(
        line["hover"],
        "blocked by PRJ-9 · Blocked\nblocked by PRJ-10 · In Progress\ndepends on PRJ-11 · Testing\ndepends on PRJ-12 · To Do"
    );
}

#[test]
fn the_first_status_stays_before_the_count_when_asked() {
    let list = [
        one("Merge after", "PRJ-9", "Testing"),
        one("Merge after", "PRJ-10", ""),
    ];
    let line = Blockers {
        list: &list,
        prefix: "",
        status_with_more: true,
    }
    .line()
    .expect("a line");
    assert_eq!(line["text"], "Merge after PRJ-9 · Testing and 1 more");
    assert_eq!(
        line["hover"],
        "Merge after PRJ-9 · Testing\nMerge after PRJ-10 · status unknown"
    );
}

#[test]
fn an_unread_status_says_unknown() {
    let line = jira(&[one("depends on", "PRJ-9", "")]);
    assert_eq!(line["text"], "Jira: depends on PRJ-9 · status unknown");
}

#[test]
fn no_blocker_gives_no_line() {
    let none = Blockers {
        list: &[],
        prefix: "Jira: ",
        status_with_more: false,
    }
    .line();
    assert_eq!(none, None);
}
