use prw_core::session::Kind;
use prw_store::store;
use prw_types::fresh_dir;

use crate::options::Job;

use super::*;

fn errors(state_dir: &StateDir) -> Vec<Record> {
    let conn = store::open(&state_dir.db()).unwrap();
    Record::list(&conn, true).unwrap()
}

fn job(kind: Kind) -> Job<'static> {
    Job {
        kind,
        repo: "orders",
        ..Job::default()
    }
}

#[test]
fn a_list_that_cannot_be_read_is_one_error_until_a_start_reads_it() {
    let folder = fresh_dir("prw-listfault");
    let state_dir = StateDir::new(&folder);
    for skill in ["prw-pr-fix", "prw-pr-implement", "prw-pr-review"] {
        let at = state_dir.session_skills().join("skills").join(skill);
        std::fs::create_dir_all(&at).unwrap();
        std::fs::write(at.join("SKILL.md"), format!("---\nname: {skill}\n---\n")).unwrap();
    }
    let list = state_dir.join("instructions").join("list.json");
    std::fs::create_dir_all(list.parent().unwrap()).unwrap();
    std::fs::write(&list, "{").unwrap();

    for kind in [Kind::Fix, Kind::Plan, Kind::Fix] {
        job(kind).page(&state_dir).unwrap_err();
    }
    job(Kind::Review).ready(&state_dir).unwrap_err();
    assert_eq!(job(Kind::Chat).page(&state_dir).unwrap(), None);

    let told = errors(&state_dir);
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].severity, "error");
    assert_eq!(
        told[0].message,
        "Your instructions cannot be read, so no session starts"
    );
    let detail = told[0].detail.clone().unwrap();
    assert!(
        detail.starts_with(&format!("{}: EOF", list.display())),
        "{detail}"
    );
    assert_eq!(told[0].recovered_at, None, "a chat reads no list");

    std::fs::write(&list, r#"{"items": []}"#).unwrap();
    job(Kind::Plan).page(&state_dir).unwrap();

    let told = errors(&state_dir);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].recovered_at.is_some());
    let _ = std::fs::remove_dir_all(folder);
}
