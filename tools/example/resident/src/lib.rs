//! The example's part for the resident: builds its use case from the instances that the resident's startup hands
//! over.

use std::sync::Arc;

use example_domain::domain::Salutation;
use example_domain::use_cases::{GreetUseCase, SalutationSource};
use example_types::Greet;
use kodogu_resident_foundation::config::AppConfigStore;

/// The example's types, for a startup: a startup declares the tool's parts for each application and not its types.
pub use example_types as types;

/// What the example's part for the resident needs from the resident. A startup that does not hand over every field does not compile.
pub struct Dependencies {
    pub config_store: Arc<AppConfigStore>,
}

/// What the example's part for the resident gives to the resident's caller.
pub struct Example {
    pub greet: Arc<dyn Greet>,
}

/// The salutation is read from the settings store. A setting of the popover stands in for a setting of the tool's
/// own, which the unit of settings designs.
struct FromSettings(Arc<AppConfigStore>);

impl SalutationSource for FromSettings {
    fn salutation(&self) -> Salutation {
        Salutation(format!("Hello after {} ms", self.0.get().popover.behavior.toggle_debounce_ms.0))
    }
}

pub fn build(dependencies: Dependencies) -> Example {
    let Dependencies { config_store } = dependencies;
    Example { greet: Arc::new(GreetUseCase::new(FromSettings(config_store))) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use example_types::GreetInput;
    use kodogu_resident_foundation::config::domain::Milliseconds;
    use redb::{Database, backends::InMemoryBackend};

    #[test]
    fn the_use_case_reads_the_store_that_was_handed_over() {
        let db = Database::builder()
            .create_with_backend(InMemoryBackend::new())
            .expect("database");
        let config_store = Arc::new(AppConfigStore::new(db).expect("store"));
        let mut config = config_store.get();
        config.popover.behavior.toggle_debounce_ms = Milliseconds(12_345);
        config_store.set(config).expect("set");

        let Example { greet } = build(Dependencies { config_store });

        assert_eq!(
            greet.greet(GreetInput { name: "KoDoGu".to_string() }).message,
            "Hello after 12345 ms, KoDoGu"
        );
    }
}
