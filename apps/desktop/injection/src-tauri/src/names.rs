//! The names that the errors and the warnings of building the application give: a command's and an instance's type.

use std::any::{TypeId, type_name};
use std::borrow::Borrow;
use std::fmt;

/// The name by which the WebView calls a command, which `rename` may make different from the function's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CommandName(&'static str);

impl CommandName {
    /// For `generate_commands!`, which writes the name that `#[command]` recorded.
    #[doc(hidden)]
    pub const fn new(name: &'static str) -> Self {
        Self(name)
    }
}

impl fmt::Display for CommandName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// Lets the table look a command up by the name in an invoke.
impl Borrow<str> for CommandName {
    fn borrow(&self) -> &str {
        self.0
    }
}

impl PartialEq<&str> for CommandName {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

/// The type of an instance that a package provides or a command receives, made only from the type itself. Two values
/// are equal when their types are, as `TypeId` tells; the text, `std::any::type_name`'s, is for the diagnostics only.
#[derive(Clone, Copy, Debug)]
pub struct InstanceType {
    id: TypeId,
    name: &'static str,
}

impl InstanceType {
    pub fn of<T: ?Sized + 'static>() -> Self {
        Self { id: TypeId::of::<T>(), name: type_name::<T>() }
    }
}

impl PartialEq for InstanceType {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for InstanceType {}

impl fmt::Display for InstanceType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name)
    }
}
