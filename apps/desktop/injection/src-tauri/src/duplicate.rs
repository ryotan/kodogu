//! What happens when two packages put a command of one name into the application.

use suzunari_error::*;

use crate::error::{BuildError, DuplicateCommandError};
use crate::names::CommandName;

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

    /// Whether the first stays and the startup goes on.
    fn keeps_first(self) -> bool {
        match self {
            Self::Reject => false,
            Self::KeepFirstAndWarn => true,
        }
    }

    /// What follows when a command is put into the command table while one of its name is there already.
    pub(crate) fn second_command(self, name: CommandName) -> Result<(), BuildError> {
        ensure!(self.keeps_first(), DuplicateCommandError { name });
        tracing::warn!("The command `{name}` is in two packages; the first one is kept");
        Ok(())
    }
}
