//! The fake terminal program, in place of claude where a test needs a session's screen. It says `ready`, then reads
//! lines: `size` answers `size <cols>x<rows>`, `quit` ends it, any other line is appended to the file in
//! `FAKE_TTY_LOG` and answered `got: <line>`.
use std::io::{BufRead, Write};

fn main() {
    println!("ready");
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        match line.as_str() {
            "quit" => return,
            "size" => {
                let (cols, rows) = crossterm::terminal::size().unwrap_or((0, 0));
                println!("size {cols}x{rows}");
            }
            _ => {
                if let Some(log) = std::env::var_os("FAKE_TTY_LOG") {
                    if let Ok(mut file) = std::fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(log)
                    {
                        let _ = writeln!(file, "{line}");
                    }
                }
                println!("got: {line}");
            }
        }
    }
}
