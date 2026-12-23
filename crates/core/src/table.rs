use crate::config::Settings;
use crate::session::Kind;
use crate::TableError;
use prw_types::uncounted;

#[macro_export]
macro_rules! states {
    ($(#[$meta:meta])* $name:ident { $first:ident $(, $variant:ident)* $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub enum $name {
            #[default]
            $first,
            $($variant),*
        }

        impl $name {
            pub const ALL: &'static [$name] = &[$name::$first, $($name::$variant),*];
        }
    };
}

#[macro_export]
macro_rules! events {
    ($(#[$meta:meta])* $name:ident { $($variant:ident = $word:literal),+ $(,)? }) => {
        prw_types::worded! {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who<'a> {
    You,
    App,
    Check,
    Session(&'a str),
}

impl<'a> Who<'a> {
    pub const ANY_SESSION: Who<'static> = Who::Session("");

    pub fn word(self) -> &'static str {
        match self {
            Who::You => "you",
            Who::App => "app",
            Who::Check => "check",
            Who::Session(_) => "session",
        }
    }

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    You,
    App,
    Github,
    Teammates,
    Session(Kind),
    Itself,
    Nobody,
}

impl Owner {
    pub fn session(self) -> Option<Kind> {
        match self {
            Owner::Session(kind) => Some(kind),
            Owner::You
            | Owner::App
            | Owner::Github
            | Owner::Teammates
            | Owner::Itself
            | Owner::Nobody => None,
        }
    }

    pub fn word(self) -> String {
        match self {
            Owner::You => "you".into(),
            Owner::App => "app".into(),
            Owner::Github => "github".into(),
            Owner::Teammates => "teammates".into(),
            Owner::Session(kind) => format!("{} session", kind.word()),
            Owner::Itself => "its session".into(),
            Owner::Nobody => "nobody".into(),
        }
    }

    pub fn name(self) -> String {
        Self::name_of(&self.word()).into()
    }

    pub fn name_of(word: &str) -> &str {
        match word {
            "github" => "GitHub",
            "app" => "PR Watch",
            "nobody" => "",
            other => other,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Minutes {
    Fixed(u32),
    Setting(fn(&Settings) -> i64),
}

#[derive(Clone, Copy, Debug)]
pub enum Then {
    Send(&'static str),
    Reread(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub enum Limit {
    After { minutes: Minutes, then: Then },
    Remind,
    Wait(&'static str),
}

impl Limit {
    pub const fn reread(minutes: u32, event: &'static str) -> Limit {
        Limit::after(minutes, Then::Reread(event))
    }

    pub const fn send(minutes: u32, event: &'static str) -> Limit {
        Limit::after(minutes, Then::Send(event))
    }

    #[must_use]
    pub fn later(self, extra: u32) -> Limit {
        match self {
            Limit::After {
                minutes: Minutes::Fixed(minutes),
                then,
            } => Limit::After {
                minutes: Minutes::Fixed(minutes + extra),
                then,
            },
            Limit::After {
                minutes: Minutes::Setting(_),
                ..
            }
            | Limit::Remind
            | Limit::Wait(_) => self,
        }
    }

    pub fn rereads(&self) -> bool {
        matches!(
            self,
            Limit::After {
                then: Then::Reread(_),
                ..
            }
        )
    }

    const fn after(minutes: u32, then: Then) -> Limit {
        Limit::After {
            minutes: Minutes::Fixed(minutes),
            then,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Mover {
    Session {
        kind: Kind,
        limit: Limit,
        to: &'static str,
    },
    Itself {
        limit: Limit,
    },
    Check {
        owner: Owner,
        fact: &'static str,
        limit: Limit,
    },
    Timer {
        limit: Limit,
        to: &'static str,
    },
    You {
        press: &'static str,
        limit: Limit,
    },
    End,
}

impl Mover {
    pub const fn session(kind: Kind, limit: Limit, to: &'static str) -> Mover {
        Mover::Session { kind, limit, to }
    }

    pub const fn itself(limit: Limit) -> Mover {
        Mover::Itself { limit }
    }

    pub const fn check(owner: Owner, fact: &'static str, limit: Limit) -> Mover {
        Mover::Check { owner, fact, limit }
    }

    pub const fn timer(limit: Limit, to: &'static str) -> Mover {
        Mover::Timer { limit, to }
    }

    pub const fn you(press: &'static str, limit: Limit) -> Mover {
        Mover::You { press, limit }
    }

    pub const fn owner(self) -> Owner {
        match self {
            Mover::Session { kind, .. } => Owner::Session(kind),
            Mover::Itself { .. } => Owner::Itself,
            Mover::Check { owner, .. } => owner,
            Mover::Timer { .. } => Owner::App,
            Mover::You { .. } => Owner::You,
            Mover::End => Owner::Nobody,
        }
    }

    pub const fn limit(self) -> Option<Limit> {
        match self {
            Mover::Session { limit, .. }
            | Mover::Itself { limit }
            | Mover::Check { limit, .. }
            | Mover::Timer { limit, .. }
            | Mover::You { limit, .. } => Some(limit),
            Mover::End => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct StateDef {
    pub id: &'static str,
    pub word: &'static str,
    pub owner: Owner,
    pub limit: Option<Limit>,
    pub mover: Mover,
    pub end: bool,
}

impl StateDef {
    pub const fn waits(id: &'static str, word: &'static str, mover: Mover) -> StateDef {
        StateDef {
            id,
            word,
            owner: mover.owner(),
            limit: mover.limit(),
            mover,
            end: false,
        }
    }

    pub const fn over(id: &'static str, word: &'static str) -> StateDef {
        StateDef {
            id,
            word,
            owner: Owner::Nobody,
            limit: None,
            mover: Mover::End,
            end: true,
        }
    }

    pub fn minutes(&self, settings: &Settings) -> Option<u32> {
        match self.limit? {
            Limit::After {
                minutes: Minutes::Fixed(minutes),
                ..
            } => Some(minutes),
            Limit::After {
                minutes: Minutes::Setting(read),
                ..
            } => Some(u32::try_from(read(settings)).unwrap_or(u32::MAX)),
            Limit::Remind | Limit::Wait(_) => None,
        }
    }

    pub fn overdue(&self, since: i64, now: i64, settings: &Settings) -> bool {
        self.minutes(settings)
            .is_some_and(|minutes| uncounted::awake(since, now) > i64::from(minutes) * 60)
    }

    pub fn reminds(&self) -> bool {
        matches!(self.limit, Some(Limit::Remind))
    }
}

#[derive(Clone, Debug)]
pub struct Row {
    pub from: Option<&'static str>,
    pub event: &'static str,
    pub to: &'static str,
    pub by: &'static [Who<'static>],
    pub drawn: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Expect {
    pub table: &'static str,
    pub states: &'static [&'static str],
    pub minutes: u32,
}

#[derive(Clone, Debug, Default)]
pub struct TableDef {
    pub name: &'static str,
    pub states: Vec<StateDef>,
    pub rows: Vec<Row>,
    pub expects: Vec<(&'static str, Expect)>,
    pub truth: Vec<(&'static str, &'static [&'static str])>,
}

pub type First<S> = (&'static str, S, &'static [Who<'static>]);
pub type Move<S> = (S, &'static str, S, &'static [Who<'static>]);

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
    #[must_use]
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

    #[must_use]
    pub fn expecting(mut self, state: &'static str, expect: Expect) -> TableDef {
        self.expects.push((state, expect));
        self
    }

    #[must_use]
    pub fn true_while(
        mut self,
        states: &[&'static str],
        facts: &'static [&'static str],
    ) -> TableDef {
        self.truth
            .extend(states.iter().map(|&state| (state, facts)));
        self
    }

    pub fn expected(&self, state: &str) -> impl Iterator<Item = &Expect> {
        let state = state.to_string();
        self.expects
            .iter()
            .filter(move |(id, _)| *id == state)
            .map(|(_, expect)| expect)
    }

    pub fn truth_of(&self, state: &str) -> Option<&'static [&'static str]> {
        self.truth
            .iter()
            .find(|(id, _)| *id == state)
            .map(|(_, facts)| *facts)
    }

    pub fn state(&self, id: &str) -> Option<&StateDef> {
        self.states.iter().find(|state| state.id == id)
    }

    pub fn row(&self, from: Option<&str>, event: &str, who: Who) -> Option<&Row> {
        self.rows
            .iter()
            .find(|row| row.from == from && row.event == event && who.is_among(row.by))
    }

    pub fn leads_to(&self, state: &str, event: &str, who: Who) -> bool {
        self.rows
            .iter()
            .any(|row| row.to == state && row.event == event && who.is_among(row.by))
    }

    pub fn next_from<'a>(&'a self, from: &'a str) -> impl Iterator<Item = &'a Row> {
        self.rows.iter().filter(move |row| row.from == Some(from))
    }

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
            if state.end {
                if !matches!(state.mover, Mover::End) {
                    return Err(TableError::EndHasMover {
                        table: name.to_string(),
                        state: state.id.to_string(),
                    });
                }
            } else {
                self.check_time(state)?;
            }
        }
        Ok(())
    }
}

impl TableDef {
    fn check_time(&self, state: &StateDef) -> Result<(), TableError> {
        let table = self.name.to_string();
        let state_id = state.id.to_string();
        let Some(limit) = state.limit else {
            return Err(TableError::NoLimit {
                table,
                state: state_id,
            });
        };
        if matches!(state.owner, Owner::Nobody) {
            return Err(TableError::NobodyActs {
                table,
                state: state_id,
            });
        }
        if let Limit::After {
            then: Then::Send(event) | Then::Reread(event),
            ..
        } = limit
        {
            let sent = self.next_from(state.id).any(|row| {
                row.event == event && (Who::App.is_among(row.by) || Who::Check.is_among(row.by))
            });
            if !sent {
                return Err(TableError::LimitSendsNothing {
                    table,
                    state: state_id,
                    event: event.to_string(),
                });
            }
        }
        self.check_mover(state, limit)?;
        if state.owner != state.mover.owner() {
            return Err(TableError::OwnerMismatch {
                table,
                state: state_id,
            });
        }
        Ok(())
    }

    fn check_mover(&self, state: &StateDef, limit: Limit) -> Result<(), TableError> {
        let table = self.name.to_string();
        let state_id = state.id.to_string();
        match state.mover {
            Mover::End => {
                return Err(TableError::NoMover {
                    table,
                    state: state_id,
                })
            }
            Mover::Check { owner, fact, .. } => {
                if fact.is_empty()
                    || !matches!(owner, Owner::App | Owner::Github | Owner::Teammates)
                {
                    return Err(TableError::NoMover {
                        table,
                        state: state_id,
                    });
                }
            }
            Mover::You { press, .. } => {
                if press.is_empty() {
                    return Err(TableError::NoMover {
                        table,
                        state: state_id,
                    });
                }
            }
            Mover::Session { to, .. } | Mover::Timer { to, .. } => {
                if self.state(to).is_none() {
                    return Err(TableError::MoverNamesNoState {
                        table,
                        state: state_id,
                        to: to.to_string(),
                    });
                }
                if let Limit::After {
                    then: Then::Send(event) | Then::Reread(event),
                    ..
                } = limit
                {
                    let reaches = self.next_from(state.id).any(|row| {
                        row.event == event
                            && row.to == to
                            && (Who::App.is_among(row.by) || Who::Check.is_among(row.by))
                    });
                    if !reaches {
                        return Err(TableError::LimitSendsNothing {
                            table,
                            state: state_id,
                            event: event.to_string(),
                        });
                    }
                }
            }
            Mover::Itself { .. } => {}
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/table.rs"]
mod tests;
