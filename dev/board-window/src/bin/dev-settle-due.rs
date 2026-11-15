// dev-settle-due: the dev chat's Stop hook (settledue.rs). The hook's JSON on stdin; a stop to send back: its reason on
// stderr and exit 2 (the reply goes on once); else exit 0.
use std::io::Read;

fn main() {
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    let Ok(hook) = serde_json::from_str::<serde_json::Value>(&input) else { return };
    if !prw_dev::devchat::DevChat::is(&hook) {
        return; // a worker tab reports to the dev chat: its reply ends as it is
    }
    let Some(tools) = prw_dev::cmds::tools_folder() else { return };
    if let Some(reason) = prw_dev::settledue::SettleDue::block(&hook, &tools) {
        eprintln!("{reason}");
        std::process::exit(2);
    }
}
