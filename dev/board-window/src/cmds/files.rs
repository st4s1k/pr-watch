// What the commands share for the files they write (twins of runner/ts/records.mjs): a lock folder that holds its
// maker's pid, a JSON file put in place whole (a temp file, then a rename), and a line in state/queue.log.
use crate::cmds::devhome::DevHome;
use crate::error::{Error, IoAt};
use serde::Serialize;
use serde_json::{ser::PrettyFormatter, Map, Serializer, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const STALE: Duration = Duration::from_secs(120); // a lock with no pid that no one let go of in 2 min: its maker died

/// Claude Code's folder: CLAUDE_CONFIG_DIR, else ~/.claude
pub fn claude_dir() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".claude")
        })
}

/// Whether a process runs by this pid (one we may not signal still runs)
pub fn alive(pid: i32) -> bool {
    // SAFETY: signal 0 only asks whether the process is there
    unsafe {
        libc::kill(pid, 0) == 0
            || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }
}

/// Seconds since the file last changed; none: no such file
pub fn age_of(path: &Path) -> Option<u64> {
    let changed = fs::metadata(path).and_then(|m| m.modified()).ok()?;
    Some(
        SystemTime::now()
            .duration_since(changed)
            .unwrap_or_default()
            .as_secs(),
    )
}

/// The names in a folder, sorted (none for a file, or a folder that is not there)
pub fn names(dir: &Path) -> Vec<String> {
    let mut all: Vec<String> = fs::read_dir(dir)
        .map(|d| {
            d.flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect()
        })
        .unwrap_or_default();
    all.sort();
    all
}

/// The lock's maker has gone: its pid no longer runs, or with no pid written the folder is older than 2 min
fn dead(lock: &Path) -> bool {
    let pid = fs::read_to_string(lock.join("pid"))
        .ok()
        .and_then(|t| t.trim().parse::<i32>().ok());
    match pid {
        Some(pid) if pid > 0 => !alive(pid),
        _ => fs::metadata(lock)
            .and_then(|m| m.modified())
            .is_ok_and(|t| SystemTime::now().duration_since(t).unwrap_or_default() > STALE),
    }
}

/// The lock folder, removed when dropped: a caller that fails under the lock lets it go too
struct Held<'a>(&'a Path);

impl Drop for Held<'_> {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.0);
    }
}

/// `f` run while this process alone holds the lock folder `lock` (made with mkdir, its pid in it, as records.mjs's
/// withLock does, so a node writer and this one keep out of each other); a lock whose maker has gone is taken over
pub fn with_lock<T>(lock: &Path, f: impl FnOnce() -> T) -> Result<T, Error> {
    if let Some(parent) = lock.parent() {
        fs::create_dir_all(parent)?;
    }
    loop {
        match fs::create_dir(lock) {
            Ok(()) => {
                let _ = fs::write(lock.join("pid"), std::process::id().to_string());
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                if dead(lock) {
                    let _ = fs::remove_dir_all(lock);
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => return Err(e.into()),
        }
    }
    let _held = Held(lock);
    Ok(f())
}

/// `value` as JSON text with an indent of one space, as node's JSON.stringify(value, null, 1)
pub fn pretty(value: &Value) -> String {
    let mut out = Vec::new();
    let mut ser = Serializer::with_formatter(&mut out, PrettyFormatter::with_indent(b" "));
    value.serialize(&mut ser).expect("a JSON value writes");
    String::from_utf8(out).expect("JSON is text")
}

/// `text` in `tmp`, then moved over `path`: a reader never sees half of it
pub fn put(path: &Path, tmp: &Path, text: &str) -> Result<(), Error> {
    fs::write(tmp, text).at(tmp.display().to_string())?;
    fs::rename(tmp, path).at(path.display().to_string())
}

/// The same `path` + ".tmp" beside it (gate.json.tmp)
pub fn put_beside(path: &Path, text: &str) -> Result<(), Error> {
    put(
        path,
        &PathBuf::from(format!("{}.tmp", path.display())),
        text,
    )
}

/// The JSON object in `path`; an empty one when the file is not there, not JSON or not an object
pub fn object(path: &Path) -> Map<String, Value> {
    match fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
    {
        Some(Value::Object(o)) => o,
        _ => Map::new(),
    }
}

/// The record in `path` changed by `change` and saved, under the lock `<path>.lock.d` (records.mjs's update): two at
/// once keep both. The temp file is `.<name>.<pid>.<ms>.tmp`, the file indent 1 with no newline at the end
pub fn update_record(
    path: &Path,
    change: impl FnOnce(&mut Map<String, Value>),
) -> Result<(), Error> {
    let lock = PathBuf::from(format!("{}.lock.d", path.display()));
    with_lock(&lock, || {
        let mut record = object(path);
        change(&mut record);
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let ms = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let tmp = path.with_file_name(format!(".{name}.{}.{ms}.tmp", std::process::id()));
        put(path, &tmp, &pretty(&Value::Object(record)))
    })?
}

/// Who made a change, in the words of queue.log: the board's press or a shell's command
pub fn who(board: bool) -> &'static str {
    if board {
        "by you, on the board"
    } else {
        "by Claude, from the command line"
    }
}

/// A line in state/queue.log as the runners write it: "YYYY-MM-DD HH:MM <line>", this Mac's time, no lane tag
pub fn say(tools: &Path, line: &str) {
    let at = jiff::Zoned::now().strftime("%Y-%m-%d %H:%M");
    if let Ok(mut log) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(DevHome::of(&tools).join("state/queue.log"))
    {
        let _ = writeln!(log, "{at} {line}");
    }
}
