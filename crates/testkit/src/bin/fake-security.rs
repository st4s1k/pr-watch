use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use serde_json::{json, Map, Value};

const NOT_FOUND: u8 = 44;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    log(&args);
    let Some(store) = std::env::var_os("FAKE_SECURITY_STORE").map(PathBuf::from) else {
        return ExitCode::from(NOT_FOUND);
    };
    let mut items = read(&store);
    if args.first().is_some_and(|word| word == "-i") {
        let mut input = String::new();
        let _ = std::io::stdin().read_to_string(&mut input);
        if let Some(why) = std::env::var("FAKE_SECURITY_FAIL")
            .ok()
            .filter(|text| !text.is_empty())
        {
            eprintln!("{why}");
            return ExitCode::from(1);
        }
        if std::env::var("FAKE_SECURITY_DROP")
            .ok()
            .is_some_and(|text| !text.is_empty())
        {
            return ExitCode::SUCCESS;
        }
        for line in input.lines() {
            let words: Vec<&str> = line.split_whitespace().collect();
            if words.first() == Some(&"add-generic-password") {
                if let Some((key, hex)) = key_of(&words).zip(after(&words, "-X")) {
                    items.insert(key, json!(unhex(hex)));
                }
            }
        }
        write(&store, &items);
        return ExitCode::SUCCESS;
    }
    if args
        .first()
        .is_some_and(|word| word == "find-generic-password")
    {
        if let Some(why) = std::env::var("FAKE_SECURITY_FAIL")
            .ok()
            .filter(|text| !text.is_empty())
        {
            eprintln!("{why}");
            return ExitCode::from(1);
        }
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let found = key_of(&words).and_then(|key| items.get(&key)?.as_str().map(String::from));
        return match found {
            Some(token) => {
                println!("{token}");
                ExitCode::SUCCESS
            }
            None => ExitCode::from(NOT_FOUND),
        };
    }
    if args
        .first()
        .is_some_and(|word| word == "delete-generic-password")
    {
        if let Some(why) = std::env::var("FAKE_SECURITY_FAIL")
            .ok()
            .filter(|text| !text.is_empty())
        {
            eprintln!("{why}");
            return ExitCode::from(1);
        }
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let removed = key_of(&words).and_then(|key| items.remove(&key));
        return match removed {
            Some(_) => {
                write(&store, &items);
                ExitCode::SUCCESS
            }
            None => ExitCode::from(NOT_FOUND),
        };
    }
    ExitCode::from(NOT_FOUND)
}

fn after<'a>(words: &[&'a str], flag: &str) -> Option<&'a str> {
    words
        .iter()
        .position(|word| *word == flag)
        .and_then(|at| words.get(at + 1).copied())
}

fn key_of(words: &[&str]) -> Option<String> {
    let service = after(words, "-s")?;
    Some(format!(
        "{service}/{}",
        after(words, "-a").unwrap_or_default()
    ))
}

fn unhex(hex: &str) -> String {
    let bytes: Vec<u8> = (0..hex.len() / 2)
        .filter_map(|at| u8::from_str_radix(hex.get(at * 2..at * 2 + 2)?, 16).ok())
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn read(store: &PathBuf) -> Map<String, Value> {
    std::fs::read_to_string(store)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn write(store: &PathBuf, items: &Map<String, Value>) {
    let _ = std::fs::write(store, Value::Object(items.clone()).to_string());
}

fn log(args: &[String]) {
    let Some(path) = std::env::var_os("FAKE_SECURITY_LOG") else {
        return;
    };
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(format!("{}\n", Value::from(args.to_vec())).as_bytes());
    }
}
