//! A page of the running server in headless Chrome, with a script of the test run in it once the page has loaded: what
//! a control does when it is pressed, typed in and tabbed to, not only the markup. Chrome loads the page's own scripts
//! from the server; the page itself is a local file (its own address would be the server's, which no test script can
//! enter), so the page's htmx is refused by its origin and a test that wants a part posts or fetches it itself.
//! The page's streams (live reload, `/api/stream`) do nothing in a page test.
//! Without Google Chrome (`CHROME=<path>` for another) a test says so and passes (as the Python page tests did).
#![allow(dead_code)]
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use serde_json::Value;

use super::server::Server;

const DEFAULT: &str = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
static COUNT: AtomicUsize = AtomicUsize::new(0);

fn chrome() -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var("CHROME").unwrap_or_else(|_| DEFAULT.into()));
    path.exists().then_some(path)
}

/// The page with a script that runs after its load. `script` is the body of an async function; what it returns (JSON)
/// is this call's answer, and a thrown error comes back as `{"error": ...}`. In it: `sleep(ms)`, and `press(el, key)`
/// which sends a key to the element the way a person's keyboard does.
pub fn run(server: &Server, path: &str, script: &str) -> Option<Value> {
    run_at(server, path, 1240, script)
}

/// `run` in a window `width` px wide, for a layout that changes with the room it has.
pub fn run_at(server: &Server, path: &str, width: u32, script: &str) -> Option<Value> {
    let Some(chrome) = chrome() else {
        eprintln!("no Google Chrome: this page test is skipped");
        return None;
    };
    Some(run_with(&chrome, server, path, width, script))
}

/// `run_at` with the browser the caller names (the UI kit's render test runs in the headless shell).
/// A page under test opens no stream to the server. Chrome's virtual time waits for an open request, so a stream holds
/// the page forever.
const QUIET: &str = "window.EventSource = class { constructor() { this.readyState = 0; } close() { this.readyState = 2; } addEventListener() {} removeEventListener() {} };";

pub fn run_with(chrome: &Path, server: &Server, path: &str, width: u32, script: &str) -> Value {
    // the style inline: a sheet from another origin cannot be read by the test's script
    let look = body_of(server.page("/look.css"));
    let page = body_of(server.page(path));
    let link = format!(
        "<link rel=\"stylesheet\" href=\"/look.css?t={}\">",
        server.token
    );
    let page = page.replacen(&link, &format!("<style>{look}</style>"), 1);
    let page = page.replacen(
        "<head>",
        &format!(
            "<head><base href=\"http://127.0.0.1:{}/\"><script>{QUIET}</script>",
            server.port
        ),
        1,
    );
    let shot_js = if std::env::var_os("PRW_BROWSER_SHOT").is_some() {
        "document.querySelectorAll('script, base').forEach(e => e.remove()); const shot = document.createElement('pre'); shot.id = 'prw-shot'; shot.textContent = '<!DOCTYPE html>\\n' + document.documentElement.outerHTML; document.body.append(shot);"
    } else {
        ""
    };
    let runner = format!(
        "<script>addEventListener('load', async () => {{
  const sleep = ms => new Promise(done => setTimeout(done, ms));
  const press = (el, key, more = {{}}) => {{ el.focus(); el.dispatchEvent(new KeyboardEvent('keydown', Object.assign({{key, bubbles: true, cancelable: true}}, more))); }};
  let out;
  try {{ out = JSON.stringify(await (async () => {{ {script}
  }})()); }} catch (why) {{ out = JSON.stringify({{error: String(why && why.stack || why)}}); }}
  {shot_js}
  const pre = document.createElement('pre'); pre.id = 'prw-out'; pre.textContent = out; document.body.append(pre);
}});</script>"
    );
    let page = match page.rfind("</body>") {
        Some(at) => format!("{}{runner}{}", &page[..at], &page[at..]),
        None => format!("{page}{runner}"),
    };
    let dir = std::env::temp_dir().join(format!(
        "prw-browser-{}-{}",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("page.html");
    std::fs::write(&file, page).unwrap();
    if let Ok(keep) = std::env::var("PRW_BROWSER_KEEP") {
        let _ = std::fs::copy(&file, keep);
    }
    // Under load Chrome sometimes never prints the page: a page takes a few seconds, so one past the limit is
    // killed and started again on a fresh profile.
    let mut dom = String::new();
    for attempt in 0..3 {
        let profile = dir.join(format!("profile{attempt}"));
        match prw_core::process::run(
            chrome_command(chrome, width, &profile, &file),
            "chrome",
            PAGE_LIMIT,
        ) {
            Ok(reply) => {
                dom = reply.out;
                break;
            }
            Err(prw_core::process::Failed::TimedOut) => continue,
            Err(why) => panic!("Chrome runs: {why:?}"),
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    if let (Ok(shot), Some(html)) = (std::env::var("PRW_BROWSER_SHOT"), pre(&dom, "prw-shot")) {
        let _ = std::fs::write(shot, html);
    }
    let said = pre(&dom, "prw-out").unwrap_or_else(|| panic!("the script did not finish: {dom}"));
    let value: Value = serde_json::from_str(&said).unwrap_or_else(|why| panic!("{why}: {said}"));
    assert!(value.get("error").is_none(), "the script failed: {value}");
    value
}

/// A page takes a few seconds: one past this has hung.
const PAGE_LIMIT: Duration = Duration::from_secs(60);

fn chrome_command(chrome: &Path, width: u32, profile: &Path, file: &Path) -> Command {
    let mut command = Command::new(chrome);
    command
        .arg(format!("--window-size={width},1800"))
        .args([
            "--headless=new",
            "--disable-gpu",
            "--use-mock-keychain",
            "--password-store=basic",
            "--no-first-run",
            // a script's waits (`until` polls up to 19.5 s) must fit in it, or the dump comes before the answer
            "--virtual-time-budget=20000",
            "--dump-dom",
        ])
        .arg(format!("--user-data-dir={}", profile.display()))
        .arg(format!("file://{}", file.display()));
    command
}

fn pre(dom: &str, id: &str) -> Option<String> {
    dom.split(&format!("<pre id=\"{id}\">"))
        .nth(1)?
        .split("</pre>")
        .next()
        .map(|s| {
            s.replace("&quot;", "\"")
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&amp;", "&")
        })
}

/// A reply's body whole: the server may send it in chunks, each led by its size.
pub fn body_of(reply: super::server::Reply) -> String {
    if !reply
        .head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        return reply.body;
    }
    let (mut rest, mut out) = (reply.body.as_str(), String::new());
    while let Some((size, after)) = rest.split_once("\r\n") {
        let Ok(size) = usize::from_str_radix(size.trim(), 16) else {
            break;
        };
        if size == 0 {
            break;
        }
        let bytes = after.as_bytes();
        out.push_str(&String::from_utf8_lossy(&bytes[..size.min(bytes.len())]));
        rest = after.get(size + 2..).unwrap_or("");
    }
    out
}
