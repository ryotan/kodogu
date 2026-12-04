//! What happens when two packages put the same thing into the application: an instance of one type, or a command of
//! one name.

use suzunari_error::*;

use crate::commands::{BuildError, DuplicateInstanceError};
use crate::names::InstanceType;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnDuplicate {
    /// The startup stops. For a build for development.
    Reject,
    /// The first stays, a warning names the duplicate, and the startup goes on. For a release build.
    KeepFirstAndWarn,
}

impl OnDuplicate {
    /// The rule of the build that is running.
    pub fn of_this_build() -> Self {
        if cfg!(debug_assertions) { Self::Reject } else { Self::KeepFirstAndWarn }
    }

    /// What follows when an instance of `T` is put into the managed state while one is managed already.
    pub(crate) fn second_instance<T: 'static>(self) -> Result<(), BuildError> {
        let instance = InstanceType::of::<T>();
        ensure!(self == Self::KeepFirstAndWarn, DuplicateInstanceError { instance });
        tracing::warn!("The instance `{instance}` was provided twice; the first one is kept");
        Ok(())
    }
}
