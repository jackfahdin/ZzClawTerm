//! Blocking platform adapter. Callers schedule preparation off the UI thread.
#[cfg(any(windows, test))]
mod listeners;
mod managed;
pub mod manager;
mod process;
mod system;

pub use managed::start_managed;
pub use system::{prepare_external, probe};
