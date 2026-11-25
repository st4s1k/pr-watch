// `prw-dev tray [--no-boot]`: the menu bar icon (the maintainer, 2026-11-14: "Yes, queue it"). The LaunchAgent runs it at login:
// it boots the runners as `prw-dev run boot` does (a stopped state stays stopped), then shows the icon, which shows each lane's
// state and presses the Runners card's own switches. The window starts one with `--no-boot` when none runs. One tray at a time:
// the lock in state/prw-dev-tray.lock (as once.rs), a second one ends at once. `--again` (Start after the files moved) ends
// every tray and starts a new one.
mod app;
mod icon;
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
        LaunchAgent::again(&tools); // the helper Start starts: every tray ends, a new one starts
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
            eprintln!("prw-dev tray: the lock could not be asked ({e}): going on.")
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
