//! Configuration, registry, and optional Nushell runtime APIs for `numcp`.

pub mod config;
pub mod error;
pub mod registry;

#[cfg(feature = "nu-engine")]
pub mod executor;
#[cfg(feature = "nu-engine")]
pub mod server;
#[cfg(feature = "nu-engine")]
pub mod warm;
