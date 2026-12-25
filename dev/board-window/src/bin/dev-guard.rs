use serde_json::json;
use std::io::Read;

fn main() {
    if std::env::args().nth(1).is_some_and(|a| a == "--list") {
        for (name, why) in prw_dev::guard::RULES {
            println!("{name}: {why}");
        }
        return;
    }
    if let Some(tools) = prw_dev::cmds::tools_folder() {
        prw_dev::cmds::trace_to(&tools);
    }
    let mut input = String::new();
    if let Err(err) = std::io::stdin().read_to_string(&mut input) {
        eprintln!("dev-guard: failed to read stdin: {err}");
    }
    let hook: Option<serde_json::Value> = serde_json::from_str(&input).ok();
    let reason = hook.as_ref().and_then(prw_dev::guard::Guard::checked);
    if hook.as_ref().is_some_and(prw_dev::devchat::DevChat::is_agy) {
        let out = match reason {
            Some(reason) => json!({"decision": "deny", "reason": reason}),
            None => json!({"decision": "allow"}),
        };
        println!("{out}");
        return;
    }
    if let Some(reason) = reason {
        eprintln!("{reason}");
        std::process::exit(2);
    }
}
