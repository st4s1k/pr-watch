use super::buildcosts;
use super::buildspan;
use super::donegit::{git, kept_git, shown_at, MAIN};
use super::flight::{hm, item_file, units, Ctx, Flight, ItemFile};
use super::fold::Fold;
use super::hang;
use super::itemcosts;
use super::items::same_title;
use super::items::{dots_off, Kind, Size};
use super::lanes::stamp_at;
use super::parts;
use super::partsrow::{self, Where};
use super::planstep;
use super::procs;
use super::runners::{self, Rerun};
use super::ship::ShipTimes;
use super::shipping::{replayed_at, Ship, StageState, CHECKED, RELEASE};
use super::stagelog::Opens;
use super::stages::{self, Stage, StageName};
use super::when::When;
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::Error;
use jiff::tz::TimeZone;
use jiff::SignedDuration;
use num_traits::ToPrimitive;
use std::path::Path;

pub(super) struct Testing {
    pub commit: String,
    pub title: String,
    pub secs: u64,
    pub expected: Option<f64>,
    pub ends: String,
}

pub(super) fn testing_stage(t: &Testing) -> Stage {
    let expected = super::buildcosts::round(t.expected.unwrap_or(35.0 * 60.0) / 60.0, 0);
    let minutes = t.secs / 60;
    let ends = if t.ends.is_empty() {
        String::new()
    } else {
        format!(" · ends {}", t.ends)
    };
    Stage::new(
        StageName::Check,
        StageState::Running,
        minutes.to_string(),
        format!("of ~{expected} min"),
        format!("the full suite{ends}"),
        expected.max(minutes.to_f64().unwrap_or_default()),
    )
    .fraction((t.secs.to_f64().unwrap_or_default() / (expected * 60.0)).min(0.95))
}

pub(super) fn rerun_stage(r: &Rerun) -> Stage {
    Stage::new(
        StageName::Check,
        StageState::Running,
        r.minutes.to_string(),
        "min",
        format!("rerunning {} alone", r.what),
        35.0,
    )
    .fraction(0.5)
}

pub(super) fn own_suites(c: &Ctx) -> Result<(Option<Testing>, Option<Rerun>), Error> {
    let work = c.with.test_dir;
    let mine = procs::suites_in(c.with.table, work)?;
    let rerun = runners::rerunning(&mine);
    let Some(full) = runners::own_suite(&mine) else {
        return Ok((None, rerun));
    };
    let commit = git(
        work,
        &["rev-parse", "--short", "HEAD"],
        "git rev-parse of the test checkout",
    )?
    .trim()
    .to_string();
    let subject = git(
        work,
        &["log", "-1", "--format=%s"],
        "git log of the test checkout",
    )?;
    let ran = lazy_regex::regex!(r"Ran \d+ tests in ([\d.]+)s");
    let all: Vec<f64> = ran
        .captures_iter(&c.lines.join("\n"))
        .filter_map(|m| m[1].parse().ok())
        .collect();
    let last = &all[all.len().saturating_sub(3)..];
    let mean = (!last.is_empty())
        .then(|| last.iter().sum::<f64>() / last.len().to_f64().unwrap_or_default());
    let expected = mean.map(|m| buildcosts::round(m, 0) + 90.0);
    let ends = mean.map_or(String::new(), |m| {
        let ran = full.secs.to_f64().unwrap_or_default();
        hm(c.now + SignedDuration::from_secs_f64((m - ran).max(0.0) + 90.0))
    });
    let title = super::shipping::title(&subject);
    Ok((
        Some(Testing {
            commit,
            title,
            secs: full.secs,
            expected,
            ends,
        }),
        rerun,
    ))
}

fn next_version(kept: &mut Kept, repo: &Path, sha: &str) -> Result<Option<String>, Error> {
    let tags = kept_git(kept, repo, MAIN, &["tag", "--sort=-v:refname"], "git tag")?;
    let Some(last) = tags.lines().find(|t| RELEASE.is_match(t)) else {
        return Ok(None);
    };
    let n: Vec<u32> = last[1..]
        .split('.')
        .filter_map(|p| p.parse().ok())
        .collect();
    let changelog = shown_at(kept, repo, sha, "CHANGELOG.md").unwrap_or_default();
    let unreleased = changelog
        .split_once("## Unreleased")
        .map_or("", |(_, rest)| rest.split("\n## ").next().unwrap_or(""));
    Ok(Some(if unreleased.contains("**Added**") {
        format!("minor, v{}.{}.0", n[0], n[1] + 1)
    } else {
        format!("patch, v{}.{}.{}", n[0], n[1], n[2] + 1)
    }))
}

