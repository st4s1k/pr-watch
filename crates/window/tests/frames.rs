use std::time::Duration;

use prw_core::spans::Spans;
use prw_types::statedir::StateDir;
use prw_window::frames::Frames;

#[test]
fn a_slow_frame_writes_one_line() {
    let dir = std::env::temp_dir().join(format!("prw-frames-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let ((), lines) = Spans::caught(&StateDir::new(&dir), || {
        Frames::after(Duration::from_millis(15));
        Frames::after(Duration::from_millis(23));
    });
    assert_eq!(lines.len(), 1, "only the frame of 16 ms or more is written");
    assert_eq!(lines[0]["span"], "window.frame");
    assert_eq!(lines[0]["ms"], 23.0);
}

#[test]
fn the_wait_between_logic_and_drawing_is_not_a_slow_frame() {
    let dir = std::env::temp_dir().join(format!("prw-frames-gap-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let ((), lines) = Spans::caught(&StateDir::new(&dir), || {
        let mut frames = Frames::default();
        frames.begin();
        frames.pause();
        std::thread::sleep(Duration::from_millis(40));
        frames.resume();
        frames.end();
    });
    assert!(lines.is_empty(), "the wait is not work: {lines:?}");
}
