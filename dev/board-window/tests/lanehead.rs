// The lane pill names the step the lane is on (the maintainer, 2026-10-31): "Building · since 05:51", "Checking · cargo",
// "Pushing", "Releasing v1.270.0". Edits of the saved read's Tools flight; no window opens.
use board_window::lanehead::step;
use board_window::saved;
use serde_json::{json, Value};

/// The saved Tools flight with its stages' states (and the Check's or Release's step) set
fn flight(states: [&str; 4], step: Option<(usize, &str)>) -> Value {
    let mut f = saved()["tools"]["flight"].clone();
    for (i, s) in states.iter().enumerate() {
        f["stages"][i]["state"] = json!(s);
    }
    if let Some((i, s)) = step {
        f["stages"][i]["step"] = json!(s);
    }
    f
}

#[test]
fn building_shows_since() {
    let f = flight(["running", "waits", "waits", "waits"], None);
    assert_eq!(step(&f).as_deref(), Some("Building · since 05:51"));
    let mut bare = f.clone();
    bare["since"] = json!("");
    assert_eq!(step(&bare).as_deref(), Some("Building"));
}

#[test]
fn a_check_on_cargo() {
    let f = flight(["done", "running", "waits", "waits"], Some((1, "cargo")));
    assert_eq!(step(&f).as_deref(), Some("Checking · cargo"));
    let between = flight(["done", "running", "waits", "waits"], Some((1, "")));
    assert_eq!(step(&between).as_deref(), Some("Checking"));
}

#[test]
fn a_push() {
    let mut f = flight(["done", "done", "running", "waits"], None);
    f["stages"][2]["name"] = json!("Push");
    assert_eq!(step(&f).as_deref(), Some("Pushing"));
}

#[test]
fn a_release() {
    let mut f = flight(["done", "done", "done", "running"], Some((3, "v1.270.0")));
    f["stages"][2]["name"] = json!("Push");
    f["stages"][3]["name"] = json!("Release");
    assert_eq!(step(&f).as_deref(), Some("Releasing v1.270.0"));
}

#[test]
fn nothing_running_names_no_step() {
    let f = flight(["done", "done", "done", "waits"], None);
    assert_eq!(step(&f), None);
    assert_eq!(step(&Value::Null), None);
}
