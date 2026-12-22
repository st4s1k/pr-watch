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
mod program;
pub(crate) mod ptycommand;
pub(crate) mod ptyread;
pub(crate) mod ptywrite;
pub mod relay;
pub mod sessionhost;

pub use attacherror::AttachError;
pub use frame::PROTOCOL;
pub use hosterror::HostError;

#[cfg(test)]
#[path = "tests/served.rs"]
pub(crate) mod served;
