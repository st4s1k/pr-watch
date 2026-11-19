//! The fake gh: answers from the world file `FAKE_GH_WORLD` names, `{"answers": [{"args": [...], "stdout": "...",
//! "stderr": "...", "code": 0}]}`: the first answer whose args are the start of the call's wins. An answer may add
//! `"has": ["text", ...]` (each text must be somewhere in the call's args), `"early": "text"` (said on stderr before
//! it hangs, as a device login says its code), `"until": "name"` (it hangs until the file `name` exists beside the world
//! file, 120 s at most), `"sleep_ms": n` (it hangs first) and `"files": {"name": "path"}` (a
//! `release download -p name -D folder` copies the file at `path` into the folder as `name`).
//! A `release` call with `--hostname` fails as real gh does. `repo clone <repo> <folder> -- <flags>` is answered as real
//! gh does: a real `git clone` of the address the world's `"git_protocol": {"<host>": "ssh" | "https"}` gives the host
//! (`GH_HOST`, github.com when unset; https when the world names none), the flags after `--` passed on.
//! A call with `--body-file` also leaves the file's bytes in `<FAKE_GH_LOG>.body`, as they were.
//! Every call is one JSON line (its args) at the end of `FAKE_GH_LOG`, written at once so parallel calls never mix. A call with no answer exits 1 and says so.
#![allow(clippy::disallowed_methods)] // the test kit runs the fakes and the real programs
use std::fs::OpenOptions;
use std::io::Write;
use std::process::ExitCode;

use serde_json::Value;

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args
        .windows(2)
        .any(|pair| pair[0] == "--input" && pair[1] == "-")
    {
        let mut body = String::new();
        let _ = std::io::Read::read_to_string(&mut std::io::stdin(), &mut body);
        args.extend(flatten(&body));
    }
    if let Some(log) = std::env::var_os("FAKE_GH_LOG") {
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&log) {
            let _ = file.write_all(format!("{}\n", Value::from(args.clone())).as_bytes());
        }
        if let Some(path) = args
            .windows(2)
            .find_map(|pair| (pair[0] == "--body-file").then(|| &pair[1]))
        {
            let _ = std::fs::write(
                format!("{}.body", std::path::Path::new(&log).display()),
                std::fs::read(path).unwrap_or_default(),
            );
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
    if args.starts_with(&["repo".to_string(), "clone".to_string()]) {
        return clone(&args[2..], &world);
    }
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
    if let Some(name) = answer["until"].as_str() {
        let mark = std::env::var_os("FAKE_GH_WORLD")
            .map(|world| std::path::Path::new(&world).with_file_name(name));
        let give_up = std::time::Instant::now() + std::time::Duration::from_secs(120);
        while mark.as_ref().is_some_and(|mark| !mark.exists())
            && std::time::Instant::now() < give_up
        {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
    if let Some(ms) = answer["sleep_ms"].as_u64() {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
    print!("{}", answer["stdout"].as_str().unwrap_or_default());
    eprint!("{}", answer["stderr"].as_str().unwrap_or_default());
    ExitCode::from(u8::try_from(answer["code"].as_u64().unwrap_or(0)).unwrap_or(1))
}

/// `repo clone <repo> <folder> [-- <git flags>]`: a real `git clone` of the address gh is set to for the host.
fn clone(args: &[String], world: &Value) -> ExitCode {
    let (head, flags) = args.split_at(args.iter().position(|a| a == "--").unwrap_or(args.len()));
    let [repo, folder] = head else {
        eprintln!("fake gh: repo clone wants <repo> <folder>");
        return ExitCode::from(1);
    };
    let host = std::env::var("GH_HOST").unwrap_or_else(|_| "github.com".into());
    let address = if world["git_protocol"][&host].as_str() == Some("ssh") {
        format!("git@{host}:{repo}.git")
    } else {
        format!("https://{host}/{repo}.git")
    };
    let done = std::process::Command::new("git")
        .arg("clone")
        .args(flags.iter().skip(1))
        .args([&address, folder])
        .env("GIT_TERMINAL_PROMPT", "0")
        .status();
    ExitCode::from(if done.is_ok_and(|status| status.success()) {
        0
    } else {
        1
    })
}

/// A JSON body read from stdin, as the `-f key=value` words it would have made: `event=COMMENT`, `comments[0][line]=4`.
fn flatten(body: &str) -> Vec<String> {
    fn walk(prefix: &str, value: &Value, out: &mut Vec<String>) {
        match value {
            Value::Object(map) => map.iter().for_each(|(key, one)| {
                let name = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}[{key}]")
                };
                walk(&name, one, out);
            }),
            Value::Array(items) => items
                .iter()
                .enumerate()
                .for_each(|(at, one)| walk(&format!("{prefix}[{at}]"), one, out)),
            Value::String(text) => out.extend(["-f".into(), format!("{prefix}={text}")]),
            other => out.extend(["-f".into(), format!("{prefix}={other}")]),
        }
    }
    let mut out = Vec::new();
    walk(
        "",
        &serde_json::from_str(body).unwrap_or(Value::Null),
        &mut out,
    );
    out
}
