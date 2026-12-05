use std::sync::Arc;

use kodogu_resident_foundation::config::AppConfigStore;

pub mod commands;

/// The settings store as the foundation's commands receive it. The store is the resident's, which the startup hands
/// over; the foundation provides it under this type of its own, so that no other package provides or receives it.
pub(crate) struct ConfigStore(pub(crate) Arc<AppConfigStore>);
