//! How the startup adds packages to the pending application and builds it, through the public interface only.

use kodogu_desktop_injection::{BuildError, InstanceType, OnDuplicate, Package, PendingApp};
use kodogu_desktop_tauri_test::{Rejection, invoke, pending_app};
use proptest::prelude::*;
use serde_json::{Value, json};
use tauri::Manager;
use tauri::test::{MockRuntime, mock_builder, mock_context, noop_assets};
use tauri::utils::config::WindowConfig;

mod first {
    #[kodogu_desktop_injection::command]
    pub fn ping() -> &'static str {
        "first"
    }

    #[kodogu_desktop_injection::command(rename = "pong")]
    pub fn renamed() -> &'static str {
        "renamed"
    }
}

// The instance that a test provides more than once, and the command that tells which one the application kept.
mod marked {
    #[derive(Clone, Debug)]
    pub struct Marker(pub String);

    #[kodogu_desktop_injection::command]
    pub fn marker(marker: tauri::State<'_, Marker>) -> String {
        marker.0.clone()
    }
}

mod receiving {
    #[derive(Clone)]
    pub struct Greeting(pub &'static str);

    #[kodogu_desktop_injection::command]
    pub fn greeting(greeting: tauri::State<'_, Greeting>) -> &'static str {
        greeting.0
    }
}

// A command may name `State` by another name; Tauri's macro does not read the name.
mod aliased {
    use tauri::State as ManagedState;

    #[derive(Clone)]
    pub struct Needed(pub &'static str);
    pub type NeededState<'a> = tauri::State<'a, Needed>;

    #[kodogu_desktop_injection::command]
    pub fn through_a_renamed_import(needed: ManagedState<'_, Needed>) -> &'static str {
        needed.0
    }

    #[kodogu_desktop_injection::command]
    pub fn through_a_type_alias(needed: NeededState<'_>) -> &'static str {
        needed.0
    }
}

// Tauri exports a macro for each command at the root of the crate, so two commands of one crate cannot share a
// function's name. Two packages are two crates; here a rename gives a second command the same name.
mod second {
    #[kodogu_desktop_injection::command(rename = "ping")]
    pub fn another_ping() -> &'static str {
        "second"
    }
}

fn window<M: Manager<MockRuntime>>(app: &M) -> tauri::WebviewWindow<MockRuntime> {
    tauri::WebviewWindowBuilder::new(app, "test", Default::default())
        .build()
        .unwrap()
}

fn call<M: Manager<MockRuntime>>(app: &M, command: &str) -> Result<Value, Rejection> {
    invoke(&window(app), command, json!({}))
}

fn marker(value: &str) -> marked::Marker {
    marked::Marker(value.to_string())
}

// A package whose commands receive the marker, and one that only provides it.
fn marking(value: &str) -> Package<MockRuntime> {
    Package::new(kodogu_desktop_injection::generate_commands![marked::marker])
        .provide(marker(value))
}

fn providing(value: &str) -> Package<MockRuntime> {
    Package::new(kodogu_desktop_injection::generate_commands![]).provide(marker(value))
}

#[test]
fn no_window_of_the_configuration_exists_before_the_application_runs() {
    let mut context = mock_context(noop_assets());
    context
        .config_mut()
        .app
        .windows
        .push(WindowConfig { label: "main".to_string(), ..Default::default() });

    let app = PendingApp::new(mock_builder(), context, OnDuplicate::Reject).unwrap();
    let after_new = app.handle().webview_windows().len();
    let app = app.build().unwrap();

    assert_eq!((after_new, app.webview_windows().len()), (0, 0));
}

#[test]
fn a_command_is_not_found_before_the_application_is_built_and_found_after() {
    let app = pending_app(OnDuplicate::Reject);
    let webview = window(app.handle());

    let before = invoke(&webview, "ping", json!({}));
    let _app = app
        .add_package(Package::new(kodogu_desktop_injection::generate_commands![first::ping]))
        .build()
        .unwrap();

    assert_eq!(before, Err(Rejection::NotFound));
    assert_eq!(invoke(&webview, "ping", json!({})), Ok(json!("first")));
}

macro_rules! under_each_rule {
    ($($case:ident: $on_duplicate:expr;)*) => {$(
        mod $case {
            use super::*;

            #[test]
            fn a_command_receives_the_instance_that_its_package_provides() {
                let app = pending_app($on_duplicate)
                    .add_package(
                        Package::new(kodogu_desktop_injection::generate_commands![receiving::greeting])
                            .provide(receiving::Greeting("hello")),
                    )
                    .build()
                    .unwrap();

                assert_eq!(call(&app, "greeting"), Ok(json!("hello")));
            }

            #[test]
            fn building_with_a_command_whose_instance_no_package_provides_names_the_command_and_the_instance() {
                let app = pending_app($on_duplicate).add_package(Package::new(
                    kodogu_desktop_injection::generate_commands![receiving::greeting],
                ));

                let error = app.build().map(|_| ()).unwrap_err();

                assert!(
                    matches!(
                        error,
                        BuildError::MissingInstance { command, instance, .. }
                            if command == "greeting" && instance == InstanceType::of::<receiving::Greeting>()
                    ),
                    "{error}"
                );
            }

            /// A package's commands receive only what that package provides: an instance of another package does not
            /// stand in for one that the package's build forgot.
            #[test]
            fn building_with_a_command_whose_instance_only_another_package_provides_names_the_command_and_the_instance() {
                let app = pending_app($on_duplicate)
                    .add_package(
                        Package::new(kodogu_desktop_injection::generate_commands![])
                            .provide(receiving::Greeting("of another package")),
                    )
                    .add_package(Package::new(kodogu_desktop_injection::generate_commands![receiving::greeting]));

                let error = app.build().map(|_| ()).unwrap_err();

                assert!(
                    matches!(
                        error,
                        BuildError::MissingInstance { command, instance, .. }
                            if command == "greeting" && instance == InstanceType::of::<receiving::Greeting>()
                    ),
                    "{error}"
                );
            }
        }
    )*};
}

under_each_rule! {
    rejecting_duplicates: OnDuplicate::Reject;
    keeping_the_first_of_duplicates: OnDuplicate::KeepFirstAndWarn;
}

macro_rules! a_missing_instance_behind_an_alias_is_named {
    ($($case:ident: $command:path => $name:literal;)*) => {$(
        #[test]
        fn $case() {
            let app = pending_app(OnDuplicate::KeepFirstAndWarn)
                .add_package(Package::new(kodogu_desktop_injection::generate_commands![$command]));

            let error = app.build().map(|_| ()).unwrap_err();

            assert!(
                matches!(
                    error,
                    BuildError::MissingInstance { command, instance, .. }
                        if command == $name && instance == InstanceType::of::<aliased::Needed>()
                ),
                "{error}"
            );
        }
    )*};
}

a_missing_instance_behind_an_alias_is_named! {
    a_renamed_import_of_state: aliased::through_a_renamed_import => "through_a_renamed_import";
    a_type_alias_of_state: aliased::through_a_type_alias => "through_a_type_alias";
}

#[test]
fn commands_behind_aliases_receive_the_instance_when_it_is_provided() {
    let app = pending_app(OnDuplicate::Reject)
        .add_package(
            Package::new(kodogu_desktop_injection::generate_commands![
                aliased::through_a_renamed_import,
                aliased::through_a_type_alias,
            ])
            .provide(aliased::Needed("aliased")),
        )
        .build()
        .unwrap();

    let webview = window(&app);
    assert_eq!(
        (
            invoke(&webview, "through_a_renamed_import", json!({})),
            invoke(&webview, "through_a_type_alias", json!({})),
        ),
        (Ok(json!("aliased")), Ok(json!("aliased")))
    );
}

#[test]
fn a_second_instance_is_rejected_in_a_build_for_development() {
    let app = pending_app(OnDuplicate::Reject)
        .add_package(marking("first"))
        .add_package(providing("second"));

    let error = app.build().map(|_| ()).unwrap_err();

    assert!(
        matches!(error, BuildError::DuplicateInstance { instance, .. } if instance == InstanceType::of::<marked::Marker>()),
        "the error names the instance: {error}"
    );
}

#[test]
fn a_second_instance_keeps_the_first_and_goes_on_in_a_release_build() {
    let app = pending_app(OnDuplicate::KeepFirstAndWarn)
        .add_package(marking("first"))
        .add_package(providing("second"))
        .build()
        .unwrap();

    assert_eq!(call(&app, "marker"), Ok(json!("first")));
}

#[test]
fn a_command_name_in_two_packages_is_rejected_in_a_build_for_development() {
    let app = pending_app(OnDuplicate::Reject)
        .add_package(Package::new(kodogu_desktop_injection::generate_commands![first::ping]))
        .add_package(Package::new(kodogu_desktop_injection::generate_commands![
            second::another_ping
        ]));

    let error = app.build().map(|_| ()).unwrap_err();

    assert!(
        matches!(error, BuildError::DuplicateCommand { name, .. } if name == "ping"),
        "{error}"
    );
}

#[test]
fn a_command_name_in_two_packages_keeps_the_first_package_in_a_release_build() {
    let app = pending_app(OnDuplicate::KeepFirstAndWarn)
        .add_package(Package::new(kodogu_desktop_injection::generate_commands![first::ping]))
        .add_package(Package::new(kodogu_desktop_injection::generate_commands![
            second::another_ping
        ]))
        .build()
        .unwrap();

    assert_eq!(call(&app, "ping"), Ok(json!("first")));
}

#[test]
fn a_renamed_command_is_called_by_its_new_name() {
    let app = pending_app(OnDuplicate::Reject)
        .add_package(Package::new(kodogu_desktop_injection::generate_commands![
            first::ping,
            first::renamed
        ]))
        .build()
        .unwrap();

    let webview = window(&app);
    assert_eq!(invoke(&webview, "pong", json!({})), Ok(json!("renamed")));
    assert_eq!(
        invoke(&webview, "renamed", json!({})),
        Err(Rejection::NotFound),
        "the function's name is not the command's"
    );
}

fn a_rule() -> impl Strategy<Value = OnDuplicate> {
    prop_oneof![Just(OnDuplicate::Reject), Just(OnDuplicate::KeepFirstAndWarn)]
}

proptest! {
    // Each case builds an application on the mock runtime.
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn of_any_number_of_instances_of_one_type_the_commands_receive_the_first_or_the_start_stops(
        on_duplicate in a_rule(),
        values in prop::collection::vec(".*", 1..8),
    ) {
        let app = values[1..]
            .iter()
            .fold(pending_app(on_duplicate).add_package(marking(&values[0])), |app, value| {
                app.add_package(providing(value))
            });

        let built = app.build();

        match (on_duplicate, values.len()) {
            (OnDuplicate::Reject, 2..) => {
                let error = built.map(|_| ()).unwrap_err();
                prop_assert!(
                    matches!(error, BuildError::DuplicateInstance { instance, .. } if instance == InstanceType::of::<marked::Marker>()),
                    "{}",
                    error
                );
            }
            _ => prop_assert_eq!(call(&built.unwrap(), "marker"), Ok(json!(values[0]))),
        }
    }

    #[test]
    fn of_one_command_name_in_any_number_of_packages_the_first_answers_or_the_start_stops(
        on_duplicate in a_rule(),
        packages in prop::collection::vec(any::<bool>(), 1..=8),
    ) {
        let app = packages.iter().fold(pending_app(on_duplicate), |app, &is_first| {
            app.add_package(Package::new(if is_first {
                kodogu_desktop_injection::generate_commands![first::ping]
            } else {
                kodogu_desktop_injection::generate_commands![second::another_ping]
            }))
        });

        let built = app.build();

        match (on_duplicate, packages.len()) {
            (OnDuplicate::Reject, 2..) => {
                let error = built.map(|_| ()).unwrap_err();
                prop_assert!(matches!(error, BuildError::DuplicateCommand { name, .. } if name == "ping"), "{}", error);
            }
            _ => {
                let answer = if packages[0] { "first" } else { "second" };
                prop_assert_eq!(call(&built.unwrap(), "ping"), Ok(json!(answer)));
            }
        }
    }
}
