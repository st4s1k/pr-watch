use tokio::sync::mpsc::channel;

use super::*;

#[test]
fn a_viewer_too_slow_for_its_frames_is_let_go_so_it_attaches_again() {
    let (slow, _slow_frames) = channel::<Frame>(1);
    let (quick, mut quick_frames) = channel::<Frame>(2);
    let mut watchers = vec![(1, slow), (2, quick)];

    tell_each(&mut watchers, &Frame::new(Kind::Output, "a"));
    tell_each(&mut watchers, &Frame::new(Kind::Output, "b"));

    let left: Vec<u64> = watchers.iter().map(|(id, _)| *id).collect();
    assert_eq!(left, vec![2]);
    assert_eq!(quick_frames.try_recv().unwrap().body, b"a");
    assert_eq!(quick_frames.try_recv().unwrap().body, b"b");
}
