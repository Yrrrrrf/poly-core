//! `poly-core-macros` — procedural macros for `poly-core`.
//!
//! Kept in their own crate on purpose: proc-macros compile as a separate
//! crate type and must never carry domain logic — that stays in `core`.

mod lattice;
mod wire;

use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{DeriveInput, ItemFn, parse_macro_input};

/// Marks a `core` function as a stateless port callable by every face.
///
/// Strictly enforces `(req: Request) -> Result<Response, Error>`, Law 2
/// (stateless, synchronous, monomorphic), and Law 3 (Type Lattice), and emits
/// static `__POLY_PORT_<NAME>` metadata for automatic `ports.json` IR export.
#[proc_macro_attribute]
pub fn port(_attr: TokenStream, item: TokenStream) -> TokenStream {
    let input = parse_macro_input!(item as ItemFn);
    let meta = match lattice::validate_port_fn(&input) {
        Ok(meta) => meta,
        Err(err) => return err.to_compile_error().into(),
    };

    let name = input.sig.ident.to_string();
    let const_ident = format_ident!("__POLY_PORT_{}", name.to_uppercase());
    let doc = wire::extract_doc(&input.attrs);
    let in_ty = meta.input;
    let out_ty = meta.output;
    let err_ty = meta.error;

    quote! {
        #input

        #[doc(hidden)]
        pub const #const_ident: (&'static str, &'static str, &'static str, &'static str, &'static str) =
            (#name, #doc, #in_ty, #out_ty, #err_ty);
    }
    .into()
}

/// Validates a wire record struct against the poly-core Type Lattice and emits
/// a `const fn wire_spec()` used to export `ports.json` automatically.
#[proc_macro_derive(Wire)]
pub fn derive_wire(item: TokenStream) -> TokenStream {
    let input = parse_macro_input!(item as DeriveInput);
    match wire::expand_wire(input) {
        Ok(ts) => ts.into(),
        Err(err) => err.to_compile_error().into(),
    }
}
