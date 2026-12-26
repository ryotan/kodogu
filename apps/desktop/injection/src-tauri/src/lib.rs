//! The dependency injection of the desktop app on the Rust side: how a package hands its instances to Tauri's managed
//! state, where its commands receive them, and how its commands enter the application only together with them.
//!
//! The startup makes a [`PendingApp`] and hands each package's `build` that package's [`PackageCommands`] through its
//! `Dependencies`. The `build` adds its commands, marked with `#[command]` and listed with `generate_commands!`, and
//! provides the instances that they receive. Building the pending application checks the commands and then puts the
//! instances in; a package never has the application itself.
//!
//! A command is renamed once at most, so that the name that the command table records is the one Tauri answers to:
//!
//! ```compile_fail
//! #[kodogu_desktop_injection::command(rename = "first", rename = "second")]
//! fn ping() -> &'static str {
//!     "ping"
//! }
//! ```
//!
//! ```no_run
//! #[kodogu_desktop_injection::command(rename = "first")]
//! fn ping() -> &'static str {
//!     "ping"
//! }
//! ```
//!
//! A command has at most one type parameter, its runtime, so that the function written beside it names the same
//! runtime:
//!
//! ```compile_fail
//! #[kodogu_desktop_injection::command]
//! fn ping<R: tauri::Runtime, T>(_app: tauri::AppHandle<R>) -> &'static str {
//!     "ping"
//! }
//! ```
//!
//! ```no_run
//! #[kodogu_desktop_injection::command]
//! fn ping<R: tauri::Runtime>(_app: tauri::AppHandle<R>) -> &'static str {
//!     "ping"
//! }
//! ```

mod commands;
mod duplicate;
mod error;
mod names;
mod package;
mod pending_app;
#[doc(hidden)]
pub mod private;

pub use commands::{Command, Commands};
pub use duplicate::OnDuplicate;
pub use error::BuildError;
pub use kodogu_desktop_injection_macros::{command, generate_commands};
pub use names::{CommandName, InstanceType};
pub use package::PackageCommands;
pub use pending_app::PendingApp;
