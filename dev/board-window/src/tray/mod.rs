#[cfg(target_os = "macos")]
pub mod app;
#[cfg(target_os = "macos")]
pub mod icon;
pub mod menu;

#[cfg(target_os = "macos")]
use crate::cmds::devhome::DevHome;
#[cfg(target_os = "macos")]
use crate::cmds::devsetup::agent::LaunchAgent;
#[cfg(target_os = "macos")]
use crate::program::Program;
#[cfg(target_os = "macos")]
use std::fs::{File, TryLockError};

#[cfg(target_os = "macos")]
pub fn main(args: &[String]) -> i32 {
    let Some(tools) = std::env::current_exe()
        .ok()
        .and_then(|e| Program::tools_of(&e))
    else {
        eprintln!("prw-dev tray: run it from the clone's target/release.");
        return 1;
    };
    if args.iter().any(|a| a == "--again") {
        LaunchAgent::again(&tools);
        return 0;
    }
    let state = DevHome::of(&tools).join("state");
    let _ = std::fs::create_dir_all(&state);
    prw_core::trace::start(&state.join("trace.log"));
    let Ok(lock) = File::create(state.join("prw-dev-tray.lock")) else {
        eprintln!("prw-dev tray: the lock file could not be made.");
        return 1;
    };
    match lock.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            println!("A tray runs already.");
            return 0;
        }
        Err(TryLockError::Error(e)) => {
            eprintln!("prw-dev tray: the lock could not be asked ({e}): going on.");
        }
    }
    if !args.iter().any(|a| a == "--no-boot") {
        let code = crate::control::World::main(
            &tools,
            &["boot".to_string()],
            crate::cmds::files::Who::Claude,
        )
        .print();
        if code != 0 {
            eprintln!("boot ended with {code}");
        }
    }
    let code = app::run(tools);
    drop(lock);
    code
}

#[cfg(not(target_os = "macos"))]
pub fn main(_: &[String]) -> i32 {
    eprintln!("prw-dev tray: the menu bar icon is macOS only.");
    1
}
