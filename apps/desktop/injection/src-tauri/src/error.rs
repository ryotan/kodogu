//! Why building the pending application fails: what the check of a package and the rule for a duplicate raise, and
//! what `PendingApp::build` returns.

use suzunari_error::*;

use crate::names::{CommandName, InstanceType};

/// Why the pending application was not built.
#[suzunari_error]
#[suzu(context(suffix(Error)), visibility(pub(crate)))]
pub enum BuildError {
    #[suzu(display("The command `{name}` is in two packages"))]
    DuplicateCommand { name: CommandName },
    #[suzu(display(
        "The command `{command}` receives `{instance}`, which its package does not provide"
    ))]
    MissingInstance { command: CommandName, instance: InstanceType },
}
