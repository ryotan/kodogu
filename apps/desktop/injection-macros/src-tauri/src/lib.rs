//! The macros of `kodogu-desktop-injection`, which re-exports them. A package uses them from there.
//!
//! `#[command]` puts Tauri's `#[tauri::command]` on a function and writes, beside it, a function that gives the command
//! as a value: the name by which the WebView calls it, which `rename` may make different from the function's name, the
//! instances that it receives as `State<'_, T>`, by its own name or an alias, and Tauri's handler of it.
//! `generate_commands!` makes that handler with Tauri's `generate_handler!` where the package lists the command, and
//! builds the `Commands` of the package from the values, so that the name the command table looks up is always the
//! name Tauri answers to, and the startup can check every command before any window exists.

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::ext::IdentExt;
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::visit_mut::VisitMut;
use syn::{
    Expr, ExprLit, FnArg, Generics, Ident, ItemFn, Lifetime, Lit, Meta, MetaNameValue, Path,
    Signature, Token, Type, parse_macro_input,
};

/// The function beside a command's function that gives the command as a value.
fn value_function(function: &Ident) -> Ident {
    format_ident!("__kodogu_command_{}", function.unraw())
}

/// Marks a Tauri command of a package. Takes the arguments of `#[tauri::command]` that have the form of a
/// `syn::Meta`, such as `rename = "..."`, and passes them on. The keyword `async` is not accepted yet.
///
/// Beside the command it writes the function `__kodogu_command_<function>`, which `generate_commands!` calls. The
/// names that begin with `__kodogu_` are the macros': a package gives no item such a name.
#[proc_macro_attribute]
pub fn command(arguments: TokenStream, item: TokenStream) -> TokenStream {
    let parsed = match Punctuated::<Meta, Token![,]>::parse_terminated.parse(arguments.clone()) {
        Ok(parsed) => parsed,
        Err(error) => return error.to_compile_error().into(),
    };
    let function = parse_macro_input!(item as ItemFn);
    written(arguments.into(), &parsed, &function)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// The name by which the WebView calls the command: the one that `rename` gives, or the function's.
fn command_name(arguments: &Punctuated<Meta, Token![,]>, function: &Ident) -> syn::Result<String> {
    let renames: Vec<&MetaNameValue> = arguments
        .iter()
        .filter_map(|meta| match meta {
            Meta::NameValue(pair) if pair.path.is_ident("rename") => Some(pair),
            _ => None,
        })
        .collect();
    // Tauri's macro takes the last `rename` and this one records a name for the table, so a second is rejected.
    if let [_, second, ..] = renames.as_slice() {
        return Err(syn::Error::new_spanned(second, "a command is renamed once"));
    }
    let renamed = renames.first().and_then(|pair| match &pair.value {
        Expr::Lit(ExprLit { lit: Lit::Str(name), .. }) => Some(name.value()),
        _ => None,
    });
    Ok(renamed.unwrap_or_else(|| function.to_string()))
}

/// The runtime that the written function names: the command's type parameter, or, for a command that has none and
/// so names no runtime, one of the function's own.
fn runtime_parameter(generics: &Generics) -> syn::Result<Ident> {
    let type_parameters: Vec<&Ident> =
        generics.type_params().map(|parameter| &parameter.ident).collect();
    match type_parameters.as_slice() {
        [] => Ok(format_ident!("__KodoguRuntime")),
        [runtime] => Ok((*runtime).clone()),
        _ => Err(syn::Error::new_spanned(
            generics,
            "a command of a package has at most one type parameter, its `tauri::Runtime`",
        )),
    }
}

/// Replaces every lifetime with `'_`, so that a parameter's type can be named in the body of the written function.
struct EraseLifetimes;

impl VisitMut for EraseLifetimes {
    fn visit_lifetime_mut(&mut self, lifetime: &mut Lifetime) {
        *lifetime = Lifetime::new("'_", lifetime.apostrophe);
    }
}

/// The types of the command's parameters, as the written function names them.
fn parameter_types(signature: &Signature) -> Vec<Type> {
    signature
        .inputs
        .iter()
        .filter_map(|input| match input {
            FnArg::Typed(pattern) => {
                let mut ty = (*pattern.ty).clone();
                EraseLifetimes.visit_type_mut(&mut ty);
                Some(ty)
            }
            FnArg::Receiver(_) => None,
        })
        .collect()
}

/// The command with Tauri's attribute, and beside it the function that gives the command as a value. The written
/// function names the parameters' types, which may name the command's runtime, so it takes the same parameter.
fn written(
    arguments: TokenStream2,
    parsed: &Punctuated<Meta, Token![,]>,
    function: &ItemFn,
) -> syn::Result<TokenStream2> {
    let name = command_name(parsed, &function.sig.ident)?;
    let runtime = runtime_parameter(&function.sig.generics)?;
    let value = value_function(&function.sig.ident);
    let types = parameter_types(&function.sig);
    let visibility = &function.vis;

    Ok(quote! {
        #[::tauri::command(#arguments)]
        #function

        /// The command as a value: its name, the instances that it receives as `State`, and Tauri's handler of it,
        /// which `generate_commands!` makes where the package lists the command. Each parameter is told by its type
        /// as the compiler resolves it, so an alias of `State` is seen as well.
        #[doc(hidden)]
        #visibility fn #value<#runtime: ::tauri::Runtime>(
            __kodogu_handler: impl ::core::ops::Fn(::tauri::ipc::Invoke<#runtime>) -> bool
                + ::core::marker::Send
                + ::core::marker::Sync
                + 'static,
        ) -> ::kodogu_desktop_injection::Command<#runtime> {
            use ::kodogu_desktop_injection::private::{ManagedArgument as _, OtherArgument as _};
            ::kodogu_desktop_injection::Command::new(
                ::kodogu_desktop_injection::CommandName::new(#name),
                ::kodogu_desktop_injection::private::received([
                    #((&::kodogu_desktop_injection::private::Probe::<#types>::default()).received()),*
                ]),
                __kodogu_handler,
            )
        }
    })
}

/// The `Commands` of a package: its commands by their paths, as `tauri::generate_handler!` takes them.
#[proc_macro]
pub fn generate_commands(input: TokenStream) -> TokenStream {
    let paths = match Punctuated::<Path, Token![,]>::parse_terminated.parse(input) {
        Ok(paths) => paths,
        Err(error) => return error.to_compile_error().into(),
    };
    // The function that gives the command as a value is beside the command's function. The handler is made here,
    // where the package lists the command, by the path that the package wrote.
    let values = paths.iter().map(|path| {
        let mut value = path.clone();
        if let Some(last) = value.segments.last_mut() {
            last.ident = value_function(&last.ident);
        }
        quote!(#value(::tauri::generate_handler![#path]))
    });

    quote! {
        ::kodogu_desktop_injection::Commands::new(::std::vec![#(#values),*])
    }
    .into()
}
