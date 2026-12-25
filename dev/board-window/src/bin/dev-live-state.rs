use std::io::Read;

fn main() {
    let mut input = String::new();
    if let Err(err) = std::io::stdin().read_to_string(&mut input) {
        eprintln!("dev-live-state: failed to read stdin: {err}");
    }
    let Ok(hook) = serde_json::from_str::<serde_json::Value>(&input) else {
        return;
    };
    if !prw_dev::devchat::DevChat::is(&hook) {
        return;
    }
    let transcript = prw_dev::devchat::DevChat::transcript_path(&hook)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default();
    if let Some(reason) = prw_dev::livestate::LiveState::block(&hook, &transcript) {
        if prw_dev::devchat::DevChat::is_agy(&hook) {
            println!(
                "{}",
                serde_json::json!({ "decision": "continue", "reason": reason })
            );
            return;
        }
        eprintln!("{reason}");
        std::process::exit(2);
    }
}
