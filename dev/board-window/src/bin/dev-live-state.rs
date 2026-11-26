use std::io::Read;

fn main() {
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    let Ok(hook) = serde_json::from_str::<serde_json::Value>(&input) else {
        return;
    };
    if !prw_dev::devchat::DevChat::is(&hook) {
        return;
    }
    let transcript = hook["transcript_path"]
        .as_str()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default();
    if let Some(reason) = prw_dev::livestate::LiveState::block(&hook, &transcript) {
        eprintln!("{reason}");
        std::process::exit(2);
    }
}
