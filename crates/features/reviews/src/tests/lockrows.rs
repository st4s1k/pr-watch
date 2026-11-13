use super::*;

fn all(state: &'static str) -> Vec<(&'static str, Option<&'static str>)> {
    vec![(state, None); STEPS.len()]
}

fn source(name: &str, sha: &str, error: Option<&str>) -> Source {
    Source {
        name: name.into(),
        kind: Kind::Git,
        sha: sha.into(),
        error: error.map(str::to_string),
        web: None,
    }
}

#[test]
fn an_item_says_each_step() {
    let mut states = all("next");
    states[1] = ("skipped", Some("no ticket"));
    let said = how(&states, &[], true);
    assert!(said.starts_with(
        "<details open><summary><b>How this review works</b></summary>\n\n1. **Lock** · holds"
    ));
    assert!(said.ends_with("</details>"), "{said}");
    assert!(
        said.contains("\n2. **Ticket** · skipped (no ticket).\n"),
        "{said}"
    );
    assert!(said.contains("\n3. **Code** · reads"), "{said}");
    assert!(
            said.contains(
                "\n6. **Verdict** · gives its verdict, says what it did not check, and takes the lock off.\n"
            ),
            "{said}"
        );
    assert!(!said.contains('$'), "no math: {said}");
}

#[test]
fn a_skipped_step_with_no_reason_still_says_skipped() {
    let mut states = all("next");
    states[4] = ("skipped", None);
    assert!(how(&states, &[], true).contains("5. **Comments** · skipped."));
}

fn on_github(mut repo: Source) -> Source {
    repo.web = Some("https://github.com/o/r".into());
    repo
}

#[test]
fn ticket_lines_show_only_when_ticket_ran() {
    let full = |sha: &str| format!("{sha}{}", "0".repeat(40 - sha.len()));
    let repos = [
        on_github(source("architecture", &full("a1b2c3d"), None)),
        source("platform library", &full("4e5f6a7"), None),
    ];
    let mut states = all("next");
    states[1] = ("done", None);
    let said = how(&states, &repos, true);
    let list = said.split("\n\n").nth(1).unwrap();
    assert_eq!(
            list.split("\n3. ").next().unwrap().split("\n2. ").nth(1).unwrap(),
            format!(
                "**Ticket** · {}\n   {READS}\n   Reference repos, at their latest main:\n   - architecture at [a1b2c3d](https://github.com/o/r/commit/{})\n   - platform library at 4e5f6a7",
                HOW[1],
                full("a1b2c3d")
            )
        );
    for state in ["next", "skipped"] {
        states[1] = (state, None);
        let said = how(&states, &repos, true);
        assert!(!said.contains("Reads decision records"), "{state}: {said}");
        assert!(!said.contains("Reference repos"), "{state}: {said}");
    }
    for state in ["now", "waits"] {
        states[1] = (state, None);
        assert!(how(&states, &repos, true).contains("Reads decision records"));
    }
    states[1] = ("done", None);
    assert!(how(&states, &[], true).contains("No reference repos set"));
}

#[test]
fn a_docs_folder_says_docs_and_its_hash_with_no_link() {
    let docs = Source {
        kind: Kind::Docs,
        web: Some("https://github.com/o/r".into()),
        ..source("team-notes", "3fa91c2000000000", None)
    };
    let repos = [on_github(source("architecture", "a1b2c3d0000", None)), docs];
    let mut states = all("next");
    states[1] = ("done", None);
    let said = how(&states, &repos, true);
    assert!(
            said.contains("\n   - architecture at [a1b2c3d](https://github.com/o/r/commit/a1b2c3d0000)\n   - team-notes docs 3fa91c2"),
            "{said}"
        );
    assert!(!said.contains("3fa91c2]("), "no link: {said}");
}

#[test]
fn a_failed_fetch_is_one_list_line_with_its_words() {
    let failed = [
        on_github(source(
            "architecture",
            &"a1b2c3d".repeat(6)[..40],
            Some("no access to origin"),
        )),
        source("platform library", "", Some("x")),
        source("tools", "", None),
    ];
    let mut states = all("next");
    states[1] = ("done", None);
    let said = how(&states, &failed, true);
    assert!(said.contains("\n   - architecture not fetched (no access to origin), reads [a1b2c3d](https://github.com/o/r/commit/a1b2c3d"), "{said}");
    assert!(
        said.contains("\n   - platform library not fetched (x)\n   - tools not fetched\n"),
        "{said}"
    );
}
