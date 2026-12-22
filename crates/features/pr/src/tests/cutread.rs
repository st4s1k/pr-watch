use super::*;

fn cut(number: u32, why: &str) -> CutRead {
    CutRead {
        pr: format!("orders#{number}").parse().unwrap(),
        why: why.into(),
    }
}

#[test]
fn a_cut_read_keeps_its_last_reason_until_a_check_reads_the_pr_whole() {
    let conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let why = |number: u32| CutRead::why_of(&conn, &format!("orders#{number}")).unwrap();
    cut(7, "HTTP 502").keep(&conn).unwrap();
    cut(7, "100 of 2100 nodes").keep(&conn).unwrap();
    cut(8, "HTTP 502").keep(&conn).unwrap();
    assert_eq!(why(7).as_deref(), Some("100 of 2100 nodes"));

    let whole = Picture {
        key: "orders#7".into(),
        ..Picture::default()
    };
    CutRead::forget_read_whole(&conn, &[whole]).unwrap();
    assert_eq!(why(7), None);
    assert_eq!(why(8).as_deref(), Some("HTTP 502"));
}
