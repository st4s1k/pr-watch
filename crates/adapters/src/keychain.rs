use std::collections::HashMap;
use std::fmt::Write;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use prw_core::process::Failed;
use prw_types::clock;

const SERVICE: &str = "pr-watch-github";
const LIMIT: Duration = Duration::from_secs(15);

struct Kept {
    at: i64,
    token: String,
}

fn kept() -> &'static Mutex<HashMap<String, Kept>> {
    static KEPT: OnceLock<Mutex<HashMap<String, Kept>>> = OnceLock::new();
    KEPT.get_or_init(|| Mutex::new(HashMap::new()))
}

pub struct Keychain;

impl Keychain {
    pub const TTL: i64 = 60;

    fn account(host: &str) -> &str {
        if host.is_empty() {
            "github.com"
        } else {
            host
        }
    }

    fn keep(account: &str, token: &str) {
        let mut guard = kept()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if token.is_empty() {
            guard.remove(account);
        } else {
            guard.insert(
                account.to_string(),
                Kept {
                    at: clock::now(),
                    token: token.to_string(),
                },
            );
        }
    }

    fn fresh(account: &str) -> Option<String> {
        let guard = kept()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard
            .get(account)
            .filter(|copy| clock::now() - copy.at < Self::TTL)
            .map(|copy| copy.token.clone())
    }

    pub fn get(host: &str) -> Option<String> {
        let account = Self::account(host);
        if let Some(token) = Self::fresh(account) {
            return Some(token);
        }
        let token = item(account).filter(|token| !token.is_empty())?;
        Self::keep(account, &token);
        Some(token)
    }

    pub fn put(host: &str, token: &str) -> Result<(), Failed> {
        let account = Self::account(host);
        store(account, token)?;
        Self::keep(account, token);
        Ok(())
    }

    pub fn forget(host: &str) -> Result<(), Failed> {
        let account = Self::account(host);
        remove(account)?;
        Self::keep(account, "");
        Ok(())
    }
}

fn security_override() -> Option<String> {
    std::env::var("PRW_SECURITY_COMMAND")
        .ok()
        .filter(|program| !program.is_empty())
}

fn security_item(program: &str, account: &str) -> Option<String> {
    let mut read = std::process::Command::new(program);
    read.args(["find-generic-password", "-s", SERVICE, "-a", account, "-w"]);
    prw_core::process::run(read, "the keychain", LIMIT)
        .ok()
        .map(|reply| reply.out.trim().to_string())
}

fn security_store(program: &str, account: &str, token: &str) -> Result<(), Failed> {
    let hex = token.bytes().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    });
    let line = format!("add-generic-password -U -s {SERVICE} -a {account} -X {hex}\n");
    let mut write = std::process::Command::new(program);
    write.arg("-i");
    prw_core::process::run_with_input(write, "the keychain", LIMIT, &line).map(drop)
}

fn security_remove(program: &str, account: &str) -> Result<(), Failed> {
    let mut delete = std::process::Command::new(program);
    delete.args(["delete-generic-password", "-s", SERVICE, "-a", account]);
    let raw = prw_core::process::run_raw(delete, "the keychain", LIMIT)?;
    if raw.code == 0 || raw.code == 44 {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&raw.stderr);
    if err.to_ascii_lowercase().contains("not found") {
        return Ok(());
    }
    let line = err
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("the keychain failed");
    Err(Failed::Said(line.to_string()))
}

#[cfg(target_os = "macos")]
fn item(account: &str) -> Option<String> {
    let program = security_override().unwrap_or_else(|| "/usr/bin/security".into());
    security_item(&program, account)
}

#[cfg(target_os = "macos")]
fn store(account: &str, token: &str) -> Result<(), Failed> {
    let program = security_override().unwrap_or_else(|| "/usr/bin/security".into());
    security_store(&program, account, token)
}

#[cfg(target_os = "macos")]
fn remove(account: &str) -> Result<(), Failed> {
    let program = security_override().unwrap_or_else(|| "/usr/bin/security".into());
    security_remove(&program, account)
}

#[cfg(not(target_os = "macos"))]
fn item(account: &str) -> Option<String> {
    if let Some(program) = security_override() {
        return security_item(&program, account);
    }
    keyring::Entry::new(SERVICE, account)
        .and_then(|entry| entry.get_password())
        .ok()
}

#[cfg(not(target_os = "macos"))]
fn store(account: &str, token: &str) -> Result<(), Failed> {
    if let Some(program) = security_override() {
        return security_store(&program, account, token);
    }
    keyring::Entry::new(SERVICE, account)
        .and_then(|entry| entry.set_password(token))
        .map_err(|why| Failed::Said(format!("the keychain cannot save the token: {why}")))
}

#[cfg(not(target_os = "macos"))]
fn remove(account: &str) -> Result<(), Failed> {
    if let Some(program) = security_override() {
        return security_remove(&program, account);
    }
    match keyring::Entry::new(SERVICE, account).and_then(|entry| entry.delete_credential()) {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(why) => Err(Failed::Said(format!(
            "the keychain cannot remove the token: {why}"
        ))),
    }
}

#[cfg(test)]
#[path = "tests/keychain.rs"]
mod tests;
