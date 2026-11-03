// dev-guard: the dev session's PreToolUse hook (guard.rs). The tool call's JSON on stdin; a refusal's reason on stderr
// and exit 2 (Claude Code refuses the call; held.rs holds a quiz or a session message once); else exit 0. `dev-guard --list` prints the rules, one a line.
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
    let hook: Option<serde_json::Value> = serde_json::from_str(&input).ok();
    let reason = hook.as_ref().and_then(|h| {
        board_window::guard::refusal(h).or_else(|| board_window::held::hold(h, &board_window::held::World::live()))
    });
    if let Some(reason) = reason {
        eprintln!("{reason}");
        std::process::exit(2);
    }
}
