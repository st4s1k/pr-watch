// dev-open-question: the dev chat's Stop hook (openquestion.rs): a choice with no quiz, a relative file link. The hook's JSON on stdin; a reply to send back: its
// reason on stderr and exit 2 (the reply goes on once); else exit 0.
use std::io::Read;

fn main() {
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    let Ok(hook) = serde_json::from_str::<serde_json::Value>(&input) else { return };
    if !prw_dev::devchat::DevChat::is(&hook) {
        return; // a worker tab reports to the dev chat: its reply ends as it is
    }
    let transcript = hook["transcript_path"].as_str().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    if let Some(reason) = prw_dev::openquestion::OpenQuestion::block(&hook, &transcript, prw_dev::away::Away::here().mode().is_some()) {
        eprintln!("{reason}");
        std::process::exit(2);
    }
}
