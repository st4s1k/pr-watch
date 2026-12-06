use eframe::egui::ViewportCommand;
use prw_dev::cmds::devhome::DevHome;
use prw_dev::{dockpath::DockPath, live, once, restart, slow, Board, Shell};
use std::sync::Arc;

const USAGE: &str = "usage: prw-dev <tools folder> | tray  (the commands: prw-dev run help)";

fn refuse_other(word: Option<&String>) {
    if let Some(word) = word.filter(|w| prw_dev::cmds::own_folder(w).is_none()) {
        eprintln!("{word} is not this program's tools folder");
        std::process::exit(2);
    }
}

fn main() -> eframe::Result {
    let path = std::env::var("PATH").unwrap_or_default();
    let home = std::env::var("HOME").unwrap_or_default();
    std::env::set_var("PATH", DockPath::fixed(&path, &home));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let word = args
        .first()
        .map(String::as_str)
        .filter(|w| prw_dev::nowindow::NoWindow::WORDS.contains(w));
    match word {
        Some("help" | "--help" | "-h") => {
            println!("{USAGE}");
            return Ok(());
        }
        Some("progress") => {
            refuse_other(
                args.get(1)
                    .filter(|w| !matches!(w.as_str(), "--help" | "-h")),
            );
            std::process::exit(prw_dev::progress::Progress::main(&args[1..]))
        }
        Some("settle") => {
            refuse_other(args.get(2));
            std::process::exit(prw_dev::settle::main(&args[1..]))
        }
        Some("worker") => {
            refuse_other(args.get(2));
            std::process::exit(prw_dev::workertab::main(&args[1..]))
        }
        Some("run") => std::process::exit(prw_dev::cmds::main(&args[1..])),
        Some("topics") => {
            refuse_other(args.get(2));
            std::process::exit(prw_dev::topics::main(&args[1..]))
        }
        _ => {}
    }
    if args.first().is_some_and(|a| a == "tray") {
        std::process::exit(prw_dev::tray::main(&args[1..]));
    }
    if args.first().is_some_and(|a| a == "app" || a == "open") {
        std::process::exit(prw_dev::bundle::Bundle::main(&args));
    }
    let from_app = args.first().is_none_or(|a| a.starts_with("-psn"));
    let own = if from_app {
        prw_dev::cmds::tools_folder()
    } else {
        args.first().and_then(|a| prw_dev::cmds::own_folder(a))
    };
    let Some(tools) = own else {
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
    let attach_tools = tools.clone();
    std::thread::spawn(move || {
        if let Ok(report) = prw_dev::buildsdisk::BuildsDisk::here().attach() {
            prw_dev::cmds::targetsweep::TargetSweep::note_attach(&attach_tools, &report);
        }
    });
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
            prw_dev::fonts::Fonts::attach_system_fallback(&cc.egui_ctx);
            if let Some((at, size)) = place {
                cc.egui_ctx
                    .send_viewport_cmd(ViewportCommand::OuterPosition(at));
                cc.egui_ctx
                    .send_viewport_cmd(ViewportCommand::InnerSize(size));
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
            board.restart.tried = second
                .and_then(|_| prw_dev::stamp::Stamp::newest(&tools.join("board-window"), "main"));
            board.web = prw_dev::Links::web(tools.parent().unwrap_or(&tools));
            let mut live = live::start(&tools, Some(cc.egui_ctx.clone()));
            board.restart.newer = Arc::new(restart::Newer::waking(Arc::new(
                std::sync::Mutex::new(Some(cc.egui_ctx.clone())),
            )));
            let newer = Arc::clone(&board.restart.newer);
            live.slow = Some(slow::start(
                &tools,
                slow::Calls::of(&tools),
                live.wake.clone(),
                newer,
            ));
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
