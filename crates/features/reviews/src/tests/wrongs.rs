use super::*;

fn resolved(id: &str) -> Resolved {
    Resolved {
        id: id.into(),
        ..Default::default()
    }
}

fn mark(head: &str, seen: &[&str]) -> Mark {
    Mark {
        head: head.parse().ok(),
        resolved: seen.iter().map(std::string::ToString::to_string).collect(),
        ..Default::default()
    }
}

#[test]
fn a_thread_resolved_on_the_same_head_is_wrong_once() {
    let now = [resolved("a"), resolved("b")];
    let first = Wrongs::resolved_unchanged(&mark("aaaa001", &[]), "aaaa001", &now);
    assert_eq!(first.len(), 2);
    let second = Wrongs::resolved_unchanged(&mark("aaaa001", &["a", "b"]), "aaaa001", &now);
    assert!(second.is_empty(), "a second pass over it adds none");
}

#[test]
fn a_thread_resolved_after_a_new_head_or_before_any_pass_is_not_wrong() {
    let now = [resolved("a")];
    assert_eq!(
        Wrongs::resolved_unchanged(&mark("aaaa001", &[]), "bbbb002", &now),
        Vec::<&prw_pr::picture::Resolved>::new()
    );
    assert_eq!(
        Wrongs::resolved_unchanged(&mark("", &[]), "bbbb002", &now),
        Vec::<&prw_pr::picture::Resolved>::new()
    );
}

#[test]
fn the_seed_takes_each_withdrawn_note_with_its_pr() {
    assert_eq!(
        Wrongs::pr_named("- `minimumAge` null: finding 2 of PR 233, withdrawn by the author"),
        "233"
    );
    assert_eq!(Wrongs::pr_named("- Finding 1 withdrawn by the author"), "");
}

#[test]
fn wrong_add_and_seed_redact_secrets_in_persisted_findings() {
    let dir = prw_types::fresh_dir("prw-wrongs-redact");
    let state_dir = StateDir::new(&dir);
    let tickets_dir = dir.join("tickets").join("T-1");
    fs::create_dir_all(&tickets_dir).unwrap();

    let atctt = concat!("ATCTT", "3xFfGF0aBcDeFgHiJkLmNoPqR==");
    let gh_tok = concat!("ghp_", "abcdefghijklmnopqrstuvwx");
    fs::write(
        tickets_dir.join("WORK.md"),
        format!("- Finding 1 of PR 42 saw {atctt}, withdrawn by the author\n"),
    )
    .unwrap();
    fs::write(
        state_dir.config(),
        json!({"tickets_dir": dir.join("tickets").to_string_lossy()}).to_string(),
    )
    .unwrap();

    let conn = prw_store::store::open(&state_dir.join("state.db")).unwrap();
    Wrong {
        pr: "42",
        head: "aaaa001",
        finding: &format!("token {gh_tok} in header"),
        how: "not relevant",
    }
    .add(&conn, 1_800_000_000);

    let saved = fs::read_to_string(state_dir.join(FILE)).unwrap();
    assert!(!saved.contains(atctt), "{saved}");
    assert!(!saved.contains(gh_tok), "{saved}");
    let rows: Vec<serde_json::Value> = saved
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(rows.len(), 2, "{saved}");
    assert!(
        rows[0]["finding"].as_str().unwrap().contains("<secret>"),
        "{}",
        rows[0]
    );
    assert_eq!(rows[1]["finding"], "token <secret> in header");
}
