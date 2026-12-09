use prw_store::registry::Registry;
use prw_store::store;
use prw_types::statedir::StateDir;

use super::*;

const PR_KEY: &str = "acme-orders#171";

fn lines_of(name: &str, table: &Value) -> Vec<String> {
    let dir = std::env::temp_dir().join(format!("prw-rv-criteria-{}-{name}", std::process::id()));
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    crate::register(&mut reg);
    let state_dir = StateDir::new(&dir);
    let mut ctx = Ctx {
        conn: &mut conn,
        state_dir: &state_dir,
        reg: &reg,
        now: 1_000_000,
        auto_work: prw_store::check::AutoWork {
            fix: true,
            push: true,
        },
        auto_branch: prw_store::check::AutoBranch {
            merge: false,
            rebase: false,
        },
    };
    Criteria::keep_table(&mut ctx, PR_KEY, table).unwrap();
    let lines = Criteria::start_lines(&ctx, PR_KEY, "ORD-5", false);
    drop(std::fs::remove_dir_all(&dir));
    lines
}

#[test]
fn a_recheck_s_criteria_line_names_no_head_of_its_own() {
    let lines = lines_of(
        "rows",
        &json!({"ticket": "ORD-5", "head": "64b81be2d1a6b71369b479a62d71bc8173392743",
            "acs_from": "Acceptance criteria", "acs_key": "ORD-5",
            "acs": [{"ac": "1", "verdict": "met", "says": "A cap is refused"}]}),
    );
    assert!(lines.iter().all(|line| !line.contains("64b81be")));
    assert!(lines[0].starts_with("criteria (Acceptance criteria) (ac, verdict, what it asks)"));
    assert_eq!(lines[1], "  AC 1 met A cap is refused");
}

#[test]
fn a_table_with_no_criteria_names_no_head_either() {
    let lines = lines_of(
        "none",
        &json!({"ticket": "ORD-5", "head": "64b81be2d1a6b71369b479a62d71bc8173392743",
            "noCriteria": true, "acs_from": ""}),
    );
    assert_eq!(
        lines,
        ["criteria: none in ORD-5 or its parent: review against the description"]
    );
}
