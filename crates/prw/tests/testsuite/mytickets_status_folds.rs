//! My tickets' status folds (`dashboard/ui/mytickets/mytickets.js`): a fold opens by the server's `open` flag, and a
//! press flips it until the page reloads; the status lists in Settings keep their "no move" choice only when asked.
use std::path::Path;

fn source(path: &str) -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path),
    )
    .unwrap()
}

#[test]
fn a_fold_opens_by_the_servers_flag_and_a_press_flips_it() {
    let js = source("dashboard/ui/mytickets/mytickets.js");
    assert!(
        js.contains("const open = !!g.open !== flipped.has(g.id);"),
        "mytickets.js: a group is open when the server says so, flipped by your press"
    );
    assert!(
        js.contains("flipped.has(id) ? flipped.delete(id) : flipped.add(id)"),
        "mytickets.js: a press toggles the fold's id in the flipped set"
    );
    assert!(
        !js.contains("unfolded"),
        "mytickets.js: the closed-at-first set of opened folds is gone"
    );
}

#[test]
fn the_sample_has_a_status_fold_open_and_one_closed() {
    let js = source("dashboard/ui/mytickets/mytickets.js");
    assert!(
        js.contains(r#"id: "status:42:pending", title: "Pending""#)
            && js.contains("fold: true, open: true")
    );
    assert!(js.contains(r#"id: "status:42:closed", title: "Closed""#));
}
