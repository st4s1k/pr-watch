use std::fmt;

use prw_core::ticketboard::signedout::SignedOut;

pub(crate) enum NotWritten {
    FinishOff,
    NoTicket,
    SignedOut(SignedOut),
}

impl From<SignedOut> for NotWritten {
    fn from(out: SignedOut) -> Self {
        Self::SignedOut(out)
    }
}

impl fmt::Display for NotWritten {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("the words were not written: ")?;
        match self {
            Self::FinishOff => out.write_str("Finish in Jira is off"),
            Self::NoTicket => out.write_str("the PR has no ticket"),
            Self::SignedOut(signed_out) => signed_out.fmt(out),
        }?;
        match self {
            Self::SignedOut(SignedOut::Unread(_)) => out.write_str(
                ". They are not kept. Run the same command again later. If it says the item is closed by then, give them with your next `ticket-workflow settled`",
            ),
            Self::SignedOut(SignedOut::NothingSaved) | Self::FinishOff | Self::NoTicket => Ok(()),
        }
    }
}
