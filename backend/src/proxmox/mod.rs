//! Proxmox VE integration: the API port, its HTTPS client, raw response types, the mapping
//! to the contract and the `ClusterSource` that the poller uses.

pub mod api;
pub mod client;
pub mod map;
pub mod power;
pub mod rates;
pub mod raw;
pub mod source;

pub use api::ProxmoxApi;
pub use client::{ClientOptions, HttpProxmox};
pub use power::{PowerApi, ProxmoxTask};
pub use source::ProxmoxSource;
