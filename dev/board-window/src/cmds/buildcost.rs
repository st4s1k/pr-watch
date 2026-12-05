use super::usage::logs::Logs;
use crate::clock::Clock;
use crate::cmds::devhome::DevHome;
use crate::reader::transcripts::agy_log_of;
use jiff::tz::TimeZone;
use num_traits::ToPrimitive;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

pub struct BuildCost;

struct SessionReplies {
    rows: Vec<(String, f64, Value)>,
    subs: Vec<PathBuf>,
}

impl BuildCost {
    fn cut(text: &str, n: usize) -> String {
        text.chars().take(n).collect()
    }

    fn last_sid(file: &Path) -> Option<String> {
        fs::read_to_string(file)
            .ok()?
            .lines()
            .map(str::trim)
            .rfind(|l| !l.is_empty())
            .map(str::to_string)
    }

    fn replies_of(path: &Path) -> Vec<(String, f64, Value)> {
        fs::read_to_string(path).map_or_else(|_| Vec::new(), |text| Logs::replies(&text))
    }

    fn agy_replies_of(path: &Path) -> Vec<(String, f64, Value)> {
        fs::read_to_string(path).map_or_else(|_| Vec::new(), |text| Logs::agy_replies(&text))
    }

    fn brain_dir() -> PathBuf {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        super::files::agy_brain_dir(&home)
    }

    fn logs_of(project: &Path, sid: &str) -> (PathBuf, Vec<PathBuf>) {
        let mut agents = Vec::new();
        Logs::under(&project.join(sid), &mut agents);
        (project.join(format!("{sid}.jsonl")), agents)
    }

    fn session_replies(project: &Path, brain: &Path, sid: &str) -> Option<SessionReplies> {
        let (main_log, subs) = Self::logs_of(project, sid);
        if main_log.exists() {
            return Some(SessionReplies {
                rows: Self::replies_of(&main_log),
                subs,
            });
        }
        let agy_log = agy_log_of(brain, sid)?;
        Some(SessionReplies {
            rows: Self::agy_replies_of(&agy_log),
            subs: Vec::new(),
        })
    }

    pub fn lines(tools: &Path, project: &Path, since: &str) -> Vec<String> {
        let sessions = DevHome::of(tools).join("sessions");
        let brain = Self::brain_dir();
        let mut names: Vec<String> = fs::read_dir(&sessions)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.ends_with("-build.txt.sid") && !n.starts_with('.'))
            .collect();
        names.sort();
        let mut out = Vec::new();
        for name in names {
            let stem = &name[..name.len() - 4];
            if Self::cut(stem, 8) < Self::cut(since, 8) || stem < since {
                continue;
            }
            let base = sessions.join(stem);
            let Some(sid) = Self::last_sid(&sessions.join(&name)) else {
                continue;
            };
            let Some(SessionReplies {
                rows: mut main_rows,
                mut subs,
            }) = Self::session_replies(project, &brain, &sid)
            else {
                continue;
            };
            let mut sub_rows: Vec<_> = subs.iter().flat_map(|p| Self::replies_of(p)).collect();
            let how: Vec<String> = fs::read_to_string(format!("{}.how", base.display()))
                .map_or_else(
                    |_| vec!["?".into(), "?".into()],
                    |t| t.lines().map(str::to_string).collect(),
                );
            for other in how
                .iter()
                .skip(3)
                .take(2)
                .flat_map(|l| l.split_whitespace())
            {
                let file = sessions.join(format!(
                    "{}.sid",
                    Path::new(other)
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                ));
                let Some(osid) = Self::last_sid(&file) else {
                    continue;
                };
                if let Some(SessionReplies {
                    rows: orows,
                    subs: osubs,
                }) = Self::session_replies(project, &brain, &osid)
                {
                    main_rows.extend(orows);
                    sub_rows.extend(osubs.iter().flat_map(|p| Self::replies_of(p)));
                    subs.extend(osubs);
                }
            }
            let mut times: Vec<&String> = main_rows.iter().chain(&sub_rows).map(|r| &r.0).collect();
            times.sort();
            let tz = TimeZone::system();
            let at = |t: Option<&&String>| t.and_then(|t| Clock::iso(t, &tz)).unwrap_or(0);
            let minutes = ((at(times.last()) - at(times.first()))
                .to_f64()
                .unwrap_or_default()
                / 60000.0)
                .round_ties_even();
            let answer = fs::read_to_string(&base).map_or("(running)".to_string(), |t| {
                t.trim().lines().last().unwrap_or("(no answer)").to_string()
            });
            let title = if answer.starts_with("READY") {
                Self::cut(&answer.split(' ').skip(2).collect::<Vec<_>>().join(" "), 60)
            } else {
                Self::cut(&answer, 60)
            };
            let units = |rows: &[(String, f64, Value)]| rows.iter().fold(0.0, |n, r| n + r.1) / 1e6;
            out.push(format!(
                "{} {:<6} {:<36} {:>3} min  main {:>5.2} M  sub {:>5.2} M ({} files)  {title}",
                Self::cut(stem, 15),
                how.get(1).map_or("?", String::as_str),
                how.first().map_or("", String::as_str),
                minutes,
                units(&main_rows),
                units(&sub_rows),
                subs.len()
            ));
        }
        out
    }

    pub fn main(tools: &Path, args: &[String]) -> i32 {
        let repo = tools
            .parent()
            .unwrap_or(tools)
            .to_string_lossy()
            .to_string();
        let project = super::files::claude_dir()
            .join("projects")
            .join(repo.replace(|c: char| !c.is_ascii_alphanumeric(), "-"));
        for line in Self::lines(
            tools,
            &project,
            args.first().map_or("20261006", String::as_str),
        ) {
            println!("{line}");
        }
        0
    }
}
