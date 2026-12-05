//! The Tauri application while the startup puts its packages into it.
//!
//! Tauri takes the invoke handler before the application exists, and the instances that commands receive can be
//! managed only afterwards. So [`PendingApp::new`] gives the builder a handler that finds no command yet. The startup
//! adds the [`Package`] of every package, and building the pending application, which puts the packages' instances
//! into the managed state and checks their commands, is the only way to the `tauri::App` that runs it.

use std::sync::{Arc, OnceLock};

use tauri::{App, AppHandle, Builder, Context, Runtime};

use crate::commands::{BuildError, CommandTable, invoke_handler};
use crate::duplicate::OnDuplicate;
use crate::package::Package;

/// A Tauri application that cannot run yet, and the packages that are to enter it. Only the startup has it.
#[must_use = "the application runs only after it is built"]
pub struct PendingApp<R: Runtime> {
    app: App<R>,
    on_duplicate: OnDuplicate,
    packages: Vec<Package<R>>,
    table: Arc<OnceLock<CommandTable<R>>>,
}

impl<R: Runtime> PendingApp<R> {
    /// Builds Tauri's application with the one invoke handler. An invoke handler that `builder` already has is
    /// replaced. `on_duplicate` is the rule for an instance or a command name that two packages put in.
    pub fn new(
        builder: Builder<R>,
        context: Context<R>,
        on_duplicate: OnDuplicate,
    ) -> Result<Self, tauri::Error> {
        let table = Arc::new(OnceLock::new());
        #[expect(
            clippy::disallowed_methods,
            reason = "`PendingApp::new` is the one place that gives Tauri the invoke handler and builds its application"
        )]
        let app = builder.invoke_handler(invoke_handler(Arc::clone(&table))).build(context)?;
        Ok(Self { app, on_duplicate, packages: Vec::new(), table })
    }

    /// For the startup's own setup, such as the logger, before the packages enter.
    pub fn handle(&self) -> &AppHandle<R> {
        self.app.handle()
    }

    pub fn add_package(mut self, package: Package<R>) -> Self {
        self.packages.push(package);
        self
    }

    /// Checks each package's commands against what that package provides, puts every package's instances into the
    /// managed state and gives the application that runs.
    pub fn build(self) -> Result<App<R>, BuildError> {
        let commands = self
            .packages
            .into_iter()
            .map(|package| package.manage_into(&self.app, self.on_duplicate))
            .collect::<Result<Vec<_>, _>>()?;
        let table = CommandTable::new(commands, self.on_duplicate)?;
        let first = self.table.set(table).is_ok();
        assert!(first, "only `build` sets the table, and it takes the application");
        Ok(self.app)
    }
}
