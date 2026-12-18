//! The commands of one package in the pending application and the instances that they receive, which enter the
//! application together.

use tauri::{App, Manager, Runtime};

use crate::commands::{CheckedCommands, Commands};
use crate::error::BuildError;
use crate::names::InstanceType;

/// The commands of one package in the pending application, and the instances that they receive. The startup has it
/// from [`PendingApp::package_commands`](crate::PendingApp::package_commands) and hands it to the package's `build`
/// through the package's `Dependencies`; `build` adds the commands and provides the instances. Nothing enters the
/// application before it is built.
///
/// A `build` takes it by value and gives it to no one, so the commands of two packages are not checked as one
/// package's. A second `build` cannot have it:
///
/// ```compile_fail
/// # use kodogu_desktop_injection::{PackageCommands, PendingApp};
/// # struct Dependencies<'a, R: tauri::Runtime> { commands: PackageCommands<'a, R> }
/// # fn build<R: tauri::Runtime>(dependencies: Dependencies<'_, R>) {}
/// # fn assemble<R: tauri::Runtime>(app: &mut PendingApp<R>) {
/// let commands = app.package_commands();
/// build(Dependencies { commands });
/// build(Dependencies { commands });
/// # }
/// ```
///
/// Each `build` has its own:
///
/// ```no_run
/// # use kodogu_desktop_injection::{PackageCommands, PendingApp};
/// # struct Dependencies<'a, R: tauri::Runtime> { commands: PackageCommands<'a, R> }
/// # fn build<R: tauri::Runtime>(dependencies: Dependencies<'_, R>) {}
/// # fn assemble<R: tauri::Runtime>(app: &mut PendingApp<R>) {
/// build(Dependencies { commands: app.package_commands() });
/// build(Dependencies { commands: app.package_commands() });
/// # }
/// ```
pub struct PackageCommands<'a, R: Runtime> {
    package: &'a mut Package<R>,
}

impl<'a, R: Runtime> PackageCommands<'a, R> {
    pub(crate) fn of(package: &'a mut Package<R>) -> Self {
        Self { package }
    }

    /// Adds `commands`, which `generate_commands!` lists.
    pub fn add(&mut self, commands: Commands<R>) -> &mut Self {
        self.package.commands.extend(commands);
        self
    }

    /// Adds `instance`, which the commands of this package receive as `State<'_, T>` once the application is built. An
    /// instance that other parts share as well is a shared handle, such as an `Arc`, of which the caller keeps a
    /// clone.
    ///
    /// The application has one instance of a type, as Tauri's managed state has: when two packages provide an
    /// instance of one type, the commands of both receive the one that was provided first. So every package that
    /// shares an instance provides it under the type by which it received it, and an instance that a package makes
    /// for itself from a general type, such as a `String` or a client of a library, has a type of the package's own.
    pub fn provide<T: Send + Sync + 'static>(&mut self, instance: T) -> &mut Self {
        self.package.instances.push(Instance {
            instance_type: InstanceType::of::<T>(),
            #[expect(
                clippy::disallowed_methods,
                reason = "a package's instances enter the managed state here and in no other place"
            )]
            manage: Box::new(move |app| {
                // `manage` tells whether the instance is the first of its type, which is not read: the application
                // has one instance of a type, and a later one is left out, as Tauri leaves it out.
                app.manage(instance);
            }),
        });
        self
    }
}

/// The commands of one package and the instances that they receive, as the pending application keeps them.
pub(crate) struct Package<R: Runtime> {
    commands: Commands<R>,
    instances: Vec<Instance<R>>,
}

impl<R: Runtime> Package<R> {
    pub(crate) fn new() -> Self {
        Self { commands: Commands::new(Vec::new()), instances: Vec::new() }
    }

    /// The commands and the instances of the package, which it gives only when every instance that one of its
    /// commands receives is one that it provides.
    pub(crate) fn checked(self) -> Result<(CheckedCommands<R>, Vec<Instance<R>>), BuildError> {
        let provided: Vec<InstanceType> =
            self.instances.iter().map(|instance| instance.instance_type).collect();
        let commands = self.commands.checked(&provided)?;
        Ok((commands, self.instances))
    }
}

/// Puts an instance into the managed state of the application.
type Manage<R> = Box<dyn FnOnce(&App<R>)>;

/// An instance that a package provides, of any type.
pub(crate) struct Instance<R: Runtime> {
    instance_type: InstanceType,
    manage: Manage<R>,
}

impl<R: Runtime> Instance<R> {
    /// Puts the instance into the managed state of `app`, where Tauri finds it for the commands. When the state has
    /// an instance of the type, that one stays.
    pub(crate) fn manage_in(self, app: &App<R>) {
        (self.manage)(app);
    }
}
