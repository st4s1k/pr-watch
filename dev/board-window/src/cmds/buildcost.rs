// `prw-dev run buildcost [since]`: each runner build session's own time and cost, for comparing builds (the workflows
// trial, 2026-10-07: the maintainer, "keep an eye on those workflows, tell me how they perform"). The same figure
// queue.log prints per session (prw-dev run usage --session). A build's own cost is its transcript (Claude Code's folder
// of the clone's sessions, ~/.claude/projects/<the clone's path>/<sid>.jsonl, the sid in sessions/<answer>.sid) plus
// its subagents' and workflow agents' (<sid>/**/*.jsonl), in the usage units; its time from its first reply to its last.
//
//     prw-dev run buildcost 20261007-0148    the build sessions whose answer file starts at or after that stamp
use super::usage::logs::Logs;
use crate::clock::Clock;
use crate::cmds::devhome::DevHome;
use jiff::tz::TimeZone;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

/// The build cost table, as one type
pub struct BuildCost;

impl BuildCost {
    /// The first `n` characters of a text
    fn cut(text: &str, n: usize) -> String {
        text.chars().take(n).collect()
    }

    /// The last id in an answer's .sid file (a session that went on in another has its new id last)
    fn last_sid(file: &Path) -> Option<String> {
        fs::read_to_string(file)
            .ok()?
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .last()
            .map(str::to_string)
    }

    /// The replies of one log, none when it cannot be read
    fn replies_of(path: &Path) -> Vec<(String, f64, Value)> {
        fs::read_to_string(path).map_or_else(|_| Vec::new(), |text| Logs::replies(&text))
    }

    /// The log of a session id, and the logs of its agents
    fn logs_of(project: &Path, sid: &str) -> (PathBuf, Vec<PathBuf>) {
        let mut agents = Vec::new();
        Logs::under(&project.join(sid), &mut agents);
        (project.join(format!("{sid}.jsonl")), agents)
    }

    /// One line per build session named from `since` on, in its answer file's order: its stamp, model, how, minutes, main
    /// and subagents' M units, its agents' log count and its result
    pub fn lines(tools: &Path, project: &Path, since: &str) -> Vec<String> {
        let sessions = DevHome::of(&tools).join("sessions");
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
            let (main_log, mut subs) = Self::logs_of(project, &sid);
            if !main_log.exists() {
                continue;
            }
            let mut main_rows = Self::replies_of(&main_log);
            let mut sub_rows: Vec<_> = subs.iter().flat_map(|p| Self::replies_of(p)).collect();
            let how: Vec<String> = fs::read_to_string(format!("{}.how", base.display()))
                .map_or_else(
                    |_| vec!["?".into(), "?".into()],
                    |t| t.lines().map(str::to_string).collect(),
                );
            // a build after plan sessions or failed builds counts them too: its .how names them (4th line the plan sessions'
            // answer files, 5th the failed builds'; runner/ts/session.ts)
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
                let (om, osubs) = Self::logs_of(project, &osid);
                if om.exists() {
                    main_rows.extend(Self::replies_of(&om));
                }
                sub_rows.extend(osubs.iter().flat_map(|p| Self::replies_of(p)));
                subs.extend(osubs);
            }
            let mut times: Vec<&String> = main_rows.iter().chain(&sub_rows).map(|r| &r.0).collect();
            times.sort();
            let tz = TimeZone::system();
            let at = |t: Option<&&String>| t.and_then(|t| Clock::iso(t, &tz)).unwrap_or(0);
            let minutes =
                ((at(times.last()) - at(times.first())) as f64 / 60000.0).round_ties_even();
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

    /// `prw-dev run buildcost [since]`: the lines, one per build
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
