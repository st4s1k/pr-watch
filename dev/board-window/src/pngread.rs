// The dev guard's picture rule: a quiz that names a .png is held once unless the session read that picture first
// (the maintainer's dev chat quizzed on mockups it had not looked at, three times; 2026-11-07). A Read of the png
// counts, and so does a Read of an image whose name holds the png's stem when a Bash command of the session names
// both (a resized copy). The held line comes through held.rs.
use regex::Regex;
use serde_json::Value;

const IMAGES: &[&str] = &["png", "jpg", "jpeg", "webp"];

/// One held line per png path in `text` that the transcript (the session's JSONL) shows no Read of
pub fn unread(text: &str, transcript: &str) -> Vec<String> {
    let re = Regex::new(r"(?i)[\w./~@+-]+\.png\b").expect("png pattern");
    let mut paths: Vec<&str> = re.find_iter(text).map(|m| m.as_str()).collect();
    paths.dedup();
    if paths.is_empty() {
        return Vec::new();
    }
    let (reads, bashes) = calls(transcript);
    paths
        .into_iter()
        .filter(|p| !seen(p, &reads, &bashes))
        .map(|p| format!("png-unread: {p} was not read in this session. Read the picture and open it (`open {p}`) before the quiz."))
        .collect()
}

fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn stem(file: &str) -> &str {
    file.rsplit_once('.').map_or(file, |(s, _)| s)
}

fn is_image(file: &str) -> bool {
    file.rsplit_once('.').is_some_and(|(_, e)| IMAGES.contains(&e.to_lowercase().as_str()))
}

fn seen(png: &str, reads: &[String], bashes: &[String]) -> bool {
    let (file, stem) = (name(png), stem(name(png)));
    reads.iter().map(|r| name(r)).any(|r| {
        r == file || (r.contains(stem) && is_image(r) && bashes.iter().any(|b| b.contains(file) && b.contains(r)))
    })
}

// The file paths of the transcript's Read calls, and the commands of its Bash calls
fn calls(transcript: &str) -> (Vec<String>, Vec<String>) {
    let (mut reads, mut bashes) = (Vec::new(), Vec::new());
    for line in transcript.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        for b in line["message"]["content"].as_array().into_iter().flatten().filter(|b| b["type"] == "tool_use") {
            match b["name"].as_str() {
                Some("Read") => reads.extend(b["input"]["file_path"].as_str().map(String::from)),
                Some("Bash") => bashes.extend(b["input"]["command"].as_str().map(String::from)),
                _ => {}
            }
        }
    }
    (reads, bashes)
}
