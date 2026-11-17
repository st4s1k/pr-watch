//! The session adapter: one host process per session holds its hidden terminal, and everything else reaches it over
//! one local socket (a Unix socket, a named pipe on Windows). `frame` is the protocol, `endpoint` the socket per
//! system, `host` the process, `client` the one-shot requests, `last` the screen kept as a session ends, `attach` your terminal in raw mode and `start` the
//! detached launch, `relay` the page's terminal, `env` what a program needs from the outside.
pub mod attach;
mod attacherror;
pub mod client;
mod clienterror;
mod endpoint;
pub mod env;
mod enverror;
mod frame;
pub mod host;
mod hosterror;
pub mod jobs;
pub mod kind;
pub mod last;
pub mod relay;
pub mod start;
mod starterror;

pub use attacherror::AttachError;
pub use clienterror::ClientError;
pub use enverror::EnvError;
pub use frame::PROTOCOL;
pub use hosterror::HostError;
pub use kind::Kind;
pub use starterror::StartError;
