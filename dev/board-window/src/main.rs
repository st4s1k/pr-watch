// prw-dev <tools folder>: the dev board's window (`prw-dev run prw-dev` starts it). It reads the board itself, from
// the files (live.rs and reader/; git fetch and the usage call run beside it, slow.rs), runs every button as a `prw-dev run`
// command, or in Rust itself for the ones moved (run.rs, cmds/), and keeps its pid in state/prw-dev.pid while it runs. `prw-dev progress
// <tools> [flags]` is /progress, no window (progress/); `prw-dev run <command>` is one of the devboard's own commands, no window (cmds/); `prw-dev app` and `prw-dev open` install or open the app (bundle.rs); `prw-dev settle ...` is /settle's save and the clear flag its mod reads (settle.rs). The lock in state/prw-dev.lock (once.rs), not the pid file, keeps it to one window: a second
// start opens nothing and brings this one to the front. The optional second argument is the place "x,y,w,h" (or the word "restart") an old window
// hands over when it restarts (restart.rs); the pid file is removed at the end only while it holds this window's pid.
use prw_dev::cmds::devhome::DevHome;
use eframe::egui::ViewportCommand;
use prw_dev::{dockpath::DockPath, live, once, restart, slow, Board, Shell};
use std::path::PathBuf;
use std::sync::Arc;

const USAGE: &str = "usage: prw-dev <tools folder> | tray  (the commands: prw-dev run help)"; // what a wrong call, help and --help print

fn main() -> eframe::Result {
    let path = std::env::var("PATH").unwrap_or_default();
    let home = std::env::var("HOME").unwrap_or_default();
    std::env::set_var("PATH", DockPath::fixed(&path, &home));
    let args: Vec<String> = std::env::args().skip(1).collect();
    // the words that open no window (nowindow.rs, which the screen guard reads too), each its own command
    let word = args.first().map(String::as_str).filter(|w| prw_dev::nowindow::NoWindow::WORDS.contains(w));
    match word {
        Some("help" | "--help" | "-h") => {
            println!("{USAGE}"); // before any folder is made
            return Ok(());
        }
        Some("progress") => std::process::exit(prw_dev::progress::Progress::main(&args[1..])), // /progress's lines (progress/)
        Some("settle") => std::process::exit(prw_dev::settle::main(&args[1..])), // /settle's hand-over and clear flag (settle.rs)
        Some("worker") => std::process::exit(prw_dev::workertab::main(&args[1..])), // a worker tab's task by message (workertab.rs)
        Some("run") => std::process::exit(prw_dev::cmds::main(&args[1..])), // the devboard's own commands (cmds/)
        Some("topics") => std::process::exit(prw_dev::topics::main(&args[1..])), // the SessionStart hook with the open topics (topics.rs)
        _ => {}
    }
    // `prw-dev tray [--no-boot]`: the menu bar icon (tray/), no window of its own; it sets its own Dock policy
    if args.first().is_some_and(|a| a == "tray") {
        std::process::exit(prw_dev::tray::main(&args[1..]));
    }
    // `prw-dev app|open`: installs or opens the PR Watch (Devboard) app (bundle.rs), no window here
    if args.first().is_some_and(|a| a == "app" || a == "open") {
        std::process::exit(prw_dev::bundle::Bundle::main(&args));
    }
    // started from the Dock the app has no tools argument (or a -psn one): its clone is where its link points
    let from_app = args.first().is_none_or(|a| a.starts_with("-psn"));
    let own = from_app.then(|| std::env::current_exe().ok().and_then(|e| prw_dev::program::Program::tools_of(&e))).flatten();
    // a window opens only for a folder that holds the tools' files (runner/); any other word is a mistyped command
    let given = args.first().filter(|a| !from_app && PathBuf::from(a).join("runner").is_dir());
    let Some(tools) = own.or_else(|| given.map(PathBuf::from)) else {
        if let Some(word) = args.first().filter(|_| !from_app) {
            eprintln!("unknown command {word}");
        }
        eprintln!("{USAGE}");
        std::process::exit(2);
    };
    let second = if from_app { None } else { args.get(1) };
    let place = restart::handed(second.map(String::as_str));
    // a restart's new window (it has a second argument: the place, or the word "restart") waits for the old one to let go
    let lock = match once::start(&tools, second.is_some()) {
        once::Start::Open(file) => file,
        once::Start::Front => {
            println!("{}", once::ALREADY);
            return Ok(());
        }
    };
    start_tray(&tools); // the menu bar icon, when none runs
    let pid_file = DevHome::of(&tools).join("state").join("prw-dev.pid");
    let _ = std::fs::create_dir_all(DevHome::of(&tools).join("state"));
    let _ = std::fs::write(&pid_file, std::process::id().to_string());
    let options = eframe::NativeOptions {
        viewport: prw_dev::window::Window::viewport(), // title, size and icon (window.rs)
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
            once::watch_front(&tools, cc.egui_ctx.clone());
            if once::fresh_ask(&tools) {
                prw_dev::confirm::want_stop_now(&cc.egui_ctx); // asked before the window was open
            }
            prw_dev::reader::sources::first_start(&DevHome::of(&tools).join("state")); // no Sources table yet: today's orders, and the old Antigravity picks go to Order
            // the window opens at once, saying it reads; the first reading fills it in
            let mut board = Board::running(serde_json::Value::Null, shell);
            board.tools = Some(tools.clone());
            board.keep_seen(&tools);
            board.keep_built(&tools, restart::BUILT);
            board.restart.tried = second.is_some(); // a window a restart opened never restarts by itself: no loop when main stays "newer"
            board.web = prw_dev::Links::web(tools.parent().unwrap_or(&tools)); // the links' address, from the clone's origin
            let mut live = live::start(&tools, Some(cc.egui_ctx.clone()));
            board.restart.newer = Arc::new(restart::Newer::waking(Arc::new(std::sync::Mutex::new(Some(cc.egui_ctx.clone()))))); // a fetch that flips it draws a frame, so an idle window restarts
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
    drop(lock);
    result
}

/// Starts the menu bar icon beside the window, detached; one that runs already ends at once, and it never boots (a runner
/// you stopped alone stays stopped)
fn start_tray(tools: &std::path::Path) {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    let _ = Command::new(prw_dev::program::Program::of(tools))
        .args(["tray", "--no-boot"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
}
