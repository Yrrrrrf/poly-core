//! `#[derive(Wire)]` — validates record fields against the Type Lattice and emits static
//! `wire_spec()` metadata for `ports.json`.
//!
//! The manifest must describe the exact JSON serde produces, so any `#[serde(...)]`
//! attribute that changes key names or which keys appear is rejected here instead of
//! silently desynchronizing every generated target.

use proc_macro2::TokenStream;
use quote::quote;
use syn::ext::IdentExt;
use syn::{Attribute, Data, DeriveInput, Expr, ExprLit, Fields, Lit, Meta, spanned::Spanned};

use crate::lattice::lower;

/// Container-level serde attributes that leave the wire shape unchanged.
const CONTAINER_SERDE_OK: &[&str] = &["deny_unknown_fields"];

/// Reject every `#[serde(...)]` item not in `allowed`.
fn check_serde(attrs: &[Attribute], allowed: &[&str], place: &str) -> syn::Result<()> {
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("serde")) {
        attr.parse_nested_meta(|meta| {
            let name = meta
                .path
                .get_ident()
                .map(ToString::to_string)
                .unwrap_or_default();
            if allowed.contains(&name.as_str()) {
                return Ok(());
            }
            Err(meta.error(format!(
                "`#[serde({name})]` on a {place} is not supported by `#[derive(Wire)]`: the generated targets read and write the Rust names exactly, so renaming, skipping, flattening or defaulting would make them disagree with serde (supported: {})",
                if allowed.is_empty() {
                    "none".to_owned()
                } else {
                    allowed.join(", ")
                }
            )))
        })?;
    }
    Ok(())
}

pub fn expand_wire(input: &DeriveInput) -> syn::Result<TokenStream> {
    if !input.generics.params.is_empty() {
        return Err(syn::Error::new(
            input.generics.span(),
            "`#[derive(Wire)]` types cannot have generic parameters",
        ));
    }

    let Data::Struct(data_struct) = &input.data else {
        return Err(syn::Error::new(
            input.span(),
            "`#[derive(Wire)]` currently supports named structs only",
        ));
    };

    let Fields::Named(named) = &data_struct.fields else {
        return Err(syn::Error::new(
            data_struct.fields.span(),
            "tuple and unit structs are outside the poly-core Type Lattice (UniFFI requires named record fields)",
        ));
    };

    if named.named.is_empty() {
        return Err(syn::Error::new(
            named.span(),
            "`#[derive(Wire)]` structs must have at least one field (Kotlin forbids 0-field data classes)",
        ));
    }

    check_serde(&input.attrs, CONTAINER_SERDE_OK, "struct")?;

    let mut field_entries = Vec::with_capacity(named.named.len());
    for field in &named.named {
        check_serde(&field.attrs, &[], "field")?;
        let field_ty = lower(&field.ty)?;
        // serde writes `r#type` as `type`: the manifest records the wire name.
        let field_name = field
            .ident
            .as_ref()
            .map(|ident| ident.unraw().to_string())
            .unwrap_or_default();
        field_entries.push(quote! { (#field_name, #field_ty) });
    }

    let ident = &input.ident;
    let type_name = ident.unraw().to_string();
    let doc = extract_doc(&input.attrs);

    Ok(quote! {
        impl #ident {
            /// Static IR specification emitted by `#[derive(Wire)]`.
            pub const fn wire_spec() -> (&'static str, &'static str, &'static [(&'static str, &'static str)]) {
                (#type_name, #doc, &[#(#field_entries),*])
            }
        }
    })
}

pub(crate) fn extract_doc(attrs: &[Attribute]) -> String {
    let lines: Vec<String> = attrs
        .iter()
        .filter_map(|attr| {
            if !attr.path().is_ident("doc") {
                return None;
            }
            let Meta::NameValue(nv) = &attr.meta else {
                return None;
            };
            let Expr::Lit(ExprLit {
                lit: Lit::Str(lit), ..
            }) = &nv.value
            else {
                return None;
            };
            Some(lit.value().trim().to_owned())
        })
        .filter(|line| !line.is_empty())
        .collect();
    lines.join(" ")
}
