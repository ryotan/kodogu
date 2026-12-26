//! The example's part for the desktop app: its Tauri command. It names the use case by the interface of the
//! example's types, not by its domain.

use std::sync::Arc;

use example_types::Greet;
use kodogu_desktop_injection::PackageCommands;
use tauri::Runtime;

/// The example's types, for a startup: a startup declares the tool's parts for each application and not its types.
pub use example_types as types;

/// What the example's part for the desktop app needs from the desktop app's startup. A startup that does not hand
/// over every field does not compile.
pub struct Dependencies<'a, R: Runtime> {
    pub greet: Arc<dyn Greet>,
    /// The example's commands in the application: `build` adds them and provides what they receive.
    pub commands: PackageCommands<'a, R>,
}

/// Builds the example's part for the desktop app: its command and the use case that it receives. It gives nothing to
/// another package, so it returns nothing.
///
/// A startup that leaves out a dependency, here the use case, does not compile:
///
/// ```compile_fail
/// # fn assemble<R: tauri::Runtime>(app: &mut kodogu_desktop_injection::PendingApp<R>) {
/// example_desktop::build(example_desktop::Dependencies { commands: app.package_commands() })
/// # }
/// ```
///
/// With every dependency it does:
///
/// ```no_run
/// # use std::sync::Arc;
/// # use example_desktop::types::Greet;
/// # fn assemble<R: tauri::Runtime>(app: &mut kodogu_desktop_injection::PendingApp<R>, greet: Arc<dyn Greet>) {
/// example_desktop::build(example_desktop::Dependencies { greet, commands: app.package_commands() })
/// # }
/// ```
pub fn build<R: Runtime>(dependencies: Dependencies<'_, R>) {
    let Dependencies { greet, mut commands } = dependencies;
    commands
        .add(kodogu_desktop_injection::generate_commands![commands::example_greet])
        .provide(greet);
}

/// The commands are in a module of their own: Tauri's macro cannot define a public command at the root of a crate.
mod commands {
    use std::sync::Arc;

    use example_types::{Greet, GreetInput};
    use tauri::State;

    // Renamed to show that the dispatcher finds a command by the name Tauri answers to.
    #[kodogu_desktop_injection::command(rename = "greet_with_the_example")]
    pub fn example_greet(greet: State<'_, Arc<dyn Greet>>, name: String) -> String {
        greet.greet(GreetInput { name }).message
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use example_types::{GreetInput, GreetOutput};
    use kodogu_desktop_injection::{BuildError, InstanceType, OnDuplicate};
    use kodogu_desktop_tauri_test::{invoke, pending_app};
    use serde_json::json;

    struct Echo;

    impl Greet for Echo {
        fn greet(&self, input: GreetInput) -> GreetOutput {
            GreetOutput { message: format!("echo {}", input.name) }
        }
    }

    #[test]
    fn the_command_receives_the_use_case_that_was_provided() {
        let mut app = pending_app(OnDuplicate::Reject);
        build(Dependencies { greet: Arc::new(Echo), commands: app.package_commands() });
        let app = app.build().unwrap();

        let webview = tauri::WebviewWindowBuilder::new(&app, "test", Default::default())
            .build()
            .unwrap();
        assert_eq!(
            invoke(&webview, "greet_with_the_example", json!({"name": "KoDoGu"})),
            Ok(json!("echo KoDoGu"))
        );
    }

    #[test]
    fn the_command_without_the_use_case_names_it_when_the_application_is_built() {
        let mut app = pending_app(OnDuplicate::Reject);
        app.package_commands()
            .add(kodogu_desktop_injection::generate_commands![commands::example_greet]);

        let error = app.build().map(|_| ()).unwrap_err();

        assert!(
            matches!(
                error,
                BuildError::MissingInstance { command, instance, .. }
                    if command == "greet_with_the_example" && instance == InstanceType::of::<Arc<dyn Greet>>()
            ),
            "{error}"
        );
    }
}
