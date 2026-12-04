//! The domain of the example: how a greeting is worded.

/// The words that open a greeting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Salutation(pub String);

/// Words a greeting for `name`.
pub fn word(salutation: &Salutation, name: &str) -> String {
    format!("{}, {name}", salutation.0)
}
