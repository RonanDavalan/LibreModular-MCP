#![cfg_attr(not(windows), forbid(unsafe_code))]
#![cfg_attr(windows, deny(unsafe_code))]
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing
    )
)]

pub mod apps;
pub mod artifacts;
pub mod audit;
pub mod cli;
pub mod config;
pub mod engines;
pub mod jobs;
pub mod launch;
pub mod modules;
pub mod output;
pub mod protocol;
pub mod registry;
pub mod sandbox;
pub mod schema;
pub mod security;
pub mod server;
#[cfg(windows)]
mod windows_api;
pub mod workspace;
