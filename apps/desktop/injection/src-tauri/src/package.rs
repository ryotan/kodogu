//! A package as a value: its commands and the instances that they receive, which enter the application together.

use tauri::{App, Manager, Runtime};

use crate::commands::{BuildError, Commands};
use crate::duplicate::OnDuplicate;
use crate::private::Provided;

type Instance<R> = Box<dyn FnOnce(&App<R>, OnDuplicate) -> Result<(), BuildError>>;

/// What a package puts into the application. A package's `build` makes it from its dependencies, and the startup
/// adds it to the [`PendingApp`](crate::PendingApp); nothing enters the application before it is built.
#[must_use = "a package is in the application only after it is added to the pending application"]
pub struct Package<R: Runtime> {
    commands: Commands<R>,
    instances: Vec<Instance<R>>,
    provided: Provided<R>,
}

impl<R: Runtime> Package<R> {
    /// A package of `commands`, which `generate_commands!` lists. A package without commands lists none.
    pub fn new(commands: Commands<R>) -> Self {
        Self { commands, instances: Vec::new(), provided: Provided::new() }
    }

    /// Adds `instance`, which the commands of this package receive as `State<'_, T>` once the application is built. An
    /// instance that other parts share as well is a shared handle, such as an `Arc`, of which the caller keeps a
    /// clone. `T` is a type of the package's own: a command of another package does not receive it.
    pub fn provide<T: Send + Sync + 'static>(mut self, instance: T) -> Self {
        self.provided.insert::<T>();
        self.instances.push(Box::new(move |app, on_duplicate| {
            #[expect(
                clippy::disallowed_methods,
                reason = "a package's instances enter the managed state here and in no other place"
            )]
            let first = app.manage(instance);
            if first { Ok(()) } else { on_duplicate.second_instance::<T>() }
        }));
        self
    }

    /// Checks the commands against what this package provides, then puts the instances into the managed state of
    /// `app` and gives the commands.
    pub(crate) fn manage_into(
        self,
        app: &App<R>,
        on_duplicate: OnDuplicate,
    ) -> Result<Commands<R>, BuildError> {
        self.commands.check(&self.provided)?;
        for instance in self.instances {
            instance(app, on_duplicate)?;
        }
        Ok(self.commands)
    }
}
