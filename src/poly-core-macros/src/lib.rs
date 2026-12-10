//! `poly-core-macros` — procedural macros for `poly-core`.
//!
//! Kept in their own crate on purpose: proc-macros compile as a separate
//! crate type and must never carry domain logic — that stays in `core`.

mod lattice;

use proc_macro::TokenStream;
use quote::quote;
use syn::{ItemFn, parse_macro_input};

/// Marks a `core` function as a stateless port callable by every face.
///
/// Validates at compile time that the function obeys Law 2 (stateless,
/// synchronous, monomorphic) and Law 3 (all argument and return types stay
/// within the poly-core Type Lattice).
#[proc_macro_attribute]
pub fn port(_attr: TokenStream, item: TokenStream) -> TokenStream {
    let input = parse_macro_input!(item as ItemFn);
    if let Err(err) = lattice::validate_port_fn(&input) {
        return err.to_compile_error().into();
    }
    quote! { #input }.into()
}
