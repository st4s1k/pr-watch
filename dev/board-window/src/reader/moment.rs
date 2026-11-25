// The moment a read is made at (the item "/progress is a Rust command", part 14): the clock, the process table, the tmux
// panes and the places of the files a check of a state may name (--log, --gate, --tests-job). Every read of the overlay takes
// them from here, so a test reads a made-up world at a made-up time. The real ones come from `Moment::now`; three variables
// stand in for them, for a test of the binary: PRW_NOW (a local time, "2026-10-31T16:08"), PRW_PS (a file of ps lines, as
// `ps -ax -o pid=,ppid=,etime=,command=` prints them) and PRW_PANES (a file of "session pid" lines, as tmux's panes). Where
// a suite of the tests job works (lsof) is still asked of this Mac.
use super::log::PastLog;
use super::procs::{self, Proc};
use super::ship::ShipTimes;
use super::{
    buildcosts, building, doctors, done, errors, flight, holds, items, jobrows, lanes, later,
    originlock, parked, queue, quota, releases, runner, sessions, settings, shares, stuck, systems,
    testsjob, tools, transcripts, usage, waiting, watchdog, Kept,
};
use crate::cmds::devhome::DevHome;
use crate::error::IoAt;
use crate::sources::Sources;
use crate::Error;
use jiff::tz::TimeZone;
use jiff::Zoned;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub struct Moment {
    /// The tools folder the read is made from
    pub tools: PathBuf,
    /// This Mac's time now
    pub zoned: Zoned,
    /// Every process now, or why ps could not say (an empty table would read as "nothing runs")
    pub table: Result<Vec<Proc>, Error>,
    /// Every tmux pane now: (its session's name, the pid of its first process)
    pub panes: Vec<(String, String)>,
    /// Where the model rows' cache (.claude.json) is
    pub home: PathBuf,
    /// Where Claude Code's session records and logs are
    pub claude: PathBuf,
    /// queue.log, gate.json and tests-job.json: state/'s, unless a check of a state names others
    pub log: PathBuf,
    pub gate: PathBuf,
    pub tests_job: PathBuf,
    /// The newest release tag, when the read wants it (/progress says the one the tests job has not tested yet; the window
    /// does not, and a read asks git for nothing it does not draw)
    pub latest: Option<String>,
}

/// A local time as the tests and the runners write it ("2026-10-31T16:08", with seconds or a space), in this Mac's zone
pub fn local(text: &str) -> Option<Zoned> {
    let text = text.trim().replace(' ', "T");
    let text = if text.len() == 16 {
        format!("{text}:00")
    } else {
        text
    };
    text.parse::<jiff::civil::DateTime>()
        .ok()?
        .to_zoned(TimeZone::system())
        .ok()
}

/// The panes a file lists, one "session pid" a line
fn panes_of(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| l.split_once(' '))
        .map(|(session, pid)| (session.to_string(), pid.trim().to_string()))
        .collect()
}

/// A saved file's text with its tokens filled, for the files of a made-up world that name a folder or a time: `{clone}` is
/// the clone's folder, `{ago:316}` the time 316 minutes before `now` (seconds since 1970) in milliseconds and `{agos:240}` the
/// same in seconds
pub fn fill(text: &str, clone: &Path, now: i64) -> String {
    let mut out = text.replace("{clone}", &clone.to_string_lossy());
    for (token, unit) in [("{ago:", 1000), ("{agos:", 1)] {
        while let Some(at) = out.find(token) {
            let Some(len) = out[at..].find('}') else {
                break;
            };
            let end = at + len;
            let minutes: i64 = out[at + token.len()..end].parse().unwrap_or(0);
            out.replace_range(at..=end, &((now - minutes * 60) * unit).to_string());
        }
    }
    out
}

