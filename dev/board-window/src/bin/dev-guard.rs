// dev-guard: the dev session's PreToolUse hook (guard.rs). The tool call's JSON on stdin; a refusal's reason on stderr
// and exit 2 (Claude Code refuses the call); else exit 0. `dev-guard --list` prints the rules, one a line.
use std::io::Read;

fn main() {
    if std::env::args().nth(1).is_some_and(|a| a == "--list") {
        for (name, why) in board_window::guard::RULES {
            println!("{name}: {why}");
        }
        return;
    }
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    let reason = serde_json::from_str(&input).ok().and_then(|hook| board_window::guard::refusal(&hook));
    if let Some(reason) = reason {
        eprintln!("{reason}");
        std::process::exit(2);
    }
}
