//! The macros of `kodogu-desktop-injection`, which re-exports them. A package uses them from there.
//!
//! `#[command]` puts Tauri's `#[tauri::command]` on a function and records, beside it, the name by which the WebView
//! calls it, which `rename` may make different from the function's name, and a check that the instances it receives
//! as `State<'_, T>`, by its own name or an alias, are managed. `generate_commands!` builds the `Commands` of a package from those and Tauri's
//! `generate_handler!`, so that the name the dispatcher looks up is always the name Tauri answers to, and the startup
//! can check every command before any window exists.

use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::ext::IdentExt;
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::visit_mut::VisitMut;
use syn::{
    Expr, ExprLit, FnArg, ItemFn, Lifetime, Lit, Meta, Path, Token, Type, parse_macro_input,
};

// In capitals, as a constant's name is written. Two function names in snake case are still two names in capitals.
fn name_constant(function: &syn::Ident) -> syn::Ident {
    format_ident!("__KODOGU_COMMAND_NAME_{}", function.unraw().to_string().to_uppercase())
}

fn check_function(function: &syn::Ident) -> syn::Ident {
    format_ident!("__kodogu_command_check_{}", function)
}

/// Replaces every lifetime with `'_`, so that a parameter's type can be named in the body of the check.
struct EraseLifetimes;

impl VisitMut for EraseLifetimes {
    fn visit_lifetime_mut(&mut self, lifetime: &mut Lifetime) {
        *lifetime = Lifetime::new("'_", lifetime.apostrophe);
    }
}

/// Marks a Tauri command of a package. Takes the arguments of `#[tauri::command]` that have the form of a
/// `syn::Meta`, such as `rename = "..."`, and passes them on. The keyword `async` is not accepted yet.
#[proc_macro_attribute]
pub fn command(arguments: TokenStream, item: TokenStream) -> TokenStream {
    let parsed = match Punctuated::<Meta, Token![,]>::parse_terminated.parse(arguments.clone()) {
        Ok(parsed) => parsed,
        Err(error) => return error.to_compile_error().into(),
    };
    let function = parse_macro_input!(item as ItemFn);
    let identifier = &function.sig.ident;

    let renames: Vec<&syn::MetaNameValue> = parsed
        .iter()
        .filter_map(|meta| match meta {
            Meta::NameValue(pair) if pair.path.is_ident("rename") => Some(pair),
            _ => None,
        })
        .collect();
    // Tauri's macro takes the last `rename` and this one records a name for the table, so a second is rejected.
    if let [_, second, ..] = renames.as_slice() {
        return syn::Error::new_spanned(second, "a command is renamed once")
            .to_compile_error()
            .into();
    }
    let renamed = renames.first().and_then(|pair| match &pair.value {
        Expr::Lit(ExprLit { lit: Lit::Str(name), .. }) => Some(name.value()),
        _ => None,
    });
    let name = renamed.unwrap_or_else(|| identifier.to_string());
    let constant = name_constant(identifier);
    let check = check_function(identifier);
    // The check names the parameters' types, which may name the command's runtime, so it takes the same parameter.
    let type_parameters: Vec<&syn::Ident> =
        function.sig.generics.type_params().map(|parameter| &parameter.ident).collect();
    let runtime = match type_parameters.as_slice() {
        [] => format_ident!("__KodoguRuntime"),
        [runtime] => (*runtime).clone(),
        _ => {
            return syn::Error::new_spanned(
                &function.sig.generics,
                "a command of a package has at most one type parameter, its `tauri::Runtime`",
            )
            .to_compile_error()
            .into();
        }
    };
    let types: Vec<Type> = function
        .sig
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
        .collect();
    let arguments = proc_macro2::TokenStream::from(arguments);
    let visibility = &function.vis;

    quote! {
        #[::tauri::command(#arguments)]
        #function

        #[doc(hidden)]
        #visibility const #constant: &str = #name;

        /// The first instance that the command receives as `State` and its package does not provide. Each parameter is told by its type as the compiler resolves it, so an alias of `State` is checked.
        #[doc(hidden)]
        #visibility fn #check<#runtime: ::tauri::Runtime>(
            provided: &::kodogu_desktop_injection::private::Provided<#runtime>,
        ) -> ::core::option::Option<::kodogu_desktop_injection::InstanceType> {
            use ::kodogu_desktop_injection::private::{ManagedArgument as _, OtherArgument as _};
            let _ = provided;
            #(
                if let ::core::option::Option::Some(missing) =
                    (&::kodogu_desktop_injection::private::Probe::<#types>::default()).missing(provided)
                {
                    return ::core::option::Option::Some(missing);
                }
            )*
            ::core::option::Option::None
        }
    }
    .into()
}

/// The `Commands` of a package: its commands by their paths, as `tauri::generate_handler!` takes them.
#[proc_macro]
pub fn generate_commands(input: TokenStream) -> TokenStream {
    let paths = match Punctuated::<Path, Token![,]>::parse_terminated.parse(input) {
        Ok(paths) => paths,
        Err(error) => return error.to_compile_error().into(),
    };
    let beside = |path: &Path, item: fn(&syn::Ident) -> syn::Ident| {
        let mut beside = path.clone();
        if let Some(last) = beside.segments.last_mut() {
            last.ident = item(&last.ident);
        }
        beside
    };
    let names = paths.iter().map(|path| beside(path, name_constant));
    let checks = paths.iter().map(|path| beside(path, check_function));
    let commands = paths.iter();

    quote! {
        ::kodogu_desktop_injection::Commands::new(
            ::std::vec![#((
                ::kodogu_desktop_injection::CommandName::new(#names),
                #checks as ::kodogu_desktop_injection::CommandCheck<_>,
            )),*],
            ::tauri::generate_handler![#(#commands),*],
        )
    }
    .into()
}
