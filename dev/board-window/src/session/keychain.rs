use std::process::{Command, Stdio};

pub struct Keychain;

impl Keychain {
    pub const API_KEY: &'static str = "pr-watch-api-key";
    pub const GEMINI_KEY: &'static str = "prw-gemini-api-key";
    pub const AGY_CLAUDE_KEY: &'static str = "prw-agy-claude-api-key";

    pub fn read(service: &str) -> String {
        let user = std::env::var("USER").unwrap_or_default();
        let ran = Command::new("security")
            .args(["find-generic-password", "-s", service, "-a", &user, "-w"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();
        ran.ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
            .unwrap_or_default()
    }
}
