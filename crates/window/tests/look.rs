// The window's picture, drawn headless by egui_kittest. With `PRW_PICTURES=<folder>` it writes `frame.png` there: the
// default layout, three panes docked, one split and one tabbed. Without it nothing is drawn, so a plain test run opens
// no GPU and writes nothing. Dark only: Spring Night is the one theme until the themes come.
use egui_kittest::Harness;
use prw_window::app::App;
use prw_window::prw::Prw;
use prw_window::window::Window;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

/// A `prw` that is never asked
struct Quiet;

impl Prw for Quiet {
    fn check_now(&self) -> Receiver<String> {
        mpsc::channel().1
    }
}

#[test]
fn frame_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("look-layout.json");
    let _ = std::fs::remove_file(&layout);
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1600.0, 900.0))
        .with_context_setup(Window::setup)
        .build_eframe(|_cc| App::new(layout, Box::new(Quiet)));
    harness.run();
    let image = harness.render().expect("draw the window");
    std::fs::create_dir_all(&folder).unwrap();
    image.save(Path::new(&folder).join("frame.png")).unwrap();
}
