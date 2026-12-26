pub mod attach;
mod attacherror;
pub mod client;
pub(crate) mod cursorreply;
mod endpoint;
mod frame;
pub mod host;
mod hosterror;
pub mod hoststart;
pub mod launch;
pub mod launchd;
pub mod localpty;
pub mod localterm;
mod program;
pub(crate) mod ptycommand;
pub(crate) mod ptyread;
pub(crate) mod ptywrite;
pub mod relay;
pub mod sessionhost;
pub mod termscreen;
mod termscreenreader;

pub use attacherror::AttachError;
pub use frame::PROTOCOL;
pub use hosterror::HostError;
pub use localterm::{
    LocalCursor, LocalHue, LocalRun, LocalSize, LocalSnapshot, LocalStyle, LocalTerm,
};
pub use termscreen::TermScreen;
pub use termscreenreader::TermScreenReader;

#[cfg(test)]
#[path = "tests/served.rs"]
pub(crate) mod served;
