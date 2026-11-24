use prw_dev::cmds::devhome::DevHome;
use eframe::egui::ViewportCommand;
use prw_dev::{dockpath::DockPath, live, once, restart, slow, Board, Shell};
use std::path::PathBuf;
use std::sync::Arc;

const USAGE: &str = "usage: prw-dev <tools folder> | tray  (the commands: prw-dev run help)";

fn main() -> eframe::Result {
    let path = std::env::var("PATH").unwrap_or_default();
    let home = std::env::var("HOME").unwrap_or_default();
    std::env::set_var("PATH", DockPath::fixed(&path, &home));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let word = args.first().map(String::as_str).filter(|w| prw_dev::nowindow::NoWindow::WORDS.contains(w));
    match word {
        Some("help" | "--help" | "-h") => {
            println!("{USAGE}");
            return Ok(());
        }
        Some("progress") => std::process::exit(prw_dev::progress::Progress::main(&args[1..])),
        Some("settle") => std::process::exit(prw_dev::settle::main(&args[1..])),
        Some("worker") => std::process::exit(prw_dev::workertab::main(&args[1..])),
        Some("run") => std::process::exit(prw_dev::cmds::main(&args[1..])),
        Some("topics") => std::process::exit(prw_dev::topics::main(&args[1..])),
        _ => {}
    }
    if args.first().is_some_and(|a| a == "tray") {
        std::process::exit(prw_dev::tray::main(&args[1..]));
    }
    if args.first().is_some_and(|a| a == "app" || a == "open") {
        std::process::exit(prw_dev::bundle::Bundle::main(&args));
    }
    let from_app = args.first().is_none_or(|a| a.starts_with("-psn"));
    let own = from_app.then(|| std::env::current_exe().ok().and_then(|e| prw_dev::program::Program::tools_of(&e))).flatten();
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
    let lock = match once::start(&tools, second.is_some()) {
        once::Start::Open(file) => file,
        once::Start::Front => {
            println!("{}", once::ALREADY);
            return Ok(());
        }
    };
    start_tray(&tools);
    std::thread::spawn(|| prw_dev::buildsdisk::BuildsDisk::here().attach());
    let pid_file = DevHome::of(&tools).join("state").join("prw-dev.pid");
    let _ = std::fs::create_dir_all(DevHome::of(&tools).join("state"));
    let _ = std::fs::write(&pid_file, std::process::id().to_string());
    let options = eframe::NativeOptions {
        viewport: prw_dev::window::Window::viewport(),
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
                cc.egui_ctx.send_viewport_cmd(ViewportCommand::OuterPosition(at));
                cc.egui_ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
            }
            once::watch_front(&tools, cc.egui_ctx.clone());
            if once::fresh_ask(&tools) {
                prw_dev::confirm::want_stop_now(&cc.egui_ctx);
            }
            prw_dev::reader::sources::first_start(&DevHome::of(&tools).join("state"));
            let mut board = Board::running(serde_json::Value::Null, shell);
            board.tools = Some(tools.clone());
            board.keep_seen(&tools);
            board.keep_built(&tools, restart::BUILT);
            board.restart.tried = second.is_some();
            board.web = prw_dev::Links::web(tools.parent().unwrap_or(&tools));
            let mut live = live::start(&tools, Some(cc.egui_ctx.clone()));
            board.restart.newer = Arc::new(restart::Newer::waking(Arc::new(std::sync::Mutex::new(Some(cc.egui_ctx.clone())))));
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
