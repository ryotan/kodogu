//! The foundation of the resident application: the stores and what reads and writes them.

pub mod config;

use std::sync::Arc;

use redb::Database;

use crate::config::{AppConfigStore, ConfigError};

/// What the foundation needs from the resident's startup. A startup that does not hand over every field does not
/// compile.
pub struct Dependencies {
    /// The database of the application's data, opened by the startup.
    pub database: Database,
}

/// What the foundation gives to its startup.
pub struct Foundation {
    /// Shared: the desktop app's commands and a tool's part for the resident both hold it.
    pub config_store: Arc<AppConfigStore>,
}

/// Builds the foundation from its dependencies: the settings store, which loads the stored settings.
///
/// A startup that leaves out a dependency does not compile:
///
/// ```compile_fail
/// kodogu_resident_foundation::build(kodogu_resident_foundation::Dependencies {});
/// ```
///
/// With every dependency it does:
///
/// ```no_run
/// # fn assemble(database: redb::Database) {
/// let foundation = kodogu_resident_foundation::build(kodogu_resident_foundation::Dependencies { database });
/// # }
/// ```
pub fn build(dependencies: Dependencies) -> Result<Foundation, ConfigError> {
    let Dependencies { database } = dependencies;
    Ok(Foundation { config_store: Arc::new(AppConfigStore::new(database)?) })
}
