#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reason {
    KeptOff,
    UseInstead,
    Quotes,
    WrongForm,
    Shell,
    Unproved,
    UnknownProgram,
    UnknownOption,
    NoWhy,
}

impl Reason {
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Self::KeptOff => "kept off",
            Self::UseInstead => "use instead",
            Self::Quotes => "quotes",
            Self::WrongForm => "wrong form",
            Self::Shell => "shell",
            Self::Unproved => "unproved",
            Self::UnknownProgram => "unknown program",
            Self::UnknownOption => "unknown option",
            Self::NoWhy => "no why",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    Refusal(Reason),
    Broke,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Refused(String),
    #[error("{message}")]
    UnknownProgram { program: String, message: String },
    #[error("{message}")]
    UnknownOption {
        program: String,
        option: String,
        message: String,
    },
    #[error("{0}")]
    NoGap(String),
    #[error("{0}")]
    KeptOff(String),
    #[error("{0} can write a file or run a command; leave it out")]
    DeniedOption(String),
    #[error("{0}. Ask there with ticket-workflow chat")]
    ChatOnly(String),
    #[error("{0}")]
    WrongForm(String),
    #[error("a $ or backtick inside double quotes is expanded by the shell: use single quotes")]
    Expands,
    #[error("Add ' — to <why>' to the description: what you want to know")]
    NoWhy,
    #[error("{0}")]
    Shell(String),
    #[error("it could not read this call ({0})")]
    Stdin(#[from] std::io::Error),
    #[error("it could not read this call ({0})")]
    Call(#[source] serde_json::Error),
    #[error("its limits cannot be read ({0})")]
    Limits(#[source] serde_json::Error),
    #[error("{kind} is no kind of session ({names})")]
    NoKind { kind: String, names: String },
}

impl Error {
    pub(crate) fn fault(&self) -> Fault {
        match self {
            Self::KeptOff(_) | Self::DeniedOption(_) | Self::ChatOnly(_) => {
                Fault::Refusal(Reason::KeptOff)
            }
            Self::NoGap(_) => Fault::Refusal(Reason::UseInstead),
            Self::Expands => Fault::Refusal(Reason::Quotes),
            Self::WrongForm(_) => Fault::Refusal(Reason::WrongForm),
            Self::Shell(_) => Fault::Refusal(Reason::Shell),
            Self::Refused(_) => Fault::Refusal(Reason::Unproved),
            Self::UnknownProgram { .. } => Fault::Refusal(Reason::UnknownProgram),
            Self::UnknownOption { .. } => Fault::Refusal(Reason::UnknownOption),
            Self::NoWhy => Fault::Refusal(Reason::NoWhy),
            Self::Stdin(_) | Self::Call(_) | Self::Limits(_) | Self::NoKind { .. } => Fault::Broke,
        }
    }

    pub(crate) fn missing(&self) -> Option<String> {
        match self {
            Self::UnknownProgram { program, .. } => Some(program.clone()),
            Self::UnknownOption {
                program, option, ..
            } => Some(format!("{program} {option}")),
            Self::Refused(_)
            | Self::NoGap(_)
            | Self::KeptOff(_)
            | Self::DeniedOption(_)
            | Self::ChatOnly(_)
            | Self::WrongForm(_)
            | Self::Expands
            | Self::NoWhy
            | Self::Shell(_)
            | Self::Stdin(_)
            | Self::Call(_)
            | Self::Limits(_)
            | Self::NoKind { .. } => None,
        }
    }
}

impl From<String> for Error {
    fn from(line: String) -> Error {
        Error::Refused(line)
    }
}

impl From<&str> for Error {
    fn from(line: &str) -> Error {
        Error::Refused(line.into())
    }
}

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
