//! `ticketboard <word>`: one answer line on stdout, exit 0. A wrong call says its usage on stderr, exit 2; any other
//! failure says its line on stderr, exit 1.
use std::process::ExitCode;

use ticketboard::call::Call;
use ticketboard::config::Config;
use ticketboard::Error;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let said = Call::parse(&args).and_then(|call| ticketboard::run(&Config::load(), call));
    match said {
        Ok(line) => {
            print!("{line}");
            ExitCode::SUCCESS
        }
        Err(wrong @ Error::WrongCall) => {
            eprintln!("{wrong}");
            ExitCode::from(2)
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
