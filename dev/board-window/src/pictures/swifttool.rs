// Runs the pictures' Swift tools (readwords.swift, blurboxes.swift): each is built once into ~/.cache/pr-watch-pictures/, named by
// its source's crc32, and run from there (swift reading the script builds it again each run: 17 s, not 10). $SWIFT_TOOLS names a
// folder with them as programs instead: the tests' fakes. Twin of pictures/swifttool.mjs, which names its builds by sha1.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The last `n` characters of the text, trimmed (Python's [-n:])
fn last(text: &str, n: usize) -> String {
    let chars: Vec<char> = text.trim().chars().collect();
    chars[chars.len().saturating_sub(n)..].iter().collect()
}

/// The tool's program: the fake one, else the built one, built now when its source changed
fn program(tools: &Path, name: &str) -> Result<PathBuf, String> {
    if let Some(fakes) = std::env::var_os("SWIFT_TOOLS").filter(|f| !f.is_empty()) {
        return Ok(Path::new(&fakes).join(name));
    }
    let source = tools.join("pictures").join(format!("{name}.swift"));
    let text = std::fs::read(&source).map_err(|e| format!("{}: {e}", source.display()))?;
    let cache = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache").join("pr-watch-pictures");
    let built = cache.join(format!("{name}-{:08x}", crc32fast::hash(&text)));
    if !built.is_file() {
        let _ = std::fs::create_dir_all(&cache);
        let part = cache.join(format!("{name}-{:08x}.{}", crc32fast::hash(&text), std::process::id())); // two builds at once each write their own, then one wins
        let made = Command::new("swiftc").args(["-O"]).arg(&source).arg("-o").arg(&part).output();
        let failed = match &made {
            Ok(o) if o.status.success() => None,
            Ok(o) => Some(last(&String::from_utf8_lossy(&o.stderr), 800)),
            Err(e) => Some(e.to_string()),
        };
        if let Some(why) = failed {
            return Err(format!("{name}.swift does not build: {why}"));
        }
        std::fs::rename(&part, &built).map_err(|e| format!("{name}: {e}"))?;
    }
    Ok(built)
}

/// The tool's output; `given` goes to its input
pub fn run(tools: &Path, name: &str, args: &[String], given: &str) -> Result<String, String> {
    let mut child = Command::new(program(tools, name)?)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{name}: {e}"))?;
    let mut input = child.stdin.take().ok_or_else(|| format!("{name}: no input"))?;
    let given = given.to_string();
    let feeder = std::thread::spawn(move || {
        let _ = input.write_all(given.as_bytes()); // a tool that stops reading early is its own failure
    });
    let done = child.wait_with_output().map_err(|e| format!("{name}: {e}"))?;
    let _ = feeder.join();
    if done.status.success() {
        return Ok(String::from_utf8_lossy(&done.stdout).into_owned());
    }
    let (err, out) = (String::from_utf8_lossy(&done.stderr), String::from_utf8_lossy(&done.stdout));
    Err(format!("{name}: {}", last(if err.is_empty() { &out } else { &err }, 800)))
}
