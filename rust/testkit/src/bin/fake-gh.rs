//! The fake gh: answers from the world file `FAKE_GH_WORLD` names, `{"answers": [{"args": [...], "stdout": "...",
//! "stderr": "...", "code": 0}]}`: the first answer whose args are the start of the call's wins. An answer may add
//! `"has": ["text", ...]` (each text must be somewhere in the call's args), `"early": "text"` (said on stderr before
//! it hangs, as a device login says its code), `"sleep_ms": n` (it hangs first) and `"files": {"name": "path"}` (a
//! `release download -p name -D folder` copies the file at `path` into the folder as `name`).
//! A `release` call with `--hostname` fails as real gh does.
//! Every call is one JSON line (its args) at the end of `FAKE_GH_LOG`, written at once so parallel calls never mix. A call with no answer exits 1 and says so.
use std::fs::OpenOptions;
use std::io::Write;
use std::process::ExitCode;

use serde_json::Value;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(log) = std::env::var_os("FAKE_GH_LOG") {
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log) {
            let _ = file.write_all(format!("{}\n", Value::from(args.clone())).as_bytes());
        }
    }
    if args.first().is_some_and(|word| word == "release")
        && args.iter().any(|arg| arg == "--hostname")
    {
        // As real gh: only `api` and `auth` take it, and the usage follows the error.
        eprintln!("unknown flag: --hostname\n\nUsage:  gh release download [<tag>] [flags]");
        return ExitCode::from(1);
    }
    let world: Value = std::env::var_os("FAKE_GH_WORLD")
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(Value::Null);
    let answers = world["answers"].as_array().cloned().unwrap_or_default();
    let found = answers.iter().find(|answer| {
        let wanted: Vec<&str> = answer["args"]
            .as_array()
            .map(|list| list.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let joined = args.join("\n");
        let has = answer["has"].as_array().is_none_or(|texts| {
            texts
                .iter()
                .filter_map(Value::as_str)
                .all(|text| joined.contains(text))
        });
        has && args.len() >= wanted.len() && wanted.iter().zip(&args).all(|(want, got)| want == got)
    });
    let Some(answer) = found else {
        eprintln!("fake gh: no answer in the world for: {}", args.join(" "));
        return ExitCode::from(1);
    };
    if let Some(early) = answer["early"].as_str() {
        eprintln!("{early}");
    }
    if let Some(files) = answer["files"].as_object() {
        let after = |flag: &str| {
            args.iter()
                .position(|arg| arg == flag)
                .and_then(|at| args.get(at + 1))
        };
        if let (Some(name), Some(folder)) = (after("-p"), after("-D")) {
            if let Some(from) = files.get(name).and_then(Value::as_str) {
                let _ = std::fs::copy(from, std::path::Path::new(folder).join(name));
            }
        }
    }
    if let Some(ms) = answer["sleep_ms"].as_u64() {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
    print!("{}", answer["stdout"].as_str().unwrap_or_default());
    eprint!("{}", answer["stderr"].as_str().unwrap_or_default());
    ExitCode::from(u8::try_from(answer["code"].as_u64().unwrap_or(0)).unwrap_or(1))
}
