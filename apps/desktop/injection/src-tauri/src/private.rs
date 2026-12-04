//! What the expansion of `#[command]` uses. Not for packages.

use std::any::TypeId;
use std::collections::HashSet;
use std::marker::PhantomData;

use tauri::{Runtime, State};

use crate::names::InstanceType;

/// The types of the instances that one package provides. A command of the package is checked against them, and
/// not against what the application manages, so that another package's instance does not stand in for one that this
/// package forgot. It carries the runtime only so that the check of a command generic over it is made for that
/// runtime.
pub struct Provided<R: Runtime> {
    types: HashSet<TypeId>,
    runtime: PhantomData<fn() -> R>,
}

impl<R: Runtime> Provided<R> {
    pub(crate) fn new() -> Self {
        Self { types: HashSet::new(), runtime: PhantomData }
    }

    pub(crate) fn insert<T: 'static>(&mut self) {
        self.types.insert(TypeId::of::<T>());
    }

    fn contains<T: 'static>(&self) -> bool {
        self.types.contains(&TypeId::of::<T>())
    }
}

/// Stands for a parameter of a command by its type, which the compiler has resolved, aliases included.
pub struct Probe<A>(PhantomData<fn() -> A>);

// Written out: a derived `Default` would require `A: Default`.
impl<A> Default for Probe<A> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

/// A parameter whose type is `State<'_, T>`: `T` when the command's package does not provide it.
pub trait ManagedArgument {
    fn missing<R: Runtime>(&self, provided: &Provided<R>) -> Option<InstanceType>;
}

impl<T: Send + Sync + 'static> ManagedArgument for Probe<State<'_, T>> {
    fn missing<R: Runtime>(&self, provided: &Provided<R>) -> Option<InstanceType> {
        (!provided.contains::<T>()).then(InstanceType::of::<T>)
    }
}

/// Any other parameter. The expansion calls `missing` on `&Probe<A>`: the method resolution takes
/// `ManagedArgument` without an added reference when `A` is `State<'_, T>`, and this trait, which needs one more
/// reference, otherwise.
pub trait OtherArgument {
    fn missing<R: Runtime>(&self, _provided: &Provided<R>) -> Option<InstanceType> {
        None
    }
}

impl<A> OtherArgument for &Probe<A> {}
