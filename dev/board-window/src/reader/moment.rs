use super::itemcosts::Spent;
use super::log::PastLog;
use super::procs::{self, Proc};
use super::ship::ShipTimes;
use super::{
    buildcosts, building, doctors, done, errors, flight, holds, itemcosts, items, jobrows, lanes,
    later, originlock, parked, queue, quota, releases, runner, sessions, settings, shares, stuck,
    systems, testsjob, tools, transcripts, usage, waiting, watchdog, Kept,
};
use crate::cmds::devhome::DevHome;
use crate::control::worker::LaneWorker;
use crate::error::IoAt;
use crate::ship::macwait::MacWait;
use crate::ship::prw::Prw;
use crate::sources::Sources;
use crate::Error;
use jiff::tz::TimeZone;
use jiff::Zoned;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub struct MomentEnv {
    pub home: PathBuf,
    pub claude: PathBuf,
    pub config: PathBuf,
    pub ps: Option<PathBuf>,
    pub panes: Option<PathBuf>,
    pub now: Option<String>,
}

impl MomentEnv {
    pub fn from_process() -> MomentEnv {
        let env = |name| std::env::var_os(name).map(PathBuf::from);
        let home = env("HOME").unwrap_or_default();
        let config = env("CLAUDE_CONFIG_DIR");
        let claude = config.clone().unwrap_or_else(|| {
            prw_core::cli::Cli::claude_dir().unwrap_or_else(|| home.join(".claude"))
        });
        MomentEnv {
            config: config.unwrap_or_else(|| home.clone()),
            home,
            claude,
            ps: env("PRW_PS"),
            panes: env("PRW_PANES"),
            now: std::env::var("PRW_NOW").ok(),
        }
    }
}

pub struct Moment {
    pub tools: PathBuf,
    pub zoned: Zoned,
    pub table: Result<Vec<Proc>, Error>,
    pub panes: Result<Vec<(String, String)>, Error>,
    pub home: PathBuf,
    pub claude: PathBuf,
    pub config: PathBuf,
    pub log: PathBuf,
    pub gate: PathBuf,
    pub tests_job: PathBuf,
    pub latest: Option<String>,
}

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

fn panes_of(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| l.split_once(' '))
        .map(|(session, pid)| (session.to_string(), pid.trim().to_string()))
        .collect()
}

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

