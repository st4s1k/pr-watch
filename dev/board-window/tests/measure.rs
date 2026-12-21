use prw_dev::cmds::measure::Measure;
use std::process::Command;

fn line(arg: &str) -> String {
    Measure::line(arg).unwrap()
}

#[test]
fn groups_far_apart_meet_the_ratio() {
    let a = "box:0,0,100,50;0,58,100,50";
    let b = "box:0,140,100,50;0,198,100,50";
    assert_eq!(
        line(&format!("{a}<>{b}")),
        format!("{a} <> {b}: between 32 px, inside 8 px, ratio 4.0, meets 2 (proximity)")
    );
}

#[test]
fn groups_close_together_read_as_one() {
    let a = "box:0,0,100,50;0,58,100,50";
    let b = "box:0,120,100,50;0,178,100,50";
    assert_eq!(
        line(&format!("{a}<>{b}")),
        format!(
            "{a} <> {b}: between 12 px, inside 8 px, ratio 1.5, under 2: the groups read as one"
        )
    );
}

#[test]
fn a_gap_across_both_axes_and_a_single_item_group() {
    let (a, b) = ("box:10,10,40,20;70,15,30,30", "box:200,300,60,22");
    assert_eq!(
        line(&format!("{a}<>{b}")),
        format!("{a} <> {b}: between 274 px, inside 20 px, ratio 13.7, meets 2 (proximity)")
    );
}

#[test]
fn touching_items_give_an_infinite_ratio() {
    let (a, b) = ("box:0,0,50,50;50,0,50,50", "box:0,70,100,50");
    assert_eq!(
        line(&format!("{a}<>{b}")),
        format!("{a} <> {b}: between 20 px, inside 0 px, ratio inf, meets 2 (proximity)")
    );
}

#[test]
fn two_single_item_groups_have_no_inside_gap() {
    let (a, b) = ("box:0,0,100,50", "box:0,80,100,50");
    assert_eq!(
        line(&format!("{a}<>{b}")),
        format!("{a} <> {b}: between 30 px; no inside gap: a group needs two items")
    );
}

#[test]
fn a_pointer_pair_gives_distance_target_and_bits() {
    assert_eq!(
        line("box:0,0,20,20=>box:100,0,30,30"),
        "box:0,0,20,20 => box:100,0,30,30: 105 px, target 30x30 px, ID 2.2 bits, meets 24 px"
    );
    assert_eq!(
        line("box:0,0,20,20=>box:100,0,20,10"),
        "box:0,0,20,20 => box:100,0,20,10: 100 px, target 20x10 px, ID 3.5 bits, under 24 px: check the spacing exception"
    );
}

#[test]
fn bad_input_is_an_error() {
    assert_eq!(
        Measure::line("box:0,0,100<>box:0,80,100,50")
            .unwrap_err()
            .to_string(),
        "a box is x,y,w,h, items split by ';': box:0,0,100"
    );
    assert!(Measure::line("box:0,0,-1,5<>box:0,80,100,50").is_err());
    assert!(Measure::line("box:0,0,1,1").is_err());
    assert!(Measure::line("box:0,0,1,1;2,2,1,1=>box:5,5,1,1").is_err());
}

#[test]
fn the_command_exits_2_on_usage_and_0_on_boxes() {
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_prw-dev"))
            .args(["run", "measure"])
            .args(args)
            .output()
            .unwrap()
    };
    assert_eq!(run(&[]).status.code(), Some(2));
    let bad = run(&["box:0,0,100<>box:0,80,100,50"]);
    assert_eq!(bad.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad.stderr)
        .contains("a box is x,y,w,h, items split by ';': box:0,0,100"));
    let ok = run(&["box:0,0,20,20=>box:100,0,30,30"]);
    assert_eq!(ok.status.code(), Some(0));
}
