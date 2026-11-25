// One line of words to a Claude session by its name (it was runner/ts/flowworld.mjs), for a session's word to the dev chat
// (ship/world.rs's `tell_dev`): the watchdog's flow watch and groom look, the errors loop. The session's record is the live one in
// ~/.claude/sessions/*.json with that name (its process runs); the message goes as PR Watch's own messenger sends one (the same
// words, in the same safe way): one short `claude -p` on Haiku with SendMessage and nothing else, to the session's own socket,
// in the tools' state folder. No AI runs when nothing is told.
use crate::cmds::files;
use crate::devchat::NAME as DEV_CHAT;
use crate::ship::process::Process;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const SEND_LIMIT: Duration = Duration::from_secs(120); // what a send has
const TOOLS: [&str; 2] = ["SendMessage", "ToolSearch"]; // all the messenger has
const WORDS: [&str; 3] = ["SENT", "HELD", "FAILED"]; // how the messenger's answer starts
const WHY_LIMIT: usize = 200; // characters of a why

/// One line of words to a Claude session by its name
pub struct Tell;

impl Tell {
    fn prompt(socket: &str, name: &str, text: &str) -> String {
        format!(
            "You are pr-watch's messenger. Do only this. Send exactly the message between the two lines of dashes below, unchanged, with \
             SendMessage to \"uds:{socket}\" (the Claude session {name}); use that address as it is, never a name. Load SendMessage with \
             ToolSearch first when it is deferred. Then print one line and nothing else: SENT; or HELD and the delivery notice, when it \
             says the message waits for an approval; or FAILED and why.\n-----\n{text}\n-----"
        )
    }

    fn real_of(path: &Path) -> PathBuf {
        fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
    }

    /// The socket of the newest live session called `name`; none when none runs. The dev chat takes the name of its topic, so it is
    /// the newest live one whose folder is the clone `repo` (the item topic-files)
    fn socket_of(name: &str, sessions: &Path, repo: &Path) -> Option<String> {
        let clone = (name == DEV_CHAT).then(|| Self::real_of(repo));
        let mut found: Option<(f64, String)> = None;
        for file in fs::read_dir(sessions)
            .ok()?
            .flatten()
            .map(|file| file.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        {
            let Some(row) = fs::read_to_string(file)
                .ok()
                .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            else {
                continue;
            };
            let ours = match &clone {
                Some(clone) => {
                    Self::real_of(Path::new(row["cwd"].as_str().unwrap_or(""))) == *clone
                }
                None => row["name"].as_str() == Some(name),
            };
            let Some(socket) = row["messagingSocketPath"]
                .as_str()
                .filter(|socket| ours && !socket.is_empty())
            else {
                continue;
            };
            let live = row["pid"]
                .as_i64()
                .and_then(|pid| i32::try_from(pid).ok())
                .is_some_and(|pid| pid > 0 && files::alive(pid));
            let at = row["updatedAt"].as_f64().unwrap_or(f64::MIN);
            if live && found.as_ref().is_none_or(|(newest, _)| at > *newest) {
                found = Some((at, socket.to_string()));
            }
        }
        found.map(|(_, socket)| socket)
    }

    /// A printed line without the marks around its words: `**FAILED** why` is `FAILED** why`
    fn bare(line: &str) -> &str {
        line.trim()
            .trim_start_matches(['*', '`', '>', '#', '-', ' '])
            .trim_end_matches(['*', '`'])
    }

    /// Whether the character is part of a word, as a regular expression's \w
    fn in_word(c: char) -> bool {
        c.is_ascii_alphanumeric() || c == '_'
    }

    /// What follows the word the line starts with, in any case; none when it starts with another
    fn after<'a>(line: &'a str, word: &str) -> Option<&'a str> {
        let (start, rest) = line.split_at_checked(word.len())?;
        (start.eq_ignore_ascii_case(word) && !rest.starts_with(Self::in_word)).then_some(rest)
    }

    /// The message sent to the session by `name`; `folder`: where the run is; `sessions`: Claude Code's records of its sessions;
    /// `repo`: the clone, which finds the dev chat. None: sent, or held for an approval. Else why it was not
    pub fn send(
        name: &str,
        text: &str,
        folder: &Path,
        sessions: &Path,
        repo: &Path,
    ) -> Option<String> {
        let Some(socket) = Self::socket_of(name, sessions, repo) else {
            return Some(format!("no live session named {name}"));
        };
        let mut claude = Command::new("claude");
        claude
            .arg("-p")
            .arg(Self::prompt(&socket, name, text))
            .args([
                "--name",
                "Dev tools · flow watch",
                "--model",
                "haiku",
                "--tools",
                &TOOLS.join(","),
            ]);
        claude
            .arg("--allowedTools")
            .args(TOOLS)
            .args([
                "--permission-mode",
                "dontAsk",
                "--strict-mcp-config",
                "--safe-mode",
            ])
            .current_dir(folder);
        let ran = match Process::output_within(&mut claude, SEND_LIMIT) {
            Ok(Some(ran)) => ran,
            Ok(None) => return Some(format!("no answer in {} s", SEND_LIMIT.as_secs())),
            Err(why) => return Some(why.to_string().chars().take(WHY_LIMIT).collect()),
        };
        let (out, err) = (
            String::from_utf8_lossy(&ran.stdout),
            String::from_utf8_lossy(&ran.stderr),
        );
        let lines: Vec<&str> = out
            .lines()
            .map(Self::bare)
            .filter(|line| !line.is_empty())
            .collect();
        let said = lines
            .iter()
            .rev()
            .find(|line| WORDS.iter().any(|word| Self::after(line, word).is_some()));
        let failed = match said {
            Some(said) => {
                Self::after(said, "FAILED")?.trim_start_matches(|c: char| !Self::in_word(c))
            } // SENT or HELD: it went
            None => "",
        };
        let exit = format!(
            "exit {}",
            ran.status
                .code()
                .map_or("null".to_string(), |code| code.to_string())
        );
        let whys = [
            failed,
            err.lines()
                .find(|line| !line.trim().is_empty())
                .unwrap_or(""),
            lines.last().copied().unwrap_or(""),
            &exit,
        ];
        whys.iter()
            .find(|why| !why.is_empty())
            .map(|why| why.chars().take(WHY_LIMIT).collect())
    }
}
