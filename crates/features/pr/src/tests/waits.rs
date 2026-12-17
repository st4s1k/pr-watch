use super::*;

fn kept(conn: &Db, number: u32, branch: &str, base: &str) -> Picture {
    let picture = Picture {
        key: format!("orders#{number}"),
        mine: true,
        branch: branch.into(),
        base: base.into(),
        main: "main".into(),
        ..Picture::default()
    };
    keep::Keep::on(conn)
        .put_picture(
            PR,
            &picture.key,
            0,
            &serde_json::to_string(&picture).unwrap(),
        )
        .unwrap();
    picture
}

#[test]
fn a_hold_reaches_the_pr_above_and_no_pr_into_main_below_a_release() {
    let mut conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let mark = Mark {
        who: "Ann".into(),
        ..Mark::default()
    };
    let fix = kept(&conn, 1, "ORD-1", "main");
    let release = kept(&conn, 3, "main", "production");
    mark.put(&mut conn, &release.key).unwrap();
    assert_eq!(Held::of(&conn, &fix).unwrap(), None);
    let above = kept(&conn, 2, "ORD-2", "ORD-1");
    mark.put(&mut conn, &fix.key).unwrap();
    let held = Held::of(&conn, &above).unwrap().unwrap();
    assert_eq!(held.text, "held: waits for Ann");
}
