//! The Tauri application while the startup puts its packages into it.
//!
//! Tauri takes the invoke handler before the application exists, and the startup makes the instances that commands
//! receive from what the built application gives, such as the data directory. So [`PendingApp::new`] gives the
//! builder a handler that finds no command yet. The startup hands each package its [`PackageCommands`], and building
//! the pending application, which checks the packages' commands and then puts their instances into the managed state,
//! is the only way to the `tauri::App` that runs it.

use std::sync::{Arc, OnceLock};

use tauri::{App, AppHandle, Builder, Context, Runtime};

use crate::commands::{CommandTable, invoke_handler};
use crate::duplicate::OnDuplicate;
use crate::error::BuildError;
use crate::package::{Package, PackageCommands};

/// A Tauri application that cannot run yet, and the commands of the packages that are to enter it. The startup makes
/// it, hands each package its commands and builds it.
#[must_use = "the application runs only after it is built"]
pub struct PendingApp<R: Runtime> {
    app: App<R>,
    on_duplicate: OnDuplicate,
    packages: Vec<Package<R>>,
    table: Arc<OnceLock<CommandTable<R>>>,
}

impl<R: Runtime> PendingApp<R> {
    /// Builds Tauri's application with the one invoke handler. An invoke handler that `builder` already has is
    /// replaced. `on_duplicate` is the rule for a command name that two packages put in.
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

    /// The commands of a new package, which are in the application from now on. The startup hands them to the
    /// package's `build`, which adds the commands and what they receive.
    pub fn package_commands(&mut self) -> PackageCommands<'_, R> {
        PackageCommands::of(self.packages.push_mut(Package::new()))
    }

    /// Checks every package's commands against what that package provides, puts the instances of every package into
    /// the managed state and its commands into the command table, in the order in which the startup took the packages'
    /// commands, and gives the application that runs.
    pub fn build(self) -> Result<App<R>, BuildError> {
        let checked =
            self.packages.into_iter().map(Package::checked).collect::<Result<Vec<_>, _>>()?;
        let (commands, instances): (Vec<_>, Vec<_>) = checked.into_iter().unzip();
        instances
            .into_iter()
            .flatten()
            .for_each(|instance| instance.manage_in(&self.app));
        let table = CommandTable::new(commands, self.on_duplicate)?;
        let first = self.table.set(table).is_ok();
        assert!(first, "only `build` sets the table, and it takes the application");
        Ok(self.app)
    }
}
