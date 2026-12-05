//! The foundation of the desktop app on the Rust side: what the application manages itself, and what the Tauri
//! crates of the tools may use. It names no tool.

mod config;
pub mod init;

use std::sync::Arc;

use kodogu_resident_foundation::config::AppConfigStore;
use tauri::Runtime;

use kodogu_desktop_injection::{Package, PendingApp};

pub use crate::init::popover::Popover;

use crate::config::ConfigStore;

/// What the commands of this crate need from the desktop app's startup. A startup that does not hand over every
/// field does not compile.
pub struct Dependencies {
    pub config_store: Arc<AppConfigStore>,
    /// Whether the popover stays shown when it loses the focus, for inspecting it with the development tools. The
    /// startup takes it from the host, such as an environment variable.
    pub keep_popover_open: bool,
}

/// The foundation, built from its dependencies: its package, and the popover that its command receives. The startup
/// has the popover, which it gives to the tray once the application is built, only by adding the package.
#[must_use = "the foundation is in the application only after it is added to the pending application"]
pub struct Foundation<R: Runtime> {
    package: Package<R>,
    popover: Arc<Popover>,
}

impl<R: Runtime> Foundation<R> {
    /// Adds the foundation's package to `app`, and gives the popover that its command receives.
    #[must_use = "the application runs only after it is built, and the tray needs the popover"]
    pub fn add_to(self, app: PendingApp<R>) -> (PendingApp<R>, Arc<Popover>) {
        (app.add_package(self.package), self.popover)
    }
}

/// Builds the foundation from its dependencies.
///
/// A startup that leaves out a dependency does not compile:
///
/// ```compile_fail
/// # fn assemble<R: tauri::Runtime>() -> kodogu_desktop_foundation::Foundation<R> {
/// kodogu_desktop_foundation::build(kodogu_desktop_foundation::Dependencies {})
/// # }
/// ```
///
/// With every dependency it does:
///
/// ```no_run
/// # use std::sync::Arc;
/// # use kodogu_resident_foundation::config::AppConfigStore;
/// # fn assemble<R: tauri::Runtime>(config_store: Arc<AppConfigStore>) -> kodogu_desktop_foundation::Foundation<R> {
/// kodogu_desktop_foundation::build(kodogu_desktop_foundation::Dependencies {
///     config_store,
///     keep_popover_open: false,
/// })
/// # }
/// ```
pub fn build<R: Runtime>(dependencies: Dependencies) -> Foundation<R> {
    let Dependencies { config_store, keep_popover_open } = dependencies;
    let popover = Arc::new(Popover::new(keep_popover_open));
    let package = Package::new(kodogu_desktop_injection::generate_commands![
        init::popover::resize_popover,
        config::commands::get_config,
        config::commands::set_config,
    ])
    .provide(ConfigStore(config_store))
    .provide(Arc::clone(&popover));
    Foundation { package, popover }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kodogu_desktop_injection::{BuildError, InstanceType, OnDuplicate};
    use kodogu_desktop_tauri_test::{invoke, pending_app};
    use kodogu_resident_foundation::config::AppConfig;
    use redb::{Database, backends::InMemoryBackend};
    use serde_json::{Value, json};

    fn config_store() -> Arc<AppConfigStore> {
        let database = Database::builder().create_with_backend(InMemoryBackend::new()).unwrap();
        Arc::new(AppConfigStore::new(database).unwrap())
    }

    fn dependencies() -> Dependencies {
        Dependencies { config_store: config_store(), keep_popover_open: false }
    }

    macro_rules! a_missing_instance_is_named_when_the_application_is_built {
        ($($case:ident: $command:path => $name:literal, $instance:ty;)*) => {$(
            #[test]
            fn $case() {
                // The commands in a package without what they receive.
                let app = pending_app(OnDuplicate::KeepFirstAndWarn)
                    .add_package(Package::new(kodogu_desktop_injection::generate_commands![$command]));

                let error = app.build().map(|_| ()).unwrap_err();

                assert!(
                    matches!(
                        error,
                        BuildError::MissingInstance { command, instance, .. }
                            if command == $name && instance == InstanceType::of::<$instance>()
                    ),
                    "{error}"
                );
            }
        )*};
    }

    a_missing_instance_is_named_when_the_application_is_built! {
        the_settings_store: config::commands::get_config => "get_config", ConfigStore;
        the_popover: init::popover::resize_popover => "resize_popover", Arc<Popover>;
    }

    #[test]
    fn the_popover_stays_open_on_focus_loss_as_the_startup_says() {
        let keeps = |keep_popover_open| {
            let foundation = build::<tauri::test::MockRuntime>(Dependencies {
                config_store: config_store(),
                keep_popover_open,
            });
            foundation.popover.keeps_open()
        };

        assert_eq!((keeps(true), keeps(false)), (true, false));
    }

    #[test]
    fn each_command_receives_what_the_package_provides() {
        let app = pending_app(OnDuplicate::Reject)
            .add_package(build(dependencies()).package)
            .build()
            .unwrap();

        let webview = tauri::WebviewWindowBuilder::new(&app, "test", Default::default())
            .build()
            .unwrap();
        assert_eq!(
            (
                invoke(&webview, "resize_popover", json!({"width": 320.0, "height": 200.0})),
                invoke(&webview, "get_config", json!({})),
            ),
            (Ok(Value::Null), Ok(serde_json::to_value(AppConfig::default()).unwrap()))
        );
    }

    #[test]
    fn the_start_stops_at_a_second_foundation_in_a_build_for_development() {
        let (app, _) = build(dependencies()).add_to(pending_app(OnDuplicate::Reject));
        let (app, _) = build(dependencies()).add_to(app);

        let error = app.build().map(|_| ()).unwrap_err();

        assert!(
            matches!(
                error,
                BuildError::DuplicateInstance { instance, .. }
                    if instance == InstanceType::of::<ConfigStore>()
            ),
            "{error}"
        );
    }

    /// Another package's instance of the resident's store neither stands in for the foundation's nor collides with it.
    #[test]
    fn the_resident_store_of_another_package_is_not_the_foundations() {
        let other =
            Package::new(kodogu_desktop_injection::generate_commands![]).provide(config_store());
        let (app, _) =
            build(dependencies()).add_to(pending_app(OnDuplicate::Reject).add_package(other));

        assert!(app.build().is_ok());
    }
}
