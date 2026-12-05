//! The commands of a package, and the invoke handler that hands each command to the package that has it.
//!
//! `generate_commands!` records the name by which the WebView calls each command, a name that `rename` may make
//! different from the function's, and a check that the instances each command receives as `State<'_, T>` are ones
//! that its package provides. Building the application runs the checks, so a package whose build did not provide what
//! its commands receive stops the startup before any window exists, whatever the other packages provide.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::{Arc, OnceLock};

use suzunari_error::*;
use tauri::Runtime;
use tauri::ipc::Invoke;

use crate::duplicate::OnDuplicate;
use crate::names::{CommandName, InstanceType};
use crate::private::Provided;

type Handler<R> = Box<dyn Fn(Invoke<R>) -> bool + Send + Sync + 'static>;

/// What `#[command]` writes beside a command: the first instance that the command receives and its package does not
/// provide, or `None` when it provides each.
#[doc(hidden)]
pub type CommandCheck<R> = fn(&Provided<R>) -> Option<InstanceType>;

/// The commands of one package, which `generate_commands!` lists and [`Package::new`](crate::Package::new) takes.
#[must_use = "the commands are not in the application until their package is added to it"]
pub struct Commands<R: Runtime> {
    commands: Vec<(CommandName, CommandCheck<R>)>,
    handler: Handler<R>,
}

impl<R: Runtime> Commands<R> {
    /// For `generate_commands!`, which writes the names, the checks and the handler from the same list.
    #[doc(hidden)]
    pub fn new(
        commands: Vec<(CommandName, CommandCheck<R>)>,
        handler: impl Fn(Invoke<R>) -> bool + Send + Sync + 'static,
    ) -> Self {
        Self { commands, handler: Box::new(handler) }
    }

    /// Fails at the first command that receives an instance which `provided`, its package's, does not hold.
    pub(crate) fn check(&self, provided: &Provided<R>) -> Result<(), BuildError> {
        for &(name, check) in &self.commands {
            if let Some(instance) = check(provided) {
                return MissingInstanceError { command: name, instance }.fail();
            }
        }
        Ok(())
    }
}

#[suzunari_error]
#[suzu(context(suffix(Error)), visibility(pub(crate)))]
pub enum BuildError {
    #[suzu(display("The instance `{instance}` is in two packages"))]
    DuplicateInstance { instance: InstanceType },
    #[suzu(display("The command `{name}` is in two packages"))]
    DuplicateCommand { name: CommandName },
    #[suzu(display(
        "The command `{command}` receives `{instance}`, which its package does not provide"
    ))]
    MissingInstance { command: CommandName, instance: InstanceType },
}

/// The commands of every package, and for each command name the package that has it.
pub(crate) struct CommandTable<R: Runtime> {
    handlers: Vec<Handler<R>>,
    owners: HashMap<CommandName, usize>,
}

impl<R: Runtime> CommandTable<R> {
    /// The table of `packages`, whose commands are checked. A command name in two packages is treated as
    /// `on_duplicate` says: an error, or the first package keeps it and a warning names it.
    pub(crate) fn new(
        packages: Vec<Commands<R>>,
        on_duplicate: OnDuplicate,
    ) -> Result<Self, BuildError> {
        let mut owners = HashMap::new();
        for (index, commands) in packages.iter().enumerate() {
            for &(name, _) in &commands.commands {
                match owners.entry(name) {
                    Entry::Vacant(owner) => {
                        owner.insert(index);
                    }
                    Entry::Occupied(_) => {
                        ensure!(
                            on_duplicate == OnDuplicate::KeepFirstAndWarn,
                            DuplicateCommandError { name }
                        );
                        tracing::warn!(
                            "The command `{name}` is in two packages; the first one is kept"
                        );
                    }
                }
            }
        }
        let handlers = packages.into_iter().map(|commands| commands.handler).collect();
        Ok(Self { handlers, owners })
    }

    fn call(&self, invoke: Invoke<R>) -> bool {
        match self.owners.get(invoke.message.command()) {
            Some(&index) => (self.handlers[index])(invoke),
            None => false,
        }
    }
}

/// The invoke handler that the builder takes. It finds no command until the table is set, which happens before the
/// application runs.
pub(crate) fn invoke_handler<R: Runtime>(
    table: Arc<OnceLock<CommandTable<R>>>,
) -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    move |invoke| match table.get() {
        Some(table) => table.call(invoke),
        None => {
            // Tauri answers that the command is not found. A window that the startup creates through the handle
            // could call a command this early.
            tracing::error!(
                "The command `{}` was called before the application was built",
                invoke.message.command()
            );
            false
        }
    }
}
