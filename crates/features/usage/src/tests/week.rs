use super::*;

fn pass(kind: &str, began: i64) -> Pass {
    Pass {
        kind: kind.into(),
        claude: String::new(),
        began,
        live: false,
        ended: None,
    }
}

#[test]
fn a_week_counts_the_passes_begun_in_it_by_kind_with_no_log_not_kept() {
    let now = 30 * 86_400;
    let passes = [
        pass("fix", now - 3600),
        pass("review", now - 7200),
        pass("review", now - 8 * 86_400), // before the week
        pass("review", now - 60),
    ];
    let lines = Group::lines(&passes, &[], now);
    let kinds: Vec<(&str, u64)> = lines
        .iter()
        .map(|line| {
            (
                line["kind"].as_str().unwrap(),
                line["passes"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(kinds, [("review", 2), ("fix", 1)]);
    assert_eq!(lines[0]["model"], NOT_KEPT);
    assert_eq!(
        (lines[0]["units"].clone(), lines[0]["share"].clone()),
        (Value::Null, Value::Null)
    );
}