fn release_eta(
    own: &Ship,
    check: &Stage,
    t: Option<&Testing>,
    u: &hang::Usual,
    now: jiff::Timestamp,
) -> String {
    let after = |from: jiff::Timestamp, minutes: f64| {
        hm(from + SignedDuration::from_secs_f64(minutes.max(0.0) * 60.0))
    };
    if let (StageState::Running, Some(cut)) = (own.release, &own.cut) {
        return after(now, u.release - cut.minutes.to_f64().unwrap_or_default());
    }
    if own.release != StageState::Waits || own.later {
        return String::new();
    }
    let both = u.push + u.release;
    match t.filter(|t| !t.ends.is_empty()) {
        Some(t) => {
            let (h, m) = t.ends.split_once(':').map_or((0, 0), |(h, m)| {
                (h.parse().unwrap_or(0), m.parse().unwrap_or(0))
            });
            let today = now.to_zoned(jiff::tz::TimeZone::system());
            today
                .with()
                .hour(h)
                .minute(m)
                .second(0)
                .subsec_nanosecond(0)
                .build()
                .map_or(String::new(), |end| after(end.timestamp(), both))
        }
        None if check.state == StageState::Done => after(
            now,
            (if own.push == StageState::Done {
                0.0
            } else {
                u.push
            }) + u.release,
        ),
        None => String::new(),
    }
}

fn bugs_held(c: &Ctx, commit: &str, from: usize) -> u32 {
    let held = format!("  {commit} not pushed: ");
    c.lines
        .iter()
        .skip(from)
        .find_map(|l| {
            let (_, why) = l.split_once(&held)?;
            why.trim_end().strip_suffix(" bugs queued")?.parse().ok()
        })
        .map_or(0, |said| match c.runner.bugs_wait {
            0 => said,
            now => now,
        })
}

