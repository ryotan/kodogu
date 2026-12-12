//! The use case of the example. What it needs is in its fields, without a type of Tauri or of an application.

use example_types::{Greet, GreetInput, GreetOutput};

use crate::domain::{Salutation, word};

/// What the use case needs from outside: where the salutation comes from.
pub trait SalutationSource: Send + Sync {
    fn salutation(&self) -> Salutation;
}

pub struct GreetUseCase<S> {
    source: S,
}

impl<S: SalutationSource> GreetUseCase<S> {
    pub fn new(source: S) -> Self {
        Self { source }
    }
}

impl<S: SalutationSource> Greet for GreetUseCase<S> {
    fn greet(&self, input: GreetInput) -> GreetOutput {
        GreetOutput { message: word(&self.source.salutation(), &input.name) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed(&'static str);

    impl SalutationSource for Fixed {
        fn salutation(&self) -> Salutation {
            Salutation(self.0.to_string())
        }
    }

    #[test]
    fn the_use_case_runs_with_a_replacement_for_what_it_receives() {
        let use_case = GreetUseCase::new(Fixed("Good evening"));

        let output = use_case.greet(GreetInput { name: "KoDoGu".to_string() });

        assert_eq!(output.message, "Good evening, KoDoGu");
    }
}
