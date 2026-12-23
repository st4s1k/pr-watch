use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    PrWatch,
    TicketWorkflow,
}

impl Tool {
    pub fn binary(self) -> &'static str {
        match self {
            Tool::PrWatch => "pr-watch",
            Tool::TicketWorkflow => "ticket-workflow",
        }
    }

    pub fn parse(name: &str) -> Option<Tool> {
        let base = name.strip_suffix(".exe").unwrap_or(name);
        if base == "pr-watch" {
            Some(Tool::PrWatch)
        } else if base == "ticket-workflow" {
            Some(Tool::TicketWorkflow)
        } else {
            None
        }
    }

    pub fn is_own_program(token: &str) -> bool {
        let name = token.rsplit(['/', '\\']).next().unwrap_or(token);
        let base = name.strip_suffix(".exe").unwrap_or(name);
        Self::parse(base).is_some() || base == "prw"
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind {
    #[default]
    Review,
    Fix,
    Conflict,
    Check,
    Plan,
    Build,
    Local,
    Chat,
    Watch,
    Mine,
}

impl Kind {
    pub const ALL: [Kind; 10] = [
        Kind::Review,
        Kind::Fix,
        Kind::Conflict,
        Kind::Check,
        Kind::Plan,
        Kind::Build,
        Kind::Local,
        Kind::Chat,
        Kind::Watch,
        Kind::Mine,
    ];

    pub const STARTED: [Kind; 9] = [
        Kind::Review,
        Kind::Fix,
        Kind::Conflict,
        Kind::Check,
        Kind::Plan,
        Kind::Build,
        Kind::Local,
        Kind::Chat,
        Kind::Watch,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Kind::Review => "Review",
            Kind::Fix => "Fix",
            Kind::Conflict => "Conflict",
            Kind::Check => "Check",
            Kind::Plan => "Plan",
            Kind::Build => "Build",
            Kind::Local => "Local",
            Kind::Chat => "Chat",
            Kind::Watch => "Watch",
            Kind::Mine => "Mine",
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Kind::Review => "review",
            Kind::Fix => "fix",
            Kind::Conflict => "conflict",
            Kind::Check => "check",
            Kind::Plan => "plan",
            Kind::Build => "build",
            Kind::Local => "local",
            Kind::Chat => "chat",
            Kind::Watch => "watch",
            Kind::Mine => "mine",
        }
    }

    pub fn parse(word: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|kind| kind.word() == word)
    }

    pub const ON_TICKET: [Kind; 3] = [Kind::Plan, Kind::Build, Kind::Local];

    pub const WAITS_FOR_PLAN: [Kind; 6] = [
        Kind::Plan,
        Kind::Build,
        Kind::Local,
        Kind::Fix,
        Kind::Conflict,
        Kind::Check,
    ];

    pub fn on_ticket(self) -> bool {
        Self::ON_TICKET.contains(&self)
    }

    pub fn waits_for_plan(self) -> bool {
        Self::WAITS_FOR_PLAN.contains(&self)
    }

    pub fn shares_folder(self) -> bool {
        matches!(self, Kind::Chat | Kind::Mine)
    }

    pub fn tool(self) -> Tool {
        match self {
            Kind::Review => Tool::PrWatch,
            Kind::Fix
            | Kind::Conflict
            | Kind::Check
            | Kind::Plan
            | Kind::Build
            | Kind::Local
            | Kind::Chat
            | Kind::Watch
            | Kind::Mine => Tool::TicketWorkflow,
        }
    }

    pub fn binary(self) -> &'static str {
        self.tool().binary()
    }

    pub fn model_row(self) -> &'static str {
        match self {
            Kind::Review | Kind::Mine => "full",
            Kind::Fix => "fix",
            Kind::Conflict => "conflict",
            Kind::Check => "checks",
            Kind::Plan => "planning",
            Kind::Build => "building",
            Kind::Local => "local",
            Kind::Chat => "chat",
            Kind::Watch => "watch",
        }
    }

    pub fn of_model_row(row: &str) -> Kind {
        Kind::STARTED
            .into_iter()
            .find(|kind| kind.model_row() == row)
            .unwrap_or(Kind::Review)
    }
}

impl std::fmt::Display for Kind {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(self.word())
    }
}

impl serde::Serialize for Kind {
    fn serialize<S: serde::Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        out.serialize_str(self.word())
    }
}

impl ToSql for Kind {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        self.word().to_sql()
    }
}

impl FromSql for Kind {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let word = value.as_str()?;
        Kind::parse(word)
            .ok_or_else(|| FromSqlError::Other(format!("{word} is no kind of session").into()))
    }
}

#[cfg(test)]
#[path = "tests/kind.rs"]
mod tests;
