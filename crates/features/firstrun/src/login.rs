//! The device-code sign-in: `gh auth login --web` runs here, its one-time code and link are read from what it prints,
//! Enter is pressed for it, and the page shows both until gh ends.
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;

use prw_core::programs;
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

fn held(inner: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    inner
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The one-time code in a line gh prints: `! First copy your one-time code: 8F2A-91C3`.
fn code_in(line: &str) -> Option<String> {
    let rest = line.split("one-time code:").nth(1)?.trim();
    let code: String = rest.chars().take(9).collect();
    let (left, right) = code.split_once('-')?;
    let fits = |part: &str| part.len() == 4 && part.chars().all(|c| c.is_ascii_alphanumeric());
    (fits(left) && fits(right)).then_some(code)
}

/// The device page in a line: any `https://…/login/device`.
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
                // "Press Enter to open github.com in your browser": pressed for them
                let mut pipe = stdin
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                if let Some(pipe) = pipe.as_mut() {
                    let _ = pipe.write_all(b"\n").and_then(|()| pipe.flush());
                }
            }
        }
    })
}

impl DeviceLogin {
    /// Start `gh auth login --hostname <host> --web --git-protocol https --scopes repo,read:org`.
    #[allow(clippy::disallowed_methods)] // stray: no owner item yet
    pub fn start(host: &str) -> Result<DeviceLogin, String> {
        let gh = programs::find("gh").ok_or("gh is not installed")?;
        let mut child = Command::new(gh)
            .args([
                "auth",
                "login",
                "--hostname",
                host,
                "--web",
                "--git-protocol",
                "https",
                "--scopes",
                "repo,read:org",
            ])
            .env("GH_HOST", host)
            .env("GH_PROMPT_DISABLED", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|why| format!("gh cannot run: {why}"))?;
        let inner = Arc::new(Mutex::new(Inner::default()));
        let stdin = Arc::new(Mutex::new(child.stdin.take()));
        let readers: Vec<_> = [
            child
                .stdout
                .take()
                .map(|out| read(out, inner.clone(), stdin.clone())),
            child
                .stderr
                .take()
                .map(|err| read(err, inner.clone(), stdin.clone())),
        ]
        .into_iter()
        .flatten()
        .collect();
        let ended = inner.clone();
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

    /// `{code, link, done, ok, said}` as the page shows them.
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