impl Moment {
    /// This moment, for the tools folder `tools`: the real clock, ps and tmux, or the files PRW_NOW, PRW_PS and PRW_PANES name
    pub fn now(tools: &Path) -> Moment {
        let env = |name| std::env::var_os(name).map(PathBuf::from);
        let user = env("HOME").unwrap_or_default();
        let config = env("CLAUDE_CONFIG_DIR");
        let state = DevHome::of(&tools).join("state");
        let table = match env("PRW_PS") {
            Some(file) => std::fs::read_to_string(&file)
                .at(format!("PRW_PS {}", file.display()))
                .map(|t| procs::ps_lines(&t)),
            None => procs::ps(),
        };
        let panes = match env("PRW_PANES") {
            Some(file) => panes_of(&std::fs::read_to_string(file).unwrap_or_default()),
            None => procs::panes(),
        };
        Moment {
            tools: tools.to_path_buf(),
            zoned: std::env::var("PRW_NOW")
                .ok()
                .and_then(|t| local(&t))
                .unwrap_or_else(Zoned::now),
            table,
            panes,
            home: config.clone().unwrap_or_else(|| user.clone()),
            claude: config.unwrap_or_else(|| user.join(".claude")),
            log: state.join("queue.log"),
            gate: state.join("gate.json"),
            tests_job: state.join("tests-job.json"),
            latest: None,
        }
    }

    /// A made-up moment for a test of the window, without a variable (tests run side by side): the clock, the processes and the
    /// panes from `case`'s now.txt, ps.txt and panes.txt, Claude's records under `tools`/home
    pub fn made_up(tools: &Path, case: &Path) -> Moment {
        let state = DevHome::of(&tools).join("state");
        let said = |name: &str| std::fs::read_to_string(case.join(name)).unwrap_or_default();
        let home = tools.join("home");
        Moment {
            tools: tools.to_path_buf(),
            zoned: local(&said("now.txt")).unwrap_or_else(Zoned::now),
            table: Ok(procs::ps_lines(&said("ps.txt"))),
            panes: panes_of(&said("panes.txt")),
            claude: home.join(".claude"),
            home,
            log: state.join("queue.log"),
            gate: state.join("gate.json"),
            tests_job: state.join("tests-job.json"),
            latest: None,
        }
    }

    /// The same with Claude Code's config folder given twice: `home`, where the model rows' cache is, and `claude`, where its
    /// session records and logs are
    pub fn in_claude(self, home: &Path, claude: &Path) -> Moment {
        Moment {
            home: home.to_path_buf(),
            claude: claude.to_path_buf(),
            ..self
        }
    }

