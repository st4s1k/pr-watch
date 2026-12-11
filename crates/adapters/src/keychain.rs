#[cfg(target_os = "macos")]
use std::fmt::Write;
#[cfg(target_os = "macos")]
use std::time::Duration;

use prw_core::process::Failed;

const SERVICE: &str = "pr-watch-github";
#[cfg(target_os = "macos")]
const LIMIT: Duration = Duration::from_secs(15);

pub struct Keychain;

impl Keychain {
    fn account(host: &str) -> &str {
        if host.is_empty() {
            "github.com"
        } else {
            host
        }
    }

    pub fn get(host: &str) -> Option<String> {
        item(Self::account(host)).filter(|token| !token.is_empty())
    }

    pub fn put(host: &str, token: &str) -> Result<(), Failed> {
        store(Self::account(host), token)
    }
}

#[cfg(target_os = "macos")]
fn command() -> std::process::Command {
    let program =
        std::env::var("PRW_SECURITY_COMMAND").unwrap_or_else(|_| "/usr/bin/security".into());
    std::process::Command::new(program)
}

#[cfg(target_os = "macos")]
fn item(account: &str) -> Option<String> {
    let mut read = command();
    read.args(["find-generic-password", "-s", SERVICE, "-a", account, "-w"]);
    prw_core::process::run(read, "the keychain", LIMIT)
        .ok()
        .map(|reply| reply.out.trim().to_string())
}

#[cfg(target_os = "macos")]
fn store(account: &str, token: &str) -> Result<(), Failed> {
    let hex = token.bytes().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    });
    let line = format!("add-generic-password -U -s {SERVICE} -a {account} -X {hex}\n");
    let mut write = command();
    write.arg("-i");
    prw_core::process::run_with_input(write, "the keychain", LIMIT, &line).map(drop)
}

#[cfg(not(target_os = "macos"))]
fn item(account: &str) -> Option<String> {
    keyring::Entry::new(SERVICE, account)
        .and_then(|entry| entry.get_password())
        .ok()
}

#[cfg(not(target_os = "macos"))]
fn store(account: &str, token: &str) -> Result<(), Failed> {
    keyring::Entry::new(SERVICE, account)
        .and_then(|entry| entry.set_password(token))
        .map_err(|why| Failed::Said(format!("the keychain cannot save the token: {why}")))
}

#[cfg(all(test, target_os = "macos"))]
#[path = "tests/keychain.rs"]
mod tests;
