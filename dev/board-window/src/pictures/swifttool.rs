use crate::error::IoAt;
use crate::Error;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub struct SwiftTool;

impl SwiftTool {
    fn last(text: &str, n: usize) -> String {
        let chars: Vec<char> = text.trim().chars().collect();
        chars[chars.len().saturating_sub(n)..].iter().collect()
    }

    fn program(tools: &Path, name: &str) -> Result<PathBuf, Error> {
        if let Some(fakes) = std::env::var_os("SWIFT_TOOLS").filter(|f| !f.is_empty()) {
            return Ok(Path::new(&fakes).join(name));
        }
        let source = tools.join("pictures").join(format!("{name}.swift"));
        let text = std::fs::read(&source).at(source.display().to_string())?;
        let cache = PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
            .join(".cache")
            .join("pr-watch-pictures");
        let built = cache.join(format!("{name}-{:08x}", crc32fast::hash(&text)));
        if !built.is_file() {
            std::fs::create_dir_all(&cache).at(cache.display().to_string())?;
            let part = cache.join(format!(
                "{name}-{:08x}.{}",
                crc32fast::hash(&text),
                std::process::id()
            ));
            let made = Command::new("swiftc")
                .args(["-O"])
                .arg(&source)
                .arg("-o")
                .arg(&part)
                .output()
                .at(format!("{name}.swift does not build"))?;
            if !made.status.success() {
                return Err(Error::Failed(format!(
                    "{name}.swift does not build: {}",
                    Self::last(&String::from_utf8_lossy(&made.stderr), 800)
                )));
            }
            std::fs::rename(&part, &built).at(name)?;
        }
        Ok(built)
    }

    pub fn run(tools: &Path, name: &str, args: &[String], given: &str) -> Result<String, Error> {
        let mut child = Command::new(Self::program(tools, name)?)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .at(name)?;
        let mut input = child
            .stdin
            .take()
            .ok_or_else(|| Error::Failed(format!("{name}: no input")))?;
        let given = given.to_string();
        let feeder = std::thread::spawn(move || {
            if let Err(err) = input.write_all(given.as_bytes()) {
                eprintln!("swifttool: failed to write stdin: {err}");
            }
        });
        let done = child.wait_with_output().at(name)?;
        if feeder.join().is_err() {
            eprintln!("swifttool: stdin feeder thread panicked");
        }
        if done.status.success() {
            return Ok(String::from_utf8_lossy(&done.stdout).into_owned());
        }
        let (err, out) = (
            String::from_utf8_lossy(&done.stderr),
            String::from_utf8_lossy(&done.stdout),
        );
        Err(Error::Failed(format!(
            "{name}: {}",
            Self::last(if err.is_empty() { &out } else { &err }, 800)
        )))
    }
}
