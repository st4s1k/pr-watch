use prw_core::log;
use prw_store::caller::Caller;

use super::PrAutoSet;
use crate::sessionworld::{World, KEY};

#[test]
fn a_change_writes_one_settings_line_with_who_old_and_new() {
    let mut w = World::new("auto-line");
    w.watched();
    let by = Caller::of(&w.conn).by();
    w.ctx(|state_dir, _, _, ctx| {
        let on = PrAutoSet {
            key: KEY,
            author: "lena",
            mine: false,
        };
        on.set(ctx, state_dir, false).unwrap();
        on.set(ctx, state_dir, false).unwrap();
    });
    let said = std::fs::read_to_string(w.state_dir().log(log::SETTINGS)).unwrap();
    let ours: Vec<&str> = said
        .lines()
        .filter(|line| line.contains("Auto review for"))
        .collect();
    let line = format!("card switch: Auto review for {KEY}: on → off ({by})");
    assert_eq!(ours.len(), 1, "{said}");
    assert!(ours[0].ends_with(&line), "{said}");
}
