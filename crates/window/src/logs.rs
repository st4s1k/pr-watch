// The Logs pane's data: the wire types of `GET /api/logs` (the events log and the errors log, one line each, oldest first)
// and the state that follows them as the page's Logs sheet did: the last lines first, then the lines written since, and
// older ones on request. Each log keeps its own rows, so a switch back finds them where they were. The window works out
// nothing of the lines: the order, the offsets and the counts are what `prw` gave.
use crate::errors::Severity;
use crate::logdays::{Day, LogDays};
use crate::logrow::LogRow;
use crate::prw::Prw;
use prw_core::clock;
use serde::Deserialize;
use std::collections::HashSet;
use std::sync::mpsc::{Receiver, TryRecvError};

/// How often an open log asks for the lines written since, in seconds.
pub const LOGS_EVERY: f64 = 3.0;

/// How far down the list a view must be scrolled to stop following the newest row, in points.
pub const SCROLLED_DOWN: f32 = 24.0;

pub const ALL: &str = "All";

/// The two logs the pane follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogName {
    Events,
    Errors,
}

impl LogName {
    pub const ALL: [LogName; 2] = [LogName::Events, LogName::Errors];

    /// The name `prw` keeps it under: `name=` of the address.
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

/// One line of a log: an event of the events log or an occurrence of the errors log. Each has its own fields; the rest
/// stay empty.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct LogLine {
    /// Its place in the log, which a read of older lines or of newer ones names. An event's is its byte offset in the file
    /// (the archived days count back from -1), an error's its row.
    pub n: i64,
    /// When, as the log keeps it (UTC).
    pub at: String,
    pub repo: Option<String>,
    pub number: Option<u64>,
    pub url: Option<String>,
    /// An event's kind (comment, approval, merge, closed, red-check, update) and what it says.
    pub kind: String,
    pub text: String,
    pub details: Vec<String>,
    /// An error's severity, source, message and detail.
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

/// The whole `GET /api/logs` answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct LogsAnswer {
    pub name: String,
    /// The file's name, and its whole path.
    pub file: String,
    pub path: String,
    /// Oldest first.
    pub lines: Vec<LogLine>,
    /// Where the next read of newer lines starts (`after=`).
    pub end: i64,
    /// Whether lines older than these are kept.
    pub older: bool,
    /// How many lines the log has; only on a read of the last lines.
    pub total: Option<usize>,
    /// The file is a new one: these lines replace what was read.
    pub reset: bool,
}

impl LogsAnswer {
    pub fn parse(body: &str) -> Result<LogsAnswer, serde_json::Error> {
        serde_json::from_str(body)
    }
}

/// Which lines a read asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    /// The last ones.
    Last,
    /// The ones written after `end` of the last answer.
    After(i64),
    /// The ones before line `n`.
    Before(i64),
}

/// What the Logs pane asks of `prw`: one log, and which of its lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogsAsk {
    pub name: LogName,
    pub which: Which,
}

impl LogsAsk {
    /// The address's query.
    pub fn query(&self) -> String {
        let name = self.name.key();
        match self.which {
            Which::Last => format!("name={name}"),
            Which::After(end) => format!("name={name}&after={end}"),
            Which::Before(n) => format!("name={name}&before={n}"),
        }
    }
}

/// The filters of the pane: Repo and a few words for Events, Severity and Source for Errors. Each log reads only its own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogFilter {
    pub repo: Option<String>,
    pub words: String,
    pub severity: Option<Severity>,
    pub source: Option<String>,
}

impl LogFilter {
    /// Whether `line` of the log `name` passes: an event by its repo and by every word in what it says (its repo, `#number`,
    /// text and details, in any case), an error by its severity and source.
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

/// What a read of one log was for.
#[derive(Clone, Copy)]
enum Wanted {
    Last,
    After,
    Before,
}

/// What an answer changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Took {
    Nothing,
    /// The lines were replaced: the first read, or a new file.
    Replaced,
    /// Newer lines came; this many pass the filter.
    Added(usize),
    /// Older lines came, and go under what was read.
    Older,
    Failed,
}

