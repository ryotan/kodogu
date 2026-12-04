//! The example's part for the desktop app: its Tauri command. It names the use case by the interface of the
//! example's types, not by its domain.

use std::sync::Arc;

use example_types::Greet;
use kodogu_desktop_injection::Package;
use tauri::Runtime;

/// The example's types, for a startup: a startup declares the tool's parts for each application and not its types.
pub use example_types as types;

/// What the example's part for the desktop app needs from the desktop app's startup. A startup that does not hand
/// over every field does not compile.
pub struct Dependencies {
    pub greet: Arc<dyn Greet>,
}

/// The use case as the command receives it: under the package's own type, which no other package provides.
struct GreetUseCase(Arc<dyn Greet>);

/// The example's package for the desktop app: its command and the use case that it receives.
///
/// A startup that leaves out a dependency does not compile:
///
/// ```compile_fail
/// # fn assemble<R: tauri::Runtime>() -> kodogu_desktop_injection::Package<R> {
/// example_desktop::build(example_desktop::Dependencies {})
/// # }
/// ```
///
/// With every dependency it does:
///
/// ```no_run
/// # use std::sync::Arc;
/// # use example_desktop::types::Greet;
/// # fn assemble<R: tauri::Runtime>(greet: Arc<dyn Greet>) -> kodogu_desktop_injection::Package<R> {
/// example_desktop::build(example_desktop::Dependencies { greet })
/// # }
/// ```
pub fn build<R: Runtime>(dependencies: Dependencies) -> Package<R> {
    let Dependencies { greet } = dependencies;
    Package::new(kodogu_desktop_injection::generate_commands![commands::example_greet])
        .provide(GreetUseCase(greet))
}

/// The commands are in a module of their own: Tauri's macro cannot define a public command at the root of a crate.
mod commands {
    use example_types::GreetInput;
    use tauri::State;

    use super::GreetUseCase;

    // Renamed to show that the dispatcher finds a command by the name Tauri answers to.
    #[kodogu_desktop_injection::command(rename = "greet_with_the_example")]
    pub fn example_greet(greet: State<'_, GreetUseCase>, name: String) -> String {
        greet.0.greet(GreetInput { name }).message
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
        let app = pending_app(OnDuplicate::Reject)
            .add_package(build(Dependencies { greet: Arc::new(Echo) }))
            .build()
            .unwrap();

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
        let app = pending_app(OnDuplicate::Reject).add_package(Package::new(
            kodogu_desktop_injection::generate_commands![commands::example_greet],
        ));

        let error = app.build().map(|_| ()).unwrap_err();

        assert!(
            matches!(
                error,
                BuildError::MissingInstance { command, instance, .. }
                    if command == "greet_with_the_example" && instance == InstanceType::of::<GreetUseCase>()
            ),
            "{error}"
        );
    }
}
