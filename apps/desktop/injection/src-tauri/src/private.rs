//! What the expansion of `#[command]` uses. Not for packages.

use std::marker::PhantomData;

use tauri::State;

use crate::names::InstanceType;

/// Stands for a parameter of a command by its type, which the compiler has resolved, aliases included.
pub struct Probe<A>(PhantomData<fn() -> A>);

// Written out: a derived `Default` would require `A: Default`.
impl<A> Default for Probe<A> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

/// A parameter whose type is `State<'_, T>`: it receives the instance of type `T`.
pub trait ManagedArgument {
    fn received(&self) -> Option<InstanceType>;
}

impl<T: Send + Sync + 'static> ManagedArgument for Probe<State<'_, T>> {
    fn received(&self) -> Option<InstanceType> {
        Some(InstanceType::of::<T>())
    }
}

/// Any other parameter, which receives no instance. The expansion calls `received` on `&Probe<A>`: the method
/// resolution takes `ManagedArgument` without an added reference when `A` is `State<'_, T>`, and this trait, which
/// needs one more reference, otherwise.
pub trait OtherArgument {
    fn received(&self) -> Option<InstanceType> {
        None
    }
}

impl<A> OtherArgument for &Probe<A> {}

/// The instances that a command receives, from what each of its parameters receives.
pub fn received<const N: usize>(parameters: [Option<InstanceType>; N]) -> Vec<InstanceType> {
    parameters.into_iter().flatten().collect()
}
