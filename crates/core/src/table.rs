//! A state table as data: its states (word, owner, time limit, end) and its rows (from, event, to, who may send
//! it). Each feature crate keeps its tables as enums with exhaustive matches (no `_` arm) and builds the data from
//! them with `build`; the door, `prw tables` and the checks read only the data.
use rusqlite::Connection;

use crate::check::{Place, Step};
use crate::session::Kind;
use crate::TableError;

/// An enum of states with `ALL`, its list, made from the same names: the list cannot miss a state.
#[macro_export]
macro_rules! states {
    ($(#[$meta:meta])* $name:ident { $($variant:ident),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name {
            $($variant),+
        }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];
        }
    };
}

/// An enum of words, each variant with the word it is written as: `ALL`, `as_str`, and `parse` for a word that
/// arrives as text (a click, the CLI, a stored row). A word that names no variant parses to none.
#[macro_export]
macro_rules! worded {
    ($(#[$meta:meta])* $name:ident { $($(#[$doc:meta])* $variant:ident = $word:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name {
            $($(#[$doc])* $variant),+
        }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            pub const fn as_str(self) -> &'static str {
                match self {
                    $($name::$variant => $word),+
                }
            }

            pub fn parse(word: &str) -> Option<$name> {
                match word {
                    $($word => Some($name::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

/// An enum of a table's events, each with the word the table, the log and the db keep (`worded!`).
#[macro_export]
macro_rules! events {
    ($(#[$meta:meta])* $name:ident { $($variant:ident = $word:literal),+ $(,)? }) => {
        $crate::worded! {
            $(#[$meta])*
            $name { $($variant = $word),+ }
        }

        impl $crate::state::Event for $name {
            const ALL: &'static [$name] = <$name>::ALL;

            fn word(self) -> &'static str {
                self.as_str()
            }
        }
    };
}

/// Who sends a move: you, the app, the check, or a session by its id. `--by` names one: `you`, `app`, `check`, or
/// `session:<id>`, and the stored rows keep that text (`Display`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who<'a> {
    You,
    App,
    Check,
    Session(&'a str),
}

impl<'a> Who<'a> {
    /// In a link's list of who may send it: every session, whatever its id.
    pub const ANY_SESSION: Who<'static> = Who::Session("");

    /// The kind of sender, as `prw tables` says it.
    pub fn word(self) -> &'static str {
        match self {
            Who::You => "you",
            Who::App => "app",
            Who::Check => "check",
            Who::Session(_) => "session",
        }
    }

    /// The sender `by` names: its kind up to a `:`, a session's id after it.
    pub fn of(by: &'a str) -> Option<Who<'a>> {
        let (kind, id) = by.split_once(':').unwrap_or((by, ""));
        match kind {
            "you" => Some(Who::You),
            "app" => Some(Who::App),
            "check" => Some(Who::Check),
            "session" => Some(Who::Session(id)),
            _ => None,
        }
    }

    /// Whether `allowed`, a link's list, lets this sender send: a session does where a session may, whatever its id.
    pub fn is_among(self, allowed: &[Who]) -> bool {
        allowed
            .iter()
            .any(|may| matches!((self, *may), (Who::Session(_), Who::Session(_))) || self == *may)
    }
}

impl std::fmt::Display for Who<'_> {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Who::Session(id) => write!(out, "session:{id}"),
            Who::You | Who::App | Who::Check => out.write_str(self.word()),
        }
    }
}

/// Who a state waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    You,
    App,
    Github,
    /// A session of this kind.
    Session(Kind),
    /// The session that holds the state itself (a session's own `working`).
    Itself,
    Nobody,
}

impl Owner {
    pub fn word(self) -> String {
        match self {
            Owner::You => "you".into(),
            Owner::App => "app".into(),
            Owner::Github => "github".into(),
            Owner::Session(kind) => format!("{} session", kind.word()),
            Owner::Itself => "its session".into(),
            Owner::Nobody => "nobody".into(),
        }
    }
}

/// One state: `id` is the word kept in the db, `word` the one the page shows.
#[derive(Clone, Copy, Debug)]
pub struct StateDef {
    pub id: &'static str,
    pub word: &'static str,
    pub owner: Owner,
    /// Minutes the state may last before it counts as stalled; None: it waits as long as it takes.
    pub limit: Option<u32>,
    pub end: bool,
}

impl StateDef {
    /// True when the state, kept since `since`, has lasted past its limit at `now`.
    pub fn overdue(&self, since: i64, now: i64) -> bool {
        self.limit
            .is_some_and(|minutes| now - since > i64::from(minutes) * 60)
    }
}

/// One row: the event moves a key from `from` (None: a key with no state yet) to `to`, sent by any of `by`.
#[derive(Clone, Debug)]
pub struct Row {
    pub from: Option<&'static str>,
    pub event: &'static str,
    pub to: &'static str,
    pub by: &'static [Who<'static>],
    /// False: the Stages picture leaves this row out (the check's merged and closed, the app's picks).
    pub drawn: bool,
}

/// A move a state expects after a key enters it: the table `table` takes the key, or one tied to it, to one of
/// `states` within `minutes`. The self-check's `missed` reads it.
#[derive(Clone, Copy, Debug)]
pub struct Expect {
    pub table: &'static str,
    pub states: &'static [&'static str],
    pub minutes: u32,
}

/// A rule a state keeps: asked of the key on every move into the state, whoever sends it. Err says why not.
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    pub name: &'static str,
    pub check: fn(&Connection, &str) -> Result<(), String>,
}

#[derive(Clone, Debug, Default)]
pub struct TableDef {
    pub name: &'static str,
    pub states: Vec<StateDef>,
    pub rows: Vec<Row>,
    /// The moves a state expects next, by the state's id.
    pub expects: Vec<(&'static str, Expect)>,
    /// What the world outside (GitHub, Jira) may say while a state is kept, by the state's id; a state not listed is
    /// not checked. The self-check's `truth` reads it.
    pub truth: Vec<(&'static str, &'static [&'static str])>,
    /// The rules a move into a state must pass, by the state's id.
    pub rules: Vec<(&'static str, Rule)>,
}

/// The first rows: (event, the state it starts in, who may send it).
pub type First<S> = (&'static str, S, &'static [Who<'static>]);
/// The moves: (from, event, to, who may send it).
pub type Move<S> = (S, &'static str, S, &'static [Who<'static>]);

/// A table from an enum's states: `all` lists them, `def` says each one (an exhaustive match).
pub fn build<S: Copy>(
    name: &'static str,
    all: &[S],
    def: fn(S) -> StateDef,
    first: &[First<S>],
    moves: &[Move<S>],
) -> TableDef {
    let rows = first
        .iter()
        .map(|&(event, to, by)| Row {
            from: None,
            event,
            to: def(to).id,
            by,
            drawn: true,
        })
        .chain(moves.iter().map(|&(from, event, to, by)| Row {
            from: Some(def(from).id),
            event,
            to: def(to).id,
            by,
            drawn: true,
        }))
        .collect();
    TableDef {
        name,
        states: all.iter().map(|&state| def(state)).collect(),
        rows,
        ..TableDef::default()
    }
}

impl TableDef {
    /// Moves the table keeps but the Stages picture leaves out: rows with `drawn` false.
    pub fn quiet<S: Copy>(mut self, def: fn(S) -> StateDef, moves: &[Move<S>]) -> TableDef {
        self.rows
            .extend(moves.iter().map(|&(from, event, to, by)| Row {
                from: Some(def(from).id),
                event,
                to: def(to).id,
                by,
                drawn: false,
            }));
        self
    }

    /// A key entering `state` expects `expect` next.
    pub fn expecting(mut self, state: &'static str, expect: Expect) -> TableDef {
        self.expects.push((state, expect));
        self
    }

    /// While a key is kept in any of `states`, the world outside may say only `facts`.
    pub fn true_while(
        mut self,
        states: &[&'static str],
        facts: &'static [&'static str],
    ) -> TableDef {
        self.truth
            .extend(states.iter().map(|&state| (state, facts)));
        self
    }

    /// Every move into any of `states` must pass `rule`.
    pub fn rule(mut self, states: &[&'static str], rule: Rule) -> TableDef {
        self.rules.extend(states.iter().map(|&state| (state, rule)));
        self
    }

    /// The first rule of `state` that `key` fails: (the rule's name, why).
    pub fn broken_rule(
        &self,
        conn: &Connection,
        state: &str,
        key: &str,
    ) -> Option<(&'static str, String)> {
        self.rules
            .iter()
            .filter(|(id, _)| *id == state)
            .find_map(|(_, rule)| (rule.check)(conn, key).err().map(|why| (rule.name, why)))
    }

    /// The moves a key entering `state` expects.
    pub fn expected(&self, state: &str) -> impl Iterator<Item = &Expect> {
        let state = state.to_string();
        self.expects
            .iter()
            .filter(move |(id, _)| *id == state)
            .map(|(_, expect)| expect)
    }

    /// What the world outside may say while a key is kept in `state`; none: it is not checked.
    pub fn truth_of(&self, state: &str) -> Option<&'static [&'static str]> {
        self.truth
            .iter()
            .find(|(id, _)| *id == state)
            .map(|(_, facts)| *facts)
    }

    pub fn state(&self, id: &str) -> Option<&StateDef> {
        self.states.iter().find(|state| state.id == id)
    }

    /// The row that lets `who` send `event` from `from` (None: a key with no state), if there is one.
    pub fn row(&self, from: Option<&str>, event: &str, who: Who) -> Option<&Row> {
        self.rows
            .iter()
            .find(|row| row.from == from && row.event == event && who.is_among(row.by))
    }

    /// True when `event` by `who` already led to `state`: sent twice, it changes nothing.
    pub fn leads_to(&self, state: &str, event: &str, who: Who) -> bool {
        self.rows
            .iter()
            .any(|row| row.to == state && row.event == event && who.is_among(row.by))
    }

    /// The events a key in `from` may take next, one per row.
    pub fn next_from<'a>(&'a self, from: &'a str) -> impl Iterator<Item = &'a Row> {
        self.rows.iter().filter(move |row| row.from == Some(from))
    }

    /// Ok when every row names states that exist, every state is reached, and every state but an end has a way out.
    pub fn check(&self) -> Result<(), TableError> {
        let name = self.name;
        for row in &self.rows {
            for id in row.from.into_iter().chain([row.to]) {
                if self.state(id).is_none() {
                    return Err(TableError::RowNamesNoState {
                        table: name.to_string(),
                        event: row.event.to_string(),
                        id: id.to_string(),
                    });
                }
            }
        }
        for state in &self.states {
            if !self.rows.iter().any(|row| row.to == state.id) {
                return Err(TableError::Unreached {
                    table: name.to_string(),
                    state: state.id.to_string(),
                });
            }
            if !state.end && self.next_from(state.id).next().is_none() {
                return Err(TableError::NoWayOut {
                    table: name.to_string(),
                    state: state.id.to_string(),
                });
            }
        }
        Ok(())
    }
}

/// The tables of every feature and the steps of the check, filled by each feature's `register`.
#[derive(Default)]
pub struct Registry {
    tables: Vec<TableDef>,
    steps: Vec<(Place, Step)>,
}

impl Registry {
    pub fn add(&mut self, table: TableDef) {
        self.tables.push(table);
    }

    /// A step the check runs at `place`.
    pub fn add_step(&mut self, place: Place, step: Step) {
        self.steps.push((place, step));
    }

    /// The steps of `place`, in the order their crates registered.
    pub fn steps(&self, place: Place) -> impl Iterator<Item = Step> + '_ {
        self.steps
            .iter()
            .filter(move |(at, _)| *at == place)
            .map(|(_, step)| *step)
    }

    pub fn table(&self, name: &str) -> Option<&TableDef> {
        self.tables.iter().find(|table| table.name == name)
    }

    pub fn tables(&self) -> &[TableDef] {
        &self.tables
    }

    pub fn names(&self) -> Vec<&'static str> {
        self.tables.iter().map(|table| table.name).collect()
    }
}

#[cfg(test)]
#[path = "tests/table.rs"]
mod tests;
