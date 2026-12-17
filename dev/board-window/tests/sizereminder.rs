use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct World(PathBuf);

impl World {
    fn new(name: &str) -> World {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("sizereminder-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("dev/state")).unwrap();
        World(dir)
    }

    fn write_transcript(&self, name: &str, lines: &[String]) -> PathBuf {
        let file = self.0.join(format!("{name}.jsonl"));
        let mut content =
            json!({"type": "custom-title", "customTitle": "pr-watch-dev", "sessionId": name})
                .to_string();
        content.push('\n');
        for line in lines {
            content.push_str(line);
            content.push('\n');
        }
        fs::write(&file, content).unwrap();
        file
    }

    fn remind(&self, session_id: &str, transcript: &Path) -> String {
        let hook = json!({
            "session_id": session_id,
            "transcript_path": transcript.to_string_lossy(),
        });
        let tools = self.0.join("dev").to_string_lossy().into_owned();
        let mut child = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
            .args(["run", "session-size-reminder", &tools])
            .env("HOME", &self.0)
            .env("PR_WATCH_TOOLS", self.0.join("dev"))
            .env("PRW_PLAN", self.0.join("no-plan.json"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(hook.to_string().as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn remembered_mb(&self, session_id: &str) -> Option<f64> {
        let raw = fs::read_to_string(self.0.join("dev/state/.session-size-reminded.json")).ok()?;
        let val: Value = serde_json::from_str(&raw).ok()?;
        val.get(session_id)?.as_f64()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn text_line(bytes: usize) -> String {
    json!({
        "type": "user",
        "message": {"role": "user", "content": "x".repeat(bytes)}
    })
    .to_string()
}

fn image_user_line(data_bytes: usize) -> String {
    json!({
        "type": "user",
        "message": {
            "role": "user",
            "content": [{
                "type": "image",
                "source": {
                    "type": "base64",
                    "media_type": "image/png",
                    "data": "A".repeat(data_bytes)
                }
            }]
        }
    })
    .to_string()
}

fn image_blob_line(data_bytes: usize) -> String {
    json!({
        "type": "api-request-blob",
        "body": {
            "messages": [{
                "role": "user",
                "content": [{
                    "type": "image",
                    "source": {
                        "type": "base64",
                        "media_type": "image/png",
                        "data": "B".repeat(data_bytes)
                    }
                }]
            }]
        }
    })
    .to_string()
}

#[test]
fn three_mb_text_plus_three_mb_images_does_not_remind() {
    let w = World::new("text-and-images");
    let file = w.write_transcript(
        "s1",
        &[
            text_line(3_000_000),
            image_user_line(1_500_000),
            image_blob_line(1_500_000),
        ],
    );
    assert_eq!(w.remind("s1", &file), "");
    assert_eq!(w.remembered_mb("s1"), None);
}

#[test]
fn five_mb_text_reminds_with_without_pictures_wording() {
    let w = World::new("five-mb-text");
    let file = w.write_transcript("s2", &[text_line(5_100_000)]);
    let out = w.remind("s2", &file);
    assert!(out.contains("MB without pictures"), "{out}");
    let mb = w.remembered_mb("s2").expect("saved counted size");
    assert!((5.0..5.2).contains(&mb), "counted {mb}");
}

#[test]
fn reminded_at_five_mb_then_four_mb_of_pictures_does_not_remind() {
    let w = World::new("after-pictures");
    let file = w.write_transcript("s3", &[text_line(5_100_000)]);
    let first = w.remind("s3", &file);
    assert!(first.contains("MB without pictures"), "{first}");

    let mut fh = fs::OpenOptions::new().append(true).open(&file).unwrap();
    writeln!(fh, "{}", image_user_line(2_000_000)).unwrap();
    writeln!(fh, "{}", image_blob_line(2_000_000)).unwrap();

    assert_eq!(w.remind("s3", &file), "");
    let mb = w.remembered_mb("s3").expect("saved counted size");
    assert!((5.0..5.2).contains(&mb), "counted {mb}");
}

#[test]
fn broken_last_line_is_counted_as_text_without_error() {
    let w = World::new("broken-last-line");
    let broken = format!(
        r#"{{"type":"user","image":"broken","text":"{}"#,
        "z".repeat(2_500_000)
    );
    let file = w.write_transcript("s4", &[text_line(2_600_000), broken]);
    let out = w.remind("s4", &file);
    assert!(out.contains("MB without pictures"), "{out}");
    let mb = w.remembered_mb("s4").expect("saved counted size");
    assert!(mb >= 5.0, "counted {mb}");
}
