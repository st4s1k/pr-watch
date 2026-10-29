// The board in a window of its own, from the saved read: `cargo run --example show` in dev/board-window. Its buttons
// only record their press.
use board_window::{saved, Board};

fn main() -> eframe::Result {
    let read = saved();
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("pr-watch dev")
            .with_inner_size([1100.0, 900.0]),
        ..Default::default()
    };
    eframe::run_native(
        "pr-watch dev",
        options,
        Box::new(|_| Ok(Box::new(Board::new(read)))),
    )
}
