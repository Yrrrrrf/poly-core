//! `#[derive(Wire)]` — validates record fields against the Type Lattice
//! and emits static `wire_spec()` metadata for automatic `ports.json` IR export.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Attribute, Data, DeriveInput, Expr, ExprLit, Fields, Lit, Meta, spanned::Spanned};

use crate::lattice::{TypeContext, type_to_ir_string, validate_type};

pub fn expand_wire(input: DeriveInput) -> syn::Result<TokenStream> {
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

    let mut field_entries = Vec::with_capacity(named.named.len());
    for field in &named.named {
        validate_type(&field.ty, TypeContext::Field)?;
        let field_name = field.ident.as_ref().expect("named field").to_string();
        let field_ty = type_to_ir_string(&field.ty);
        field_entries.push(quote! { (#field_name, #field_ty) });
    }

    let ident = &input.ident;
    let type_name = ident.to_string();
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