fn mac_waits(tools: &Path, apart: &[(&'static str, Vec<String>)]) -> Result<Vec<MacWait>, Error> {
    if !apart.iter().any(|(_, l)| building::holds_open(l)) {
        return Ok(vec![]);
    }
    let asked = Prw::ask(
        &Prw::path(tools),
        &["mac-waits", "--json"],
        Duration::from_secs(10),
    );
    asked.and_then(|json| MacWait::list_of(&json))
}

pub fn mac_unread(read: &Result<Vec<MacWait>, Error>) -> Option<String> {
    let why = read.as_ref().err()?;
    Some(format!("mac-waits: {why}: the runners go on as before"))
}

impl Moment {
    pub fn now(tools: &Path) -> Moment {
        Self::now_from(tools, None, &MomentEnv::from_process())
    }

    pub fn now_kept(tools: &Path, kept: &mut Kept) -> Moment {
        Self::now_from(tools, Some(kept), &MomentEnv::from_process())
    }

    pub fn now_from(tools: &Path, kept: Option<&mut Kept>, env: &MomentEnv) -> Moment {
        let state = DevHome::of(tools).join("state");
        let table = match &env.ps {
            Some(file) => std::fs::read_to_string(file)
                .at(format!("PRW_PS {}", file.display()))
                .map(|t| procs::ps_lines(&t)),
            None => procs::ps(),
        };
        let panes = match &env.panes {
            Some(file) => Ok(panes_of(&std::fs::read_to_string(file).unwrap_or_default())),
            None => procs::panes_with(kept, table.as_deref()),
        };
        Moment {
            tools: tools.to_path_buf(),
            zoned: env
                .now
                .as_deref()
                .and_then(local)
                .unwrap_or_else(Zoned::now),
            table,
            panes,
            home: env.home.clone(),
            claude: env.claude.clone(),
            config: env.config.clone(),
            log: state.join("queue.log"),
            gate: state.join("gate.json"),
            tests_job: state.join("tests-job.json"),
            latest: None,
        }
    }

    pub fn made_up(tools: &Path, case: &Path) -> Moment {
        let state = DevHome::of(tools).join("state");
        let said = |name: &str| std::fs::read_to_string(case.join(name)).unwrap_or_default();
        let home = tools.join("home");
        Moment {
            tools: tools.to_path_buf(),
            zoned: local(&said("now.txt")).unwrap_or_else(Zoned::now),
            table: Ok(procs::ps_lines(&said("ps.txt"))),
            panes: Ok(panes_of(&said("panes.txt"))),
            claude: home.join(".claude"),
            config: home.clone(),
            home,
            log: state.join("queue.log"),
            gate: state.join("gate.json"),
            tests_job: state.join("tests-job.json"),
            latest: None,
        }
    }

    #[must_use]
    pub fn in_claude(self, home: &Path, claude: &Path) -> Moment {
        Moment {
            home: home.to_path_buf(),
            claude: claude.to_path_buf(),
            config: home.to_path_buf(),
            ..self
        }
    }

    fn by_key<T: serde::Serialize>(lanes: &[(&'static str, T)]) -> Value {
        Value::Object(
            lanes
                .iter()
                .map(|(key, l)| ((*key).to_string(), json!(l)))
                .collect(),
        )
    }

    pub fn overlay(&self, kept: &mut Kept, read: &mut Value) {
        kept.listed.begin();
        self.overlay_listed(kept, read);
        kept.listed.end();
    }

    fn overlay_listed(&self, kept: &mut Kept, read: &mut Value) {
        let (at, tools): (&Moment, &Path) = (self, &self.tools);
        let Some(read) = read.as_object_mut() else {
            return;
        };
        let state = DevHome::of(tools).join("state");
        let (zoned, table, claude, config) = (&at.zoned, &at.table, &at.claude, &at.config);
        let panes = at.panes.as_ref().map_or(&[][..], Vec::as_slice);
        let held = holds::read_at(kept, &state, zoned);
        let set = settings::read(kept, &state, &DevHome::of(tools).join("sessions"), config);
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
            .collect();
        let mac = mac_waits(tools, &apart);
        let seen = runner::Inputs {
            table,
            panes: &at.panes,
            sessions: &people,
            held: &held,
            gate: used.held.clone(),
            agy: &agy,
            mac: mac.as_ref().map_or(&[][..], Vec::as_slice),
            now,
        };
        let mut runners = runner::read_when(kept, tools, &apart, &seen, at.log.is_file());
        if held.stop.is_some() {
            runner::quiet(&mut runners);
        }
        let building_sessions = people
            .runner
            .iter()
            .filter(|s| matches!(s.label.as_str(), "build" | "plan"))
            .count();
        for (_, r) in &mut runners {
            if let Some(b) = r.as_mut().ok().and_then(|r| r.building.as_mut()) {
                b.note = transcripts::note_of(claude, &b.pid).unwrap_or_else(|| {
                    if building_sessions == 1 {
                        building::live_note(&state)
                    } else {
                        String::new()
                    }
                });
            }
        }
        let built = buildcosts::read_at(kept, tools, claude, now);
        let usual = ShipTimes::usual(&apart);
        let mut spent = itemcosts::read(kept, tools);
        itemcosts::backfill_quota_now(kept, tools, &mut spent);
        let still = table.as_ref().map_or(&[][..], Vec::as_slice);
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
            items: &spent,
            usual: &usual,
            watchdog: &dog.running,
        };
        let record = tools::record_for(kept, &state, 1);
        let mut flights = flight::read(kept, &with, now);
        let own = apart
            .iter()
            .find(|(key, _)| *key == "tools")
            .map_or(&[][..], |(_, l)| l.as_slice());
        flights.push((
            "tools",
            tools::read(
                kept,
                tools,
                &record,
                &people,
                &Spent {
                    built: &built,
                    items: &spent,
                },
                own,
                now,
            ),
        ));
        let sessions_text = kept.read(&state.join("sessions.json")).unwrap_or_default();
        for worker in LaneWorker::present(&sessions_text, panes)
            .into_iter()
            .filter(|w| w.row.0 == "tools")
        {
            let record = tools::record_for(kept, &state, worker.n);
            let own = apart
                .iter()
                .find(|(key, _)| *key == worker.key())
                .map_or(&[][..], |(_, l)| l.as_slice());
            flights.push((
                worker.key(),
                tools::read(
                    kept,
                    tools,
                    &record,
                    &people,
                    &Spent {
                        built: &built,
                        items: &spent,
                    },
                    own,
                    now,
                ),
            ));
        }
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
        read.insert(
            "item_costs".into(),
            json!(itemcosts::table(&spent, now, used.week_unit)),
        );
        read.insert(
            "item_history".into(),
            json!(itemcosts::histories(&spent, used.week_unit)),
        );
        read.insert("holds".into(), json!(held));
        read.insert("settings".into(), json!(set));
        read.insert("watchdog".into(), json!(dog));
        let health = kept
            .read(&state.join(crate::watchdog::healthlook::FILE))
            .map(|text| {
                crate::watchdog::healthlook::HealthLook::problems_of(&text)
                    .map_err(|why| why.to_string())
            });
        read.insert("health".into(), json!(health));
        let github_alerts = kept
            .read(&state.join(crate::watchdog::alerts::FILE))
            .map(|text| crate::watchdog::alerts::AlertState::of(&text).notices)
            .unwrap_or_default();
        read.insert("github_alerts".into(), json!(github_alerts));
        read.insert("sessions".into(), json!(people));
        read.insert("log".into(), json!(lines));
        let unit = used.week_unit;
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
            items: &spent,
            usual: &usual,
            unit,
            tools_ran: tools_build.map(|s| s.minutes),
            tools_spent,
            settings: Some(&set),
            log: &log,
        };
        let queues = queue::read(kept, tools, &runners, &record, &prices, now);
        let queued: Vec<(&str, usize)> =
            queues.iter().map(|(key, l)| (*key, l.rows.len())).collect();
        let own = apart
            .iter()
            .find(|(key, _)| *key == "queue")
            .map_or(&[][..], |(_, l)| l.as_slice());
        let failed = stuck::own_failed(tools, &test_dir, still);
        let mut rows = stuck::rows(&stuck::Seen {
            runners: &runners,
            queued: &queued,
            lines: own,
            own_failed: &failed,
            dog: &dog,
            stop: held.stop.is_some(),
            held: &held,
        });
        rows.extend(stuck::failed_marks(&state));
        rows.extend(stuck::crowded(&held));
        let lock = originlock::read(kept, &state, now.as_second());
        let mut made = done::read(kept, tools);
        done::price(&mut made.lanes, &prices, now);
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
        let (mut parked, later) = (parked::read(kept, tools), later::read(kept, tools));
        parked::price(&mut parked, &prices, now);
        let next_release = releases::read_next(
            kept,
            &releases::NextInputs {
                tools,
                log: &log,
                procs: still,
                queues: &queues,
                parked: &parked,
                now,
            },
        );
        let waiting = waiting::read(&parked);
        let job_rows = jobrows::read(kept, tools, zoned, panes, &dog, &people.runner, &held);
        let q = quota::read(kept, &state);
        let history = quota::read_history_kept(kept, &state);
        let agy_series = crate::usage::UsageCard::active_pool(&set).and_then(|pool| {
            let end = crate::paceview::week_end(pool, q.as_ref(), &history)?;
            let start = end - 7 * 24 * 3600;
            let raw = crate::paceview::raw_week_points(pool, q.as_ref(), &history, start, end);
            let brain = crate::cmds::files::agy_brain_dir(&at.home);
            let prw_db = at.home.join(".pr-watch/pr-watch.db");
            let rows = super::series::read_agy_rows(
                kept,
                tools,
                &brain,
                &prw_db,
                super::series::AgyWindow { pool, start, end },
                zoned.time_zone(),
            );
            super::series::agy_split(&raw, &rows, start, end)
        });
        let active_step = crate::sources::Sources::in_use(&set);
        let shares = match active_step {
            super::sources::Step::Subscription => match table {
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
            },
            super::sources::Step::Agy(pool, super::sources::Way::Subscription) => {
                if let Some(end) = crate::paceview::week_end(pool, q.as_ref(), &history) {
                    let start = end - 7 * 24 * 3600;
                    let brain = crate::cmds::files::agy_brain_dir(&at.home);
                    shares::read_agy(kept, tools, &brain, pool, start, end, zoned.time_zone())
                } else {
                    Ok(None)
                }
            }
            _ => Ok(None),
        };
        let mut unread = done::unread(&made);
        unread.extend(held.unread());
        unread.extend(set.unread());
        unread.extend(dog.unread());
        unread.extend(people.unread());
        unread.extend(lines.as_ref().err().map(|why| format!("Log: {why}")));
        unread.extend(runner::unread(&runners));
        unread.extend(mac_unread(&mac));
        unread.extend(flight::unread(&flights));
        unread.extend(job.as_ref().err().map(|why| format!("Tests job: {why}")));
        unread.extend(errors::unread(&found));
        unread.extend(used.unread_for(set.on));
        if active_step == super::sources::Step::Subscription {
            unread.extend(shares.as_ref().err().map(|why| format!("Shares: {why}")));
        }
        unread.extend(released.bad.iter().cloned());
        unread.extend(items::unread("Queue", &queues));
        unread.extend(items::unread("Parked", &parked));
        unread.extend(items::unread("Later", &later));
        unread.extend(waiting.unread());
        unread.extend(
            job_rows
                .iter()
                .filter_map(|j| j.why.as_ref().map(|why| format!("{}: {why}", j.name))),
        );
        unread.extend(lock.as_ref().err().map(|why| format!("Builds: {why}")));
        read.insert("runners".into(), Self::by_key(&runners));
        read.insert("flights".into(), Self::by_key(&flights));
        read.insert("tests_job".into(), json!(job));
        read.insert("errors".into(), json!(found));
        read.remove("errors_counts");
        read.insert("releases".into(), json!(released));
        read.insert("next_release".into(), json!(next_release));
        read.insert("systems".into(), json!(red));
        read.insert("usage".into(), json!(used));
        read.insert("quota".into(), json!(q));
        read.insert("quota_history".into(), json!(&*history));
        read.insert("agy_series".into(), json!(agy_series));
        read.insert("shares".into(), json!(shares));
        read.remove("web");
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
