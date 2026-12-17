//! Calm Infrastructure API server. `main.rs` wires it up; integration tests use it directly.

pub mod app;
pub mod cli;
pub mod config;
pub mod domain;
pub mod error;
pub mod extract;
pub mod fake;
pub mod metrics;
pub mod poller;
pub mod proxmox;
pub mod routes;
pub mod runtime;
pub mod security;
pub mod services;
pub mod snapshot;
pub mod source;
pub mod state;
pub mod store;
