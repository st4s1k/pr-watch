// board-window <tools folder>: the dev board's window (`run-queue.sh board-window` starts it). It reads the board with
// `run-queue.sh progress --peek --json --kept` (live.rs; git fetch and the usage call run beside it, slow.rs), runs
// every button as a run-queue.sh command (run.rs), and keeps its pid in state/board-window.pid while it runs, so a
// second /devboard knows it is open. The optional second argument is the place "x,y,w,h" an old window hands over when it
// restarts (restart.rs); the pid file is removed at the end only while it holds this window's pid.
use board_window::{live, restart, slow, Board, Shell};
use eframe::egui::ViewportCommand;
use std::path::PathBuf;
use std::sync::Arc;

fn main() -> eframe::Result {
    let Some(tools) = std::env::args().nth(1).map(PathBuf::from) else {
        eprintln!("usage: board-window <tools folder>");
        std::process::exit(2);
    };
    let place = restart::handed(std::env::args().nth(2).as_deref());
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
            if let Some((at, size)) = place {
                // saved window settings win over NativeOptions, so the old window's place is a command
                cc.egui_ctx.send_viewport_cmd(ViewportCommand::OuterPosition(at));
                cc.egui_ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
            }
            // the window opens at once, saying it reads; the first reading fills it in
            let mut board = Board::running(serde_json::Value::Null, shell);
            let mut live = live::start(&tools, Some(cc.egui_ctx.clone()));
            let newer = board.restart.newer.clone();
            live.slow = Some(slow::start(&tools, slow::Calls::of(&tools), live.wake.clone(), newer));
            board.follow(live);
            if let Some(s) = cc.storage {
                board.restore(s);
            }
            Ok(Box::new(board))
        }),
    );
    restart::let_go(&pid_file, std::process::id());
    result
}