/// One log as it is followed. It keeps its rows, the place its next read starts, and why a read failed.
pub struct LogFollow {
    name: LogName,
    /// Oldest first, as `prw` gave them.
    pub lines: Vec<LogLine>,
    end: i64,
    /// Whether older lines are kept.
    pub older: bool,
    /// How many lines the log has: the foot's count.
    pub total: usize,
    pub file: String,
    pub failed: Option<String>,
    /// The new lines that came on top while the view was scrolled down and not yet seen.
    pub fresh: usize,
    pub names: Vec<String>,
    version: u64,
    loaded: bool,
    reading: Option<(Wanted, Receiver<Result<LogsAnswer, String>>)>,
    /// When the next follow is due, on egui's clock.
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

    /// Whether a read of the log is in flight.
    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    /// Whether the log has been read once: before that the pane says it is reading.
    pub fn is_loaded(&self) -> bool {
        self.loaded
    }

    /// Reads at once: the last lines while none were read, else the lines written since. One read at a time.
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

    /// Reads when the next follow is due.
    pub fn due(&mut self, prw: &dyn Prw, now: f64) {
        if now >= self.next {
            self.read_now(prw);
        }
    }

    /// Asks for the lines before the oldest one read: Show older. Nothing while a read runs or no older line is kept.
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

    /// Takes the answer that has come. `scrolled_down` is whether the view is scrolled away from the newest row and
    /// `shows` whether the filter lets a line through: new lines the view cannot see are counted, for the "N new" link.
    pub fn take(
        &mut self,
        now: f64,
        scrolled_down: bool,
        shows: impl Fn(&LogLine) -> bool,
    ) -> Took {
        let Some((wanted, receiver)) = &self.reading else {
            return Took::Nothing;
        };
        let wanted = *wanted;
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return Took::Nothing,
            Err(TryRecvError::Disconnected) => {
                Err("Reading the log ended without an answer".into())
            }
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

    /// Seconds until the next follow is due; none while a read runs.
    pub fn next_wait(&self, now: f64) -> Option<f64> {
        self.reading.is_none().then(|| (self.next - now).max(0.0))
    }
}

/// Where the list is scrolled, and what the pane is to do with it in its next frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LogScroll {
    /// How far down the list is, as the pane drew it last.
    pub offset: f32,
    /// How tall its content was.
    pub height: f32,
    /// Lines came on top while scrolled down: the view holds still under them, which the pane does once it knows how much
    /// taller the content is.
    pub held: bool,
    /// Where the list is to be put in its next frame.
    pub to: Option<f32>,
}

impl LogScroll {
    pub fn is_down(&self) -> bool {
        self.offset >= SCROLLED_DOWN
    }

    /// The list goes back to its newest row.
    pub fn top(&mut self) {
        self.to = Some(0.0);
    }
}

/// What the window keeps of Logs: which log is picked, each log's rows, the filters, which errors have their details open,
/// and where the list is scrolled. Nothing here is saved.
pub struct LogsState {
    pub picked: LogName,
    pub events: LogFollow,
    pub errors: LogFollow,
    pub filter: LogFilter,
    /// The errors whose Details are open, by their place in the log.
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
    /// The picked log.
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

    /// Switches to another log and reads it at once.
    pub fn pick(&mut self, prw: &dyn Prw, name: LogName) {
        self.picked = name;
        self.scroll = LogScroll::default();
        self.follow_mut().read_now(prw);
    }

    /// Show older, on the picked log.
    pub fn older(&mut self, prw: &dyn Prw) {
        self.follow_mut().read_older(prw);
    }

    /// The lines that came on top are seen: the "N new" link goes.
    pub fn seen(&mut self) {
        self.follow_mut().fresh = 0;
    }

    /// The "N new" link, or a filter changed: the list goes up to the newest row, and what came on top is seen.
    pub fn to_newest(&mut self) {
        self.scroll.top();
        self.seen();
    }

    /// Takes the answer that has come of each log, and reads the picked log while it shows (`shown`): at once as it comes
    /// into view, then every `LOGS_EVERY` seconds. The log that is not picked is not read, but a read it had in flight when
    /// another was picked is taken, so none stays in flight. Only the picked log moves the list.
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

    /// Seconds until something is due by itself: the picked log's next follow.
    pub fn next_wait(&self, now: f64, shown: bool) -> Option<f64> {
        if shown {
            self.follow().next_wait(now)
        } else {
            None
        }
    }
}