pub(super) fn shipped(
    kept: &mut Kept,
    c: &Ctx,
    u: &hang::Usual,
    ship: Option<&Ship>,
    t: Option<&Testing>,
    rerun: Option<&Rerun>,
) -> Result<Flight, Error> {
    let repo = c.with.tools.join("..");
    let (commit, title) = match (t, ship) {
        (Some(t), _) => (
            t.commit.chars().take(7).collect::<String>(),
            t.title.clone(),
        ),
        (None, Some(s)) => (s.commit.chars().take(7).collect(), s.title.clone()),
        (None, None) => return Err(Error::Unread("nothing is being shipped".into())),
    };
    let own = ship
        .cloned()
        .unwrap_or_else(|| Ship::begun(commit.clone(), title.clone(), StageState::Running));
    let at = c
        .lines
        .iter()
        .rposition(|l| CHECKED.is_match(l) && l.contains(&commit))
        .or_else(|| replayed_at(c.lines, &commit))
        .unwrap_or(c.lines.len().saturating_sub(1));
    let span = buildspan::span(kept, &repo, c.lines, &commit, at, &title);
    let item = span.item.clone().unwrap_or_else(|| title.clone());
    let took = span.from.zip(span.to).map(|(from, to)| {
        buildcosts::round(
            (to.as_millisecond() - from.as_millisecond())
                .to_f64()
                .unwrap_or_default()
                / 60_000.0,
            0,
        )
    });
    let now = c.now.to_zoned(TimeZone::system());
    let said = |at| When::said(at, &now);
    let line_said = |line: &str| stamp_at(line).map_or(String::new(), said);
    let times = span
        .from
        .zip(span.to)
        .map(|(from, to)| (said(from), said(to)));
    let built_row = super::flight::finished(c, &commit, &item);
    let build = stages::built(took, times.as_ref().map(|(a, b)| (a.as_str(), b.as_str())))
        .ended_session(
            built_row.map_or("", |b| b.sid.as_str()),
            built_row.is_some_and(|b| b.source.cli() == prw_core::cli::Cli::Agy),
            built_row.map_or_else(std::path::PathBuf::new, |b| b.live.clone()),
        );
    let fixing = c
        .with
        .sessions
        .runner
        .iter()
        .any(|s| s.lane == c.row.own && s.label == "fix");
    let check = match (t, rerun) {
        (Some(t), _) => testing_stage(t),
        (None, Some(r)) => rerun_stage(r),
        (None, None) => stages::check(
            &own,
            &hm(hang::since(c.now, own.secs.unwrap_or(0))),
            &line_said(&own.checked),
            fixing,
        )?,
    };
    let pushed_line = own
        .pushed
        .as_deref()
        .and_then(|p| {
            c.lines
                .iter()
                .rev()
                .find(|l| ShipTimes::pushed_sha(l) == Some(p))
        })
        .or_else(|| {
            c.lines
                .iter()
                .rev()
                .find(|l| ShipTimes::pushed_sha(l).is_some())
        });
    let at_push = pushed_line
        .filter(|_| own.push == StageState::Done)
        .map_or(String::new(), |l| line_said(l));
    let unpushed = own.push != StageState::Done;
    let next = if unpushed && own.release == StageState::Waits && !own.later && !own.nothing {
        next_version(kept, &repo, &commit)?
    } else {
        None
    };
    let push = stages::push(&own, &at_push, bugs_held(c, &commit, at), u.push)?;
    let push = if own.push == StageState::Waits {
        push
    } else {
        push.opens(Opens::push(&own))
    };
    let release = stages::release(&own, next.as_deref(), u.release)?;
    let release = if own.release == StageState::Waits {
        release
    } else {
        release.opens(Opens::release(&own, c.with.log))
    };
    let release_eta = release_eta(&own, &check, t, u, c.now);
    let until_checked = c.lines.get(..=at).unwrap_or_default();
    let plan = planstep::seen(kept, c.with.tools, until_checked, c.row.folder, &item)
        .map(|p| stages::plan_stage(p, 0.0, &now));
    let mut all: Vec<Stage> = plan
        .into_iter()
        .chain([build, check, push, release])
        .collect();
    c.mark(&mut all, ship.and_then(|s| c.stuck_ship(u, s)));
    let ItemFile {
        id,
        size,
        kind,
        raw,
        md: parts,
        priority,
    } = item_file(kept, c, &item);
    let place = Where {
        repo: &repo,
        plans: &DevHome::of(c.with.tools).join("state/plans"),
        lane: c.row.folder,
        tip: &commit,
        checks: own.push != StageState::Done,
    };
    let next_builds = c
        .runner
        .building
        .as_ref()
        .is_some_and(|b| same_title(&b.item, &item));
    let since = if own.push != StageState::Done && !next_builds {
        times.as_ref().map_or("", |t| t.0.as_str())
    } else {
        ""
    };
    let mut row = if id.is_empty() {
        None
    } else {
        partsrow::read(kept, &place, &id, &raw, &item, c.lines, since, c.now)
    };
    if let (Some(row), Some(line), StageState::Done) = (row.as_mut(), pushed_line, own.push) {
        partsrow::last_pushed(row, line);
    }
    if let Some(row) = row.as_mut() {
        partsrow::ended(row, c.lines);
    }
    let sized = (
        size.map_or("", Size::word),
        kind.as_ref().map_or("", Kind::word),
    );
    let source = built_row.map_or(super::sources::Step::Subscription, |b| b.source);
    let estimate = super::flight::step_estimate(
        built_row,
        c.with.items,
        c.with.built,
        source,
        sized.0,
        sized.1,
    );
    Ok(Flight {
        item: Fold {
            title: &dots_off(&item),
            parts: &parts,
        }
        .checked(&own, &c.lines[at..])
        .unwrap_or_else(|| parts::in_flight(&dots_off(&item), &raw, Some(&title))),
        commit: commit.clone(),
        pushed: own.pushed.clone(),
        size,
        kind: kind.clone(),
        units: units(c, None, &commit, &item),
        usual: (source == super::sources::Step::Subscription)
            .then(|| {
                itemcosts::estimate(
                    c.with.items,
                    c.with.built,
                    source,
                    sized.0,
                    sized.1,
                    ("", ""),
                )
            })
            .flatten(),
        stages: all,
        since: String::new(),
        by: None,
        release_eta,
        priority,
        check_logs: super::flight::ship_logs(&commit),
        parts: row,
        step: None,
        earlier: String::new(),
        source: Some(source),
        estimate,
    })
}
