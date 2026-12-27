use std::time::Duration;

use crate::testenv::TestEnv;
use prw_core::process::Failed;

const LIMIT: Duration = Duration::from_secs(15);

pub(crate) trait SecretStore: Send + Sync {
    fn get(&self, service: &str, account: &str) -> Result<Option<String>, Failed>;
    fn put(&self, service: &str, account: &str, value: &str) -> Result<(), Failed>;
    fn delete(&self, service: &str, account: &str) -> Result<(), Failed>;
}

pub(crate) struct SystemStore;

impl SecretStore for SystemStore {
    fn get(&self, service: &str, account: &str) -> Result<Option<String>, Failed> {
        item(service, account)
    }

    fn put(&self, service: &str, account: &str, value: &str) -> Result<(), Failed> {
        store(service, account, value)
    }

    fn delete(&self, service: &str, account: &str) -> Result<(), Failed> {
        remove(service, account)
    }
}

fn security_override() -> Option<String> {
    TestEnv::var("PRW_SECURITY_COMMAND").filter(|program| !program.is_empty())
}

fn check_security_arg(label: &str, value: &str) -> Result<(), Failed> {
    if value.is_empty()
        || value.starts_with('-')
        || value.chars().any(|ch| {
            ch.is_whitespace() || ch.is_control() || matches!(ch, '"' | '\'' | '\\' | '#')
        })
    {
        return Err(Failed::Said(format!(
            "the keychain {label} contains disallowed characters"
        )));
    }
    Ok(())
}

fn is_not_found(code: i32, stderr: &[u8]) -> bool {
    code == 44
        || String::from_utf8_lossy(stderr)
            .to_ascii_lowercase()
            .contains("not found")
}

fn first_error_line(stderr: &[u8]) -> String {
    String::from_utf8_lossy(stderr)
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("the keychain failed")
        .to_string()
}

fn security_item(program: &str, service: &str, account: &str) -> Result<Option<String>, Failed> {
    let mut read = std::process::Command::new(program);
    read.args(["find-generic-password", "-s", service, "-a", account, "-w"]);
    let raw =
        prw_core::process::run_raw(read, "the keychain", LIMIT).map_err(|failed| match failed {
            Failed::TimedOut => Failed::Said("it did not answer in time".into()),
            Failed::Halted(_) | Failed::Reach { .. } | Failed::Said(_) => failed,
        })?;
    if raw.code == 0 {
        let value = String::from_utf8_lossy(&raw.stdout).trim().to_string();
        return Ok((!value.is_empty()).then_some(value));
    }
    if is_not_found(raw.code, &raw.stderr) {
        return Ok(None);
    }
    Err(Failed::Said(first_error_line(&raw.stderr)))
}

pub(super) fn security_store(
    program: &str,
    service: &str,
    account: &str,
    value: &str,
) -> Result<(), Failed> {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    check_security_arg("service", service)?;
    check_security_arg("account", account)?;
    let mut hex = String::with_capacity(value.len() * 2);
    for byte in value.bytes() {
        hex.push(HEX[usize::from(byte >> 4)] as char);
        hex.push(HEX[usize::from(byte & 0x0f)] as char);
    }
    let line = format!("add-generic-password -U -s {service} -a {account} -X {hex}\n");
    let mut write = std::process::Command::new(program);
    write.arg("-i");
    prw_core::process::run_with_input(write, "the keychain", LIMIT, &line).map(drop)
}

fn security_remove(program: &str, service: &str, account: &str) -> Result<(), Failed> {
    let mut delete = std::process::Command::new(program);
    delete.args(["delete-generic-password", "-s", service, "-a", account]);
    let raw = prw_core::process::run_raw(delete, "the keychain", LIMIT)?;
    if raw.code == 0 || is_not_found(raw.code, &raw.stderr) {
        return Ok(());
    }
    Err(Failed::Said(first_error_line(&raw.stderr)))
}

#[cfg(target_os = "macos")]
fn item(service: &str, account: &str) -> Result<Option<String>, Failed> {
    let program = security_override().unwrap_or_else(|| "/usr/bin/security".into());
    security_item(&program, service, account)
}

#[cfg(target_os = "macos")]
fn store(service: &str, account: &str, value: &str) -> Result<(), Failed> {
    let program = security_override().unwrap_or_else(|| "/usr/bin/security".into());
    security_store(&program, service, account, value)
}

#[cfg(target_os = "macos")]
fn remove(service: &str, account: &str) -> Result<(), Failed> {
    let program = security_override().unwrap_or_else(|| "/usr/bin/security".into());
    security_remove(&program, service, account)
}

#[cfg(not(target_os = "macos"))]
fn item(service: &str, account: &str) -> Result<Option<String>, Failed> {
    if let Some(program) = security_override() {
        return security_item(&program, service, account);
    }
    password_of(keyring::Entry::new(service, account).and_then(|entry| entry.get_password()))
}

#[cfg(not(target_os = "macos"))]
pub(super) fn password_of(answer: keyring::Result<String>) -> Result<Option<String>, Failed> {
    match answer {
        Ok(value) => Ok((!value.is_empty()).then_some(value)),
        Err(keyring::Error::NoEntry | keyring::Error::NoDefaultStore) => Ok(None),
        Err(why) => Err(Failed::Said(format!(
            "the keychain cannot read the token: {why}"
        ))),
    }
}

#[cfg(not(target_os = "macos"))]
fn store(service: &str, account: &str, value: &str) -> Result<(), Failed> {
    if let Some(program) = security_override() {
        return security_store(&program, service, account, value);
    }
    keyring::Entry::new(service, account)
        .and_then(|entry| entry.set_password(value))
        .map_err(|why| Failed::Said(format!("the keychain cannot save the token: {why}")))
}

#[cfg(not(target_os = "macos"))]
pub(super) fn removed_of(answer: keyring::Result<()>) -> Result<(), Failed> {
    match answer {
        Ok(()) | Err(keyring::Error::NoEntry | keyring::Error::NoDefaultStore) => Ok(()),
        Err(why) => Err(Failed::Said(format!(
            "the keychain cannot remove the token: {why}"
        ))),
    }
}

#[cfg(not(target_os = "macos"))]
fn remove(service: &str, account: &str) -> Result<(), Failed> {
    if let Some(program) = security_override() {
        return security_remove(&program, service, account);
    }
    removed_of(keyring::Entry::new(service, account).and_then(|entry| entry.delete_credential()))
}
