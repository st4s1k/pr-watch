pub mod app;
pub mod icon;
pub mod menu;

use crate::cmds::devhome::DevHome;
use crate::cmds::devsetup::agent::LaunchAgent;
use crate::program::Program;
use std::fs::{File, TryLockError};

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
        let code = crate::control::World::main(&tools, &["boot".to_string()], false).print();
        if code != 0 {
            eprintln!("boot ended with {code}");
        }
    }
    let code = app::run(tools);
    drop(lock);
    code
}
