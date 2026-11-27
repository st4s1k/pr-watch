use super::devhome::DevHome;
use super::{files, livestream};
use crate::control;
use std::fs;
use std::path::Path;

const USAGE: &str = "say: usage: prw-dev run say <lane> [--by <name>] \"<line>\"";

pub struct Say;

impl Say {
    fn parse(args: &[String]) -> Option<(&str, &str, &str)> {
        let lane = args.first()?.as_str();
        if !control::pause::RUNNER_PAUSES.contains(&lane) {
            return None;
        }
        let mut by: Option<&str> = None;
        let mut line: Option<&str> = None;
        let mut rest = args[1..].iter();
        while let Some(arg) = rest.next() {
            if arg == "--by" {
                let who = rest.next()?.trim();
                if who.is_empty() || by.replace(who).is_some() {
                    return None;
                }
            } else {
                let trimmed = arg.trim();
                if trimmed.is_empty() || line.replace(trimmed).is_some() {
                    return None;
                }
            }
        }
        Some((lane, by.unwrap_or("agent"), line?))
    }

    pub fn main(tools: &Path, args: &[String]) -> i32 {
        let Some((lane, by, line)) = Self::parse(args) else {
            eprintln!("{USAGE}");
            return 1;
        };
        let state = DevHome::of(tools).join("state");
        let _ = fs::create_dir_all(&state);
        let body = format!("{}{by}: {line}", control::tag_of(lane));
        files::say(tools, &body);
        let at = jiff::Zoned::now().strftime("%H:%M").to_string();
        livestream::append(
            &state.join("live.log"),
            &livestream::step_line(&at, "say", &body),
        );
        0
    }
}

#[cfg(test)]
#[path = "tests/say.rs"]
mod tests;
