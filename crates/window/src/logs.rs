use crate::errors::{Reveal, Severity};
use crate::logdays::{Day, LogDays};
use crate::logrow::LogRow;
use crate::logspane::LogsGo;
use crate::prw::Prw;
use crate::reading::Reading;
use prw_types::{clock, PrNumber};
use serde::Deserialize;
use std::collections::HashSet;
use std::sync::mpsc::Receiver;

pub const LOGS_EVERY: f64 = 3.0;

pub const SCROLLED_DOWN: f32 = 24.0;

pub const ALL: &str = "All";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogName {
    Events,
    Errors,
}

impl LogName {
    pub const ALL: [LogName; 2] = [LogName::Events, LogName::Errors];

    pub fn key(self) -> &'static str {
        match self {
            LogName::Events => "events",
            LogName::Errors => "errors",
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            LogName::Events => "Events",
            LogName::Errors => "Errors",
        }
    }

    fn filtered_by(self, line: &LogLine) -> Option<&str> {
        match self {
            LogName::Events => line.repo.as_deref(),
            LogName::Errors => Some(line.source.as_str()),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct LogLine {
    pub n: i64,
    pub at: String,
    pub repo: Option<String>,
    pub number: Option<PrNumber>,
    pub url: Option<String>,
    pub kind: String,
    pub text: String,
    pub details: Vec<String>,
    pub severity: String,
    pub source: String,
    pub message: String,
    pub detail: Option<String>,
}

impl LogLine {
    pub fn when<'a>(&'a self, now: i64, more: impl IntoIterator<Item = &'a str>) -> String {
        let mut when = String::new();
        let mut part = |part: &str| {
            if part.is_empty() {
                return;
            }
            if !when.is_empty() {
                when.push_str(" · ");
            }
            when.push_str(part);
        };
        match clock::parse(&self.at) {
            Some(secs) => {
                part(&clock::local_time(secs));
                part(&LogRow::ago(secs, now));
            }
            None => part(&self.at),
        }
        more.into_iter().for_each(part);
        when
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct LogsAnswer {
    pub name: String,
    pub file: String,
    pub path: String,
    pub lines: Vec<LogLine>,
    pub end: i64,
    pub older: bool,
    pub total: Option<usize>,
    pub reset: bool,
}

impl LogsAnswer {
    pub fn parse(body: &str) -> Result<LogsAnswer, serde_json::Error> {
        serde_json::from_str(body)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Last,
    After(i64),
    Before(i64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogsAsk {
    pub name: LogName,
    pub which: Which,
}

impl LogsAsk {
    pub fn query(&self) -> String {
        let name = self.name.key();
        match self.which {
            Which::Last => format!("name={name}"),
            Which::After(end) => format!("name={name}&after={end}"),
            Which::Before(n) => format!("name={name}&before={n}"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogFilter {
    pub repo: Option<String>,
    pub words: String,
    pub severity: Option<Severity>,
    pub source: Option<String>,
}

impl LogFilter {
    pub fn shows(&self, name: LogName, line: &LogLine) -> bool {
        match name {
            LogName::Events => self.shows_event(line),
            LogName::Errors => self.shows_error(line),
        }
    }

    fn shows_event(&self, line: &LogLine) -> bool {
        if self
            .repo
            .as_ref()
            .is_some_and(|repo| line.repo.as_ref() != Some(repo))
        {
            return false;
        }
        let number = line.number.map(|number| format!("#{number}"));
        let hay = [line.repo.clone(), number, Some(line.text.clone())]
            .into_iter()
            .flatten()
            .chain(line.details.iter().cloned())
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        self.words
            .split_whitespace()
            .all(|word| hay.contains(&word.to_lowercase()))
    }

    fn shows_error(&self, line: &LogLine) -> bool {
        self.severity
            .is_none_or(|severity| line.severity == severity.key())
            && self
                .source
                .as_ref()
                .is_none_or(|source| line.source == *source)
    }
}

#[derive(Clone, Copy)]
enum Wanted {
    Last,
    After,
    Before,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Took {
    Nothing,
    Replaced,
    Added(usize),
    Older,
    Failed,
}

pub struct LogFollow {
    name: LogName,
    pub lines: Vec<LogLine>,
    end: i64,
    pub older: bool,
    pub total: usize,
    pub file: String,
    pub failed: Option<String>,
    pub fresh: usize,
    pub names: Vec<String>,
    version: u64,
    loaded: bool,
    reading: Option<(Wanted, Receiver<Result<LogsAnswer, String>>)>,
    next: f64,
}

impl LogFollow {
    pub fn new(name: LogName) -> Self {
        LogFollow {
            name,
            lines: Vec::new(),
            end: 0,
            older: false,
            total: 0,
            file: String::new(),
            failed: None,
            fresh: 0,
            names: vec![ALL.to_string()],
            version: 0,
            loaded: false,
            reading: None,
            next: 0.0,
        }
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    pub fn is_loaded(&self) -> bool {
        self.loaded
    }

    pub fn read_now(&mut self, prw: &dyn Prw) {
        if self.reading.is_some() {
            return;
        }
        let (wanted, which) = if self.loaded {
            (Wanted::After, Which::After(self.end))
        } else {
            (Wanted::Last, Which::Last)
        };
        let ask = LogsAsk {
            name: self.name,
            which,
        };
        self.reading = Some((wanted, prw.logs(ask)));
    }

    pub fn due(&mut self, prw: &dyn Prw, now: f64) {
        if now >= self.next {
            self.read_now(prw);
        }
    }

    pub fn read_older(&mut self, prw: &dyn Prw) {
        let Some(first) = self.lines.first().filter(|_| self.older) else {
            return;
        };
        if self.reading.is_some() {
            return;
        }
        let ask = LogsAsk {
            name: self.name,
            which: Which::Before(first.n),
        };
        self.reading = Some((Wanted::Before, prw.logs(ask)));
    }

    pub fn take(
        &mut self,
        now: f64,
        scrolled_down: bool,
        shows: impl Fn(&LogLine) -> bool,
    ) -> Took {
        let Some((wanted, rx)) = &self.reading else {
            return Took::Nothing;
        };
        let wanted = *wanted;
        let Some(result) = Reading::recv(rx, "Reading the log") else {
            return Took::Nothing;
        };
        self.reading = None;
        self.next = now + LOGS_EVERY;
        match result {
            Ok(answer) => {
                self.failed = None;
                self.apply(wanted, answer, scrolled_down, shows)
            }
            Err(why) => {
                self.failed = Some(why);
                Took::Failed
            }
        }
    }

    fn apply(
        &mut self,
        wanted: Wanted,
        answer: LogsAnswer,
        scrolled_down: bool,
        shows: impl Fn(&LogLine) -> bool,
    ) -> Took {
        if !answer.file.is_empty() {
            self.file = answer.file.clone();
        }
        let took = match wanted {
            Wanted::Last => self.replace(answer),
            Wanted::After if answer.reset => self.replace(answer),
            Wanted::After => {
                self.end = answer.end;
                if answer.lines.is_empty() {
                    return Took::Added(0);
                }
                let added = answer.lines.iter().filter(|line| shows(line)).count();
                self.total += answer.lines.len();
                self.lines.extend(answer.lines);
                if scrolled_down {
                    self.fresh += added;
                }
                Took::Added(added)
            }
            Wanted::Before => {
                self.older = answer.older;
                if answer.lines.is_empty() {
                    return Took::Older;
                }
                let mut lines = answer.lines;
                lines.append(&mut self.lines);
                self.lines = lines;
                Took::Older
            }
        };
        self.version += 1;
        self.names = self.named();
        took
    }

    fn named(&self) -> Vec<String> {
        let mut names: Vec<&str> = self
            .lines
            .iter()
            .filter_map(|line| self.name.filtered_by(line))
            .filter(|name| !name.is_empty())
            .collect();
        names.sort_unstable();
        names.dedup();
        std::iter::once(ALL)
            .chain(names)
            .map(String::from)
            .collect()
    }

    fn replace(&mut self, answer: LogsAnswer) -> Took {
        self.total = answer.total.unwrap_or(answer.lines.len());
        self.end = answer.end;
        self.older = answer.older;
        self.lines = answer.lines;
        self.fresh = 0;
        self.loaded = true;
        Took::Replaced
    }

    pub fn next_wait(&self, now: f64) -> Option<f64> {
        self.reading.is_none().then(|| (self.next - now).max(0.0))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LogScroll {
    pub offset: f32,
    pub height: f32,
    pub held: bool,
    pub to: Option<f32>,
}

impl LogScroll {
    pub fn is_down(&self) -> bool {
        self.offset >= SCROLLED_DOWN
    }

    pub fn top(&mut self) {
        self.to = Some(0.0);
    }
}

pub struct LogsState {
    pub picked: LogName,
    pub events: LogFollow,
    pub errors: LogFollow,
    pub filter: LogFilter,
    pub details: HashSet<i64>,
    pub scroll: LogScroll,
    kept: LogDays,
    was_shown: bool,
}

impl Default for LogsState {
    fn default() -> Self {
        LogsState {
            picked: LogName::Events,
            events: LogFollow::new(LogName::Events),
            errors: LogFollow::new(LogName::Errors),
            filter: LogFilter::default(),
            details: HashSet::new(),
            scroll: LogScroll::default(),
            kept: LogDays::default(),
            was_shown: false,
        }
    }
}

impl LogsState {
    pub fn follow(&self) -> &LogFollow {
        match self.picked {
            LogName::Events => &self.events,
            LogName::Errors => &self.errors,
        }
    }

    fn follow_of(&mut self, name: LogName) -> &mut LogFollow {
        match name {
            LogName::Events => &mut self.events,
            LogName::Errors => &mut self.errors,
        }
    }

    fn follow_mut(&mut self) -> &mut LogFollow {
        self.follow_of(self.picked)
    }

    pub fn is_reading(&self) -> bool {
        self.events.is_reading() || self.errors.is_reading()
    }

    pub fn days(&mut self, now: i64) -> (&[Day], &LogFollow) {
        let follow = match self.picked {
            LogName::Events => &self.events,
            LogName::Errors => &self.errors,
        };
        if !self
            .kept
            .fits(self.picked, follow.version(), &self.filter, now)
        {
            self.kept = LogDays::of(
                self.picked,
                follow.version(),
                &follow.lines,
                &self.filter,
                now,
            );
        }
        (self.kept.days(), follow)
    }

    pub fn pick(&mut self, prw: &dyn Prw, name: LogName) {
        self.picked = name;
        self.scroll = LogScroll::default();
        self.follow_mut().read_now(prw);
    }

    pub fn older(&mut self, prw: &dyn Prw) {
        self.follow_mut().read_older(prw);
    }

    pub fn seen(&mut self) {
        self.follow_mut().fresh = 0;
    }

    pub fn to_newest(&mut self) {
        self.scroll.top();
        self.seen();
    }

    pub fn poll(&mut self, prw: &dyn Prw, now: f64, shown: bool) {
        let opened = shown && !self.was_shown;
        self.was_shown = shown;
        let scrolled_down = self.scroll.is_down();
        let picked = self.picked;
        let filter = &self.filter;
        let follows = [
            (LogName::Events, &mut self.events),
            (LogName::Errors, &mut self.errors),
        ];
        for (name, follow) in follows {
            let here = name == picked;
            let took = follow.take(now, here && scrolled_down, |line| filter.shows(name, line));
            if !here {
                continue;
            }
            match took {
                Took::Replaced => self.scroll.top(),
                Took::Added(added) if added > 0 && scrolled_down => self.scroll.held = true,
                Took::Added(_) | Took::Older | Took::Failed | Took::Nothing => {}
            }
        }
        if opened {
            self.follow_mut().read_now(prw);
        } else if shown {
            self.follow_mut().due(prw, now);
        }
    }

    pub fn next_wait(&self, now: f64, shown: bool) -> Option<f64> {
        if shown {
            self.follow().next_wait(now)
        } else {
            None
        }
    }

    pub fn go(&mut self, go: LogsGo, prw: &dyn Prw) -> Option<Reveal> {
        match go {
            LogsGo::Pick(name) => {
                self.pick(prw, name);
                None
            }
            LogsGo::Older => {
                self.older(prw);
                None
            }
            LogsGo::ShowFile(name) => Some(Reveal::Log(name)),
        }
    }
}
