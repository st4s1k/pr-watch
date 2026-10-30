// board-window <tools folder>: the dev board's window (`run-queue.sh board-window` starts it). It reads the board with
// `run-queue.sh progress --peek --json --kept` (live.rs; git fetch and the usage call run beside it, slow.rs), runs
// every button as a run-queue.sh command (run.rs), and keeps its pid in state/board-window.pid while it runs, so a
// second /devboard knows it is open.
use board_window::{live, slow, Board, Shell};
use std::path::PathBuf;
use std::sync::Arc;

fn main() -> eframe::Result {
    let Some(tools) = std::env::args().nth(1).map(PathBuf::from) else {
        eprintln!("usage: board-window <tools folder>");
        std::process::exit(2);
    };
    let pid_file = tools.join("state").join("board-window.pid");
    let _ = std::fs::create_dir_all(tools.join("state"));
    let _ = std::fs::write(&pid_file, std::process::id().to_string());
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("pr-watch dev")
            .with_inner_size([1100.0, 900.0]),
        ..Default::default()
    };
    let shell = Arc::new(Shell {
        tools: tools.clone(),
    });
    let result = eframe::run_native(
        "pr-watch dev",
        options,
        Box::new(move |cc| {
            let mut live = live::start(&tools, Some(cc.egui_ctx.clone()));
            live.slow = Some(slow::start(&tools, slow::Calls::of(&tools), live.wake.clone()));
            // the window opens at once, saying it reads; the first reading fills it in
            let mut board = Board::running(serde_json::Value::Null, shell);
            board.follow(live);
            if let Some(s) = cc.storage {
                board.restore(s);
            }
            Ok(Box::new(board))
        }),
    );
    let _ = std::fs::remove_file(&pid_file);
    result
}
