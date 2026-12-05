use std::io::{BufRead, BufReader, Read, Write};
use std::process::ChildStdin;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;

use crate::Error;
use prw_core::programs::Programs;
use serde_json::{json, Value};

#[derive(Default)]
struct Inner {
    code: Option<String>,
    link: Option<String>,
    done: bool,
    ok: bool,
    said: Vec<String>,
}

pub struct DeviceLogin {
    host: String,
    inner: Arc<Mutex<Inner>>,
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn code_in(line: &str) -> Option<String> {
    let rest = line.split("one-time code:").nth(1)?.trim();
    let code: String = rest.chars().take(9).collect();
    let (left, right) = code.split_once('-')?;
    let fits = |part: &str| part.len() == 4 && part.chars().all(|c| c.is_ascii_alphanumeric());
    (fits(left) && fits(right)).then_some(code)
}

fn link_in(line: &str) -> Option<String> {
    let at = line.find("http")?;
    let word = line[at..].split_whitespace().next()?;
    word.contains("/login/device").then(|| word.to_string())
}

fn read(
    from: impl Read + Send + 'static,
    inner: Arc<Mutex<Inner>>,
    stdin: Arc<Mutex<Option<ChildStdin>>>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        for line in BufReader::new(from).lines().map_while(Result::ok) {
            let mut now = held(&inner);
            now.said.push(line.chars().take(200).collect());
            if let Some(link) = link_in(&line) {
                now.link = Some(link);
            }
            if let Some(code) = code_in(&line) {
                now.code = Some(code);
                let mut pipe = held(&stdin);
                if let Some(pipe) = pipe.as_mut() {
                    let _ = pipe.write_all(b"\n").and_then(|()| pipe.flush());
                }
            }
        }
    })
}

impl DeviceLogin {
    pub fn start(programs: &dyn Programs, host: &str) -> Result<DeviceLogin, Error> {
        programs.find("gh").ok_or(Error::NoGh)?;
        let mut child = programs.gh_login(host)?;
        let inner = Arc::new(Mutex::new(Inner::default()));
        let stdin = Arc::new(Mutex::new(child.stdin.take()));
        let readers: Vec<_> = [
            child
                .stdout
                .take()
                .map(|out| read(out, Arc::clone(&inner), Arc::clone(&stdin))),
            child
                .stderr
                .take()
                .map(|err| read(err, Arc::clone(&inner), Arc::clone(&stdin))),
        ]
        .into_iter()
        .flatten()
        .collect();
        let ended = Arc::clone(&inner);
        thread::spawn(move || {
            let status = child.wait();
            for reader in readers {
                let _ = reader.join();
            }
            let mut now = held(&ended);
            now.ok = status.is_ok_and(|status| status.success());
            now.done = true;
        });
        Ok(DeviceLogin {
            host: host.into(),
            inner,
        })
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    pub fn state(&self) -> Value {
        let now = held(&self.inner);
        json!({
            "code": now.code,
            "link": now.link.clone().unwrap_or_else(|| format!("https://{}/login/device", self.host)),
            "done": now.done, "ok": now.ok,
            "said": now.said.iter().rev().take(4).rev().cloned().collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
#[path = "tests/login.rs"]
mod tests;