    /// The lanes' values as an object keyed as the read keys its lanes
    fn by_key<T: serde::Serialize>(lanes: &[(&'static str, T)]) -> Value {
        Value::Object(
            lanes
                .iter()
                .map(|(key, l)| ((*key).to_string(), json!(l)))
                .collect(),
        )
    }

    /// The fields of `read` that files alone give, made from the files in the tools folder and Claude Code's config folder, at
    /// this moment (its clock, its process table, its panes, its files)
    pub fn overlay(&self, kept: &mut Kept, read: &mut Value) {
        let (at, tools): (&Moment, &Path) = (self, &self.tools);
        let Some(read) = read.as_object_mut() else {
            return;
        };
        let state = DevHome::of(&tools).join("state");
        let (zoned, table, panes, claude) = (&at.zoned, &at.table, &at.panes[..], &at.claude);
        let held = holds::read_at(kept, &state, zoned);
        let set = settings::read(
            kept,
            &state,
            &DevHome::of(&tools).join("sessions"),
            &at.home,
        );
        let log = PastLog { path: &at.log }.lines(kept, &zoned.strftime("%Y-%m-%d").to_string());
        let now = zoned.timestamp();
        let mut dog = watchdog::read(kept, &state, &log, table, now.as_second());
        let people = sessions::read_in(
            kept,
            &sessions::Dirs::of(tools, claude),
            table,
            panes,
            &set.models,
            now,
        );
        let lines = PastLog::card(&log, at.log.is_file(), zoned);
        let quota = quota::read(kept, &state);
        let apart = lanes::split(&log);
        let used = usage::read_at(kept, tools, zoned, &at.gate);
        let agy: Vec<String> = set
            .lanes
            .keys()
            .filter(|k| Sources::off_subscription(&set, k))
            .map(|k| {
                if k.is_empty() {
                    "queue".to_string()
                } else {
                    k.clone()
                }
            })
            .collect(); // the gate holds no lane off the subscription
        let seen = runner::Inputs {
            table,
            panes,
            sessions: &people,
            held: &held,
            gate: used.held.clone(),
            agy: &agy,
            now,
        };
        let mut runners = runner::read_when(kept, tools, &apart, &seen, at.log.is_file());
        if held.stop.is_some() {
            runner::quiet(&mut runners);
        }
        // each build's last words (/progress prints them): its own transcript's, else the live log's when one session writes it
        let builders = people
            .runner
            .iter()
            .filter(|s| matches!(s.label.as_str(), "build" | "plan"))
            .count();
        for (_, r) in runners.iter_mut() {
            if let Some(b) = r.as_mut().ok().and_then(|r| r.building.as_mut()) {
                b.note = transcripts::note_of(claude, &b.pid).unwrap_or_else(|| {
                    if builders == 1 {
                        building::live_note(&state)
                    } else {
                        String::new()
                    }
                });
            }
        }
        let built = buildcosts::read_at(kept, tools, claude, now);
        let usual = ShipTimes::usual(&apart);
        let still = table.as_ref().map_or(&[][..], Vec::as_slice); // a ps that failed made every runner an error: no lane to read
        let test_dir = sessions::work_of(tools).join("test");
        let with = flight::Inputs {
            tools,
            test_dir: &test_dir,
            runners: &runners,
            apart: &apart,
            log: &log,
            table: still,
            panes,
            sessions: &people,
            held: &held,
            built: &built,
            usual: &usual,
            watchdog: &dog.running,
        };
        let record = tools::record(kept, &state);
        let mut flights = flight::read(kept, &with, now);
        let own = apart
            .iter()
            .find(|(key, _)| *key == "tools")
            .map_or(&[][..], |(_, l)| l.as_slice());
        flights.push((
            "tools",
            tools::read(kept, tools, &record, &people, &built, own, now),
        ));
        let gone = doctors::Down {
            runners: &runners,
            flights: &flights,
            held: &held,
            table,
            panes,
            state: &state,
            now,
        };
        doctors::down(&mut dog.full, &gone);
        let job = table
            .as_ref()
            .map_err(Error::again)
            .and_then(|t| testsjob::live(tools, &test_dir, t, &log))
            .and_then(|(failing_now, rerunning)| {
                testsjob::read_at(
                    kept,
                    &at.tests_job,
                    &log,
                    table,
                    &testsjob::Around {
                        now,
                        latest: at.latest.as_deref().unwrap_or(""),
                        failing_now,
                        rerunning,
                    },
                )
            });
        let found = errors::read(kept, tools, &log, at.log.is_file(), zoned);
        let released = releases::read(kept, tools, &log, zoned);
        let red = systems::read(&log, zoned);
        read.insert("holds".into(), json!(held));
        read.insert("settings".into(), json!(set));
        read.insert("watchdog".into(), json!(dog));
        read.insert("sessions".into(), json!(people));
        read.insert("log".into(), json!(lines));
        match &quota {
            Some(q) => read.insert("quota".into(), json!(q)),
            None => read.remove("quota"),
        };
        let unit = used.window_unit;
        let tools_build = people
            .runner
            .iter()
            .find(|s| s.lane == "tools" && s.label == "build");
        let tools_spent = tools_build.and_then(|s| {
            if let Ok(sessions::Cost::Units(u)) = s.cost {
                Some(u)
            } else {
                None
            }
        });
        let prices = queue::Prices {
            built: &built,
            usual: &usual,
            unit,
            tools_ran: tools_build.map(|s| s.minutes),
            tools_spent,
        };
        let queues = queue::read(kept, tools, &runners, &record, &prices, now);
        let queued: Vec<(&str, usize)> =
            queues.iter().map(|(key, l)| (*key, l.rows.len())).collect();
        let own = apart
            .iter()
            .find(|(key, _)| *key == "queue")
            .map_or(&[][..], |(_, l)| l.as_slice());
        let failed = stuck::own_failed(tools, &test_dir, still);
        let rows = stuck::rows(&stuck::Seen {
            runners: &runners,
            queued: &queued,
            lines: own,
            own_failed: &failed,
            dog: &dog,
            stop: held.stop.is_some(),
        });
        let lock = originlock::read(kept, &state, now.as_second());
        let made = done::read(kept, tools);
        let lanes = made
            .lanes
            .iter()
            .map(|(key, d)| ((*key).to_string(), json!(d)))
            .collect();
        read.insert("done".into(), Value::Object(lanes));
        read.insert(
            "doneMarks".into(),
            Value::Object(
                made.marks
                    .iter()
                    .map(|(key, at)| ((*key).to_string(), json!(at)))
                    .collect(),
            ),
        );
        let (parked, later) = (parked::read(kept, tools), later::read(kept, tools));
        let waiting = waiting::read(&parked);
        let job_rows = jobrows::read(kept, tools, zoned, panes, &dog, &people.runner, &held);
        let shares = match table {
            Ok(alive) => shares::read(
                kept,
                tools,
                claude,
                alive,
                used.week_from(),
                zoned.time_zone(),
            ),
            Err(why) => Err(Error::Unread(format!(
                "the sessions that run are not known: {why}"
            ))),
        };
        let mut unread = done::unread(&made);
        unread.extend(held.unread());
        unread.extend(set.unread());
        unread.extend(dog.unread());
        unread.extend(people.unread());
        unread.extend(lines.as_ref().err().map(|why| format!("Log: {why}")));
        unread.extend(quota::unread(&quota));
        unread.extend(runner::unread(&runners));
        unread.extend(flight::unread(&flights));
        unread.extend(job.as_ref().err().map(|why| format!("Tests job: {why}")));
        unread.extend(errors::unread(&found));
        unread.extend(used.unread());
        unread.extend(shares.as_ref().err().map(|why| format!("Shares: {why}")));
        unread.extend(released.bad.iter().cloned());
        unread.extend(items::unread("Queue", &queues));
        unread.extend(items::unread("Parked", &parked));
        unread.extend(items::unread("Later", &later));
        unread.extend(waiting.unread());
        unread.extend(
            job_rows
                .iter()
                .filter_map(|j| j.why.as_ref().map(|why| format!("{}: {why}", j.name))),
        ); // a clock it could not read
        unread.extend(lock.as_ref().err().map(|why| format!("Builds: {why}")));
        read.insert("runners".into(), Self::by_key(&runners));
        read.insert("flights".into(), Self::by_key(&flights));
        read.insert("tests_job".into(), json!(job));
        read.insert("errors".into(), json!(found));
        read.remove("errors_counts"); // the counts are in the typed errors now
        read.insert("releases".into(), json!(released));
        read.insert("systems".into(), json!(red));
        read.insert("usage".into(), json!(used));
        read.insert("shares".into(), json!(shares));
        read.remove("web"); // the links' address comes from the clone (links.rs)
        read.insert("queues".into(), Self::by_key(&queues));
        read.insert("parked".into(), Self::by_key(&parked));
        read.insert("later".into(), Self::by_key(&later));
        read.insert("waiting".into(), json!(waiting));
        read.insert("jobs".into(), json!(job_rows));
        read.insert("now".into(), json!(zoned.strftime("%H:%M").to_string()));
        read.insert("stuck".into(), json!(rows));
        read.insert("build_lock".into(), json!(lock));
        read.insert("unread".into(), json!(unread));
    }
}
