//! The commands of a package, and the invoke handler that hands each call to the command of its name.
//!
//! `#[command]` writes each command as a value: the name by which the WebView calls it, a name that `rename` may make
//! different from the function's, the instances that it receives as `State<'_, T>`, and Tauri's handler of it.
//! Building the application checks that a package provides what its commands receive, so a package whose build did
//! not provide it stops the startup before any window exists, whatever the other packages provide.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::{Arc, OnceLock};

use suzunari_error::*;
use tauri::Runtime;
use tauri::ipc::Invoke;

use crate::duplicate::OnDuplicate;
use crate::error::{BuildError, MissingInstanceError};
use crate::names::{CommandName, InstanceType};

/// Tauri's handler of a command: it takes a call, and tells whether the command took it.
type Handler<R> = Box<dyn Fn(Invoke<R>) -> bool + Send + Sync + 'static>;

/// A command of a package, as `#[command]` writes it: the name by which the WebView calls it, the types of the
/// instances that it receives as `State<'_, T>`, and Tauri's handler of it. Not for packages: only the macros name it.
#[doc(hidden)]
pub struct Command<R: Runtime> {
    name: CommandName,
    receives: Vec<InstanceType>,
    handler: Handler<R>,
}

impl<R: Runtime> Command<R> {
    /// For `#[command]`, which writes the name and the instances from the one function, and takes the handler that
    /// `generate_commands!` made of it.
    #[doc(hidden)]
    pub fn new(
        name: CommandName,
        receives: Vec<InstanceType>,
        handler: impl Fn(Invoke<R>) -> bool + Send + Sync + 'static,
    ) -> Self {
        Self { name, receives, handler: Box::new(handler) }
    }
}

/// Commands of one package, which `generate_commands!` lists and
/// [`PackageCommands::add`](crate::PackageCommands::add) takes.
#[must_use = "the commands are not in the application until they are added to their package's commands"]
pub struct Commands<R: Runtime>(Vec<Command<R>>);

impl<R: Runtime> Commands<R> {
    /// For `generate_commands!`, which lists the values that `#[command]` wrote.
    #[doc(hidden)]
    pub fn new(commands: Vec<Command<R>>) -> Self {
        Self(commands)
    }

    pub(crate) fn extend(&mut self, more: Self) {
        self.0.extend(more.0);
    }

    /// The commands, once every instance that one of them receives is one of `provided`, its package's. Fails at the
    /// first command that receives another.
    pub(crate) fn checked(
        self,
        provided: &[InstanceType],
    ) -> Result<CheckedCommands<R>, BuildError> {
        self.0
            .iter()
            .flat_map(|command| {
                command.receives.iter().map(move |&instance| (command.name, instance))
            })
            .try_for_each(|(command, instance)| {
                ensure!(provided.contains(&instance), MissingInstanceError { command, instance });
                Ok(())
            })
            .map(|()| CheckedCommands(self.0))
    }
}

/// The commands of one package that provides every instance that they receive. Only [`Commands::checked`] makes it,
/// and the command table takes nothing else.
pub(crate) struct CheckedCommands<R: Runtime>(Vec<Command<R>>);

/// The commands of the application by the names that the WebView calls.
pub(crate) struct CommandTable<R: Runtime> {
    handlers: HashMap<CommandName, Handler<R>>,
}

impl<R: Runtime> CommandTable<R> {
    /// The table of the commands of `packages`. When two commands have one name, the first keeps it, and
    /// `on_duplicate` says what follows for the second.
    pub(crate) fn new(
        packages: Vec<CheckedCommands<R>>,
        on_duplicate: OnDuplicate,
    ) -> Result<Self, BuildError> {
        packages
            .into_iter()
            .flat_map(|commands| commands.0)
            .try_fold(HashMap::new(), |mut handlers, command| {
                match handlers.entry(command.name) {
                    Entry::Vacant(entry) => {
                        entry.insert(command.handler);
                    }
                    Entry::Occupied(_) => on_duplicate.second_command(command.name)?,
                }
                Ok(handlers)
            })
            .map(|handlers| Self { handlers })
    }

    fn call(&self, invoke: Invoke<R>) -> bool {
        match self.handlers.get(invoke.message.command()) {
            Some(handler) => handler(invoke),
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
