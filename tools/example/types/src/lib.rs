//! The example of a tool, which exists for tests only: what its use case takes and returns, and the interface by
//! which code outside the resident asks for it. No application depends on the example outside its tests.

/// Input Data of the use case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GreetInput {
    pub name: String,
}

/// Output Data of the use case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GreetOutput {
    pub message: String,
}

/// The use case as its callers see it. The tool's part for the desktop app names this and not the domain.
pub trait Greet: Send + Sync {
    fn greet(&self, input: GreetInput) -> GreetOutput;
}
