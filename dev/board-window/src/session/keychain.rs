use std::process::{Command, Stdio};

/// The macOS keychain, read for the account of this user
pub struct Keychain;

impl Keychain {
    pub const API_KEY: &'static str = "pr-watch-api-key";
    pub const GEMINI_KEY: &'static str = "prw-gemini-api-key";

    /// The password of `service` for this user, "" when the keychain gave none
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
