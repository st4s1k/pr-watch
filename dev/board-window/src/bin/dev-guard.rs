// dev-guard: the dev session's PreToolUse hook (guard.rs). The tool call's JSON on stdin; a refusal's reason on stderr
// and exit 2 (Claude Code refuses the call; away.rs refuses a quiz while the maintainer may be away; held.rs holds a quiz or a session message once); else exit 0. `dev-guard --list` prints the rules, one a line.
use std::io::Read;

fn main() {
    if std::env::args().nth(1).is_some_and(|a| a == "--list") {
        for (name, why) in prw_dev::guard::RULES {
            println!("{name}: {why}");
        }
        return;
    }
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    let hook: Option<serde_json::Value> = serde_json::from_str(&input).ok();
    let reason = hook.as_ref().and_then(|h| {
        prw_dev::guard::refusal(h)
            .or_else(|| prw_dev::away::refusal(h, &prw_dev::away::mode_file()))
            .or_else(|| prw_dev::held::hold(h, &prw_dev::held::World::live()))
    });
    if let Some(reason) = reason {
        eprintln!("{reason}");
        std::process::exit(2);
    }
}
