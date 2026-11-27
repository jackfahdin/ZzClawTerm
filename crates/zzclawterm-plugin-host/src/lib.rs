//! Managed plugin lifecycle, independent of GPUI and terminal transports.

/// Host capabilities provided by plugin API v2, independent of the app release version.
pub const PLUGIN_HOST_COMPATIBILITY_VERSION: &str = "2.0.8";

pub mod authority;
pub mod catalog;
pub mod desktop_bridge;
pub mod environment;
pub mod host_io;
pub mod manager;
pub mod native;
pub mod package;
mod process;
mod process_tree;
pub mod runtime;
pub mod service;
pub mod tasks;
