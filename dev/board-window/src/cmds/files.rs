use crate::cmds::devhome::DevHome;
use crate::error::{Error, IoAt};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{ser::PrettyFormatter, Map, Serializer, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

const STALE: Duration = Duration::from_secs(120);
static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

pub fn claude_dir() -> PathBuf {
    prw_core::cli::Cli::claude_dir().unwrap_or_default()
}

pub fn agy_brain_dir(home: &Path) -> PathBuf {
    std::env::var_os("PRW_AGY_BRAIN")
        .filter(|v| !v.is_empty())
        .map_or_else(
            || {
                prw_core::cli::Cli::Agy
                    .provider()
                    .info()
                    .brain_dir_in(home)
                    .unwrap_or_default()
            },
            PathBuf::from,
        )
}

pub fn agy_brain(home: &Path) -> Option<PathBuf> {
    Some(agy_brain_dir(home)).filter(|dir| dir.is_dir())
}

pub fn alive(pid: i32) -> bool {
    unsafe {
        libc::kill(pid, 0) == 0
            || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }
}

pub fn age_of(path: &Path) -> Option<u64> {
    let changed = fs::metadata(path).and_then(|m| m.modified()).ok()?;
    Some(
        SystemTime::now()
            .duration_since(changed)
            .unwrap_or_default()
            .as_secs(),
    )
}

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

struct Held<'a>(&'a Path);

impl Drop for Held<'_> {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.0);
    }
}

pub fn with_lock<T>(lock: &Path, f: impl FnOnce() -> T) -> Result<T, Error> {
    if let Some(parent) = lock.parent() {
        fs::create_dir_all(parent).at(parent.display().to_string())?;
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
            Err(e) => return Err(e).at(lock.display().to_string()),
        }
    }
    let _held = Held(lock);
    Ok(f())
}

pub fn pretty(value: &Value) -> String {
    let mut out = Vec::new();
    let mut ser = Serializer::with_formatter(&mut out, PrettyFormatter::with_indent(b" "));
    if value.serialize(&mut ser).is_err() {
        return String::new();
    }
    String::from_utf8(out).unwrap_or_default()
}

pub fn put_unique(path: &Path, text: &str) -> Result<(), Error> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_file_name(format!(".{name}.{}.{seq}.tmp", std::process::id()));
    let written = fs::write(&tmp, text)
        .at(tmp.display().to_string())
        .and_then(|()| fs::rename(&tmp, path).at(path.display().to_string()));
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    written
}

pub fn object(path: &Path) -> Map<String, Value> {
    match fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
    {
        Some(Value::Object(o)) => o,
        _ => Map::new(),
    }
}

pub fn strict_json<T: DeserializeOwned + Default>(path: &Path, name: &str) -> Result<T, Error> {
    let text = match fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(T::default()),
        read => read.at(name)?,
    };
    if text.trim().is_empty() {
        return Ok(T::default());
    }
    serde_json::from_str(&text).map_err(|e| Error::Unread(format!("{name} does not parse: {e}")))
}

pub fn strict_object(path: &Path, name: &str) -> Result<Map<String, Value>, Error> {
    strict_json(path, name)
}

pub fn update_record(
    path: &Path,
    change: impl FnOnce(&mut Map<String, Value>),
) -> Result<(), Error> {
    let lock = PathBuf::from(format!("{}.lock.d", path.display()));
    with_lock(&lock, || {
        let mut record = object(path);
        change(&mut record);
        put_unique(path, &pretty(&Value::Object(record)))
    })?
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Board,
    Claude,
    Autoscale,
}

impl Who {
    pub fn of(board: bool) -> Who {
        if board {
            Who::Board
        } else {
            Who::Claude
        }
    }

    pub fn says(self) -> &'static str {
        match self {
            Who::Board => "by you, on the board",
            Who::Claude => "by Claude, from the command line",
            Who::Autoscale => "by the watchdog (more workers)",
        }
    }
}

pub fn who(board: bool) -> &'static str {
    Who::of(board).says()
}

pub fn say(tools: &Path, line: &str) {
    let at = jiff::Zoned::now().strftime("%Y-%m-%d %H:%M");
    if let Ok(mut log) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(DevHome::of(tools).join("state/queue.log"))
    {
        let _ = writeln!(log, "{at} {line}");
    }
}
