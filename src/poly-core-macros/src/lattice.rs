//! Compile-time Type Lattice validator for `#[port]` functions.
//!
//! Enforces Law 2 (stateless functions) and Law 3 (the Type Lattice:
//! the intersection of UniFFI, PyO3, wasm-bindgen, and JSON).

use syn::{FnArg, GenericArgument, ItemFn, PathArguments, ReturnType, Type, spanned::Spanned};

/// Validate that a `#[port]` function obeys statelessness and the Type Lattice.
pub fn validate_port_fn(func: &ItemFn) -> syn::Result<()> {
    let sig = &func.sig;

    if let Some(asyncness) = sig.asyncness {
        return Err(syn::Error::new(
            asyncness.span(),
            "`#[port]` functions must be synchronous and stateless (remove `async`)",
        ));
    }

    if let syn::Safety::Unsafe(token) = &sig.safety {
        return Err(syn::Error::new(
            token.span(),
            "`#[port]` functions must be safe Rust (remove `unsafe`)",
        ));
    }

    if !sig.generics.params.is_empty() {
        return Err(syn::Error::new(
            sig.generics.span(),
            "`#[port]` functions cannot have generic parameters — port signatures must be monomorphic",
        ));
    }

    for arg in &sig.inputs {
        match arg {
            FnArg::Receiver(receiver) => {
                return Err(syn::Error::new(
                    receiver.span(),
                    "`#[port]` functions must be stateless (no `self`, `&self`, or `&mut self`)",
                ));
            }
            FnArg::Typed(pat_ty) => {
                validate_type(&pat_ty.ty)?;
            }
        }
    }

    if let ReturnType::Type(_, ty) = &sig.output {
        validate_type(ty)?;
    }

    Ok(())
}

fn validate_type(ty: &Type) -> syn::Result<()> {
    match ty {
        Type::Tuple(tuple) if tuple.elems.is_empty() => Ok(()),
        Type::Tuple(tuple) => Err(syn::Error::new(
            tuple.span(),
            "tuples are outside the poly-core Type Lattice (UniFFI requires named record fields); define a named struct instead",
        )),
        Type::Reference(reference) => Err(syn::Error::new(
            reference.span(),
            "borrowed references (`&T` / `&mut T`) are outside the poly-core Type Lattice; pass owned values (`String`, `Vec<u8>`, or a record)",
        )),
        Type::Slice(slice) => Err(syn::Error::new(
            slice.span(),
            "slices (`[T]`) are outside the poly-core Type Lattice; use `Vec<T>` instead",
        )),
        Type::Ptr(_) | Type::TraitObject(_) | Type::ImplTrait(_) => Err(syn::Error::new(
            ty.span(),
            "type is outside the poly-core Type Lattice — ports may only use plain owned data types",
        )),
        Type::Path(type_path) => {
            if type_path.qself.is_some() {
                return Err(syn::Error::new(
                    type_path.span(),
                    "qualified associated types are outside the poly-core Type Lattice",
                ));
            }
            let Some(segment) = type_path.path.segments.last() else {
                return Err(syn::Error::new(type_path.span(), "empty type path"));
            };
            let ident = segment.ident.to_string();

            // Explicitly banned types with actionable diagnostics.
            match ident.as_str() {
                "u64" | "i64" => {
                    return Err(syn::Error::new(
                        segment.span(),
                        format!(
                            "`{ident}` is banned by the poly-core Type Lattice: JS numbers are f64 and silently lose precision past 2^53 on JSON round-trip; use `i32`/`u32` or `String`"
                        ),
                    ));
                }
                "usize" | "isize" => {
                    return Err(syn::Error::new(
                        segment.span(),
                        format!(
                            "`{ident}` is banned by the poly-core Type Lattice: pointer-width integers differ between 32-bit WASM and 64-bit native targets; use `u32`/`i32`"
                        ),
                    ));
                }
                "HashSet" | "BTreeSet" => {
                    return Err(syn::Error::new(
                        segment.span(),
                        format!(
                            "`{ident}` is banned by the poly-core Type Lattice (no portable UDL/JSON set spelling); use `Vec<T>`"
                        ),
                    ));
                }
                "SystemTime" | "Duration" => {
                    return Err(syn::Error::new(
                        segment.span(),
                        format!(
                            "`{ident}` is banned by the poly-core Type Lattice (unsupported in wasm-bindgen/JSON); use an ISO-8601 `String` or `i32` duration"
                        ),
                    ));
                }
                "Arc" | "Rc" | "Mutex" | "RwLock" | "Box" => {
                    return Err(syn::Error::new(
                        segment.span(),
                        format!(
                            "`{ident}` is banned by the poly-core Type Lattice: handles and smart pointers break statelessness and subprocess lane equivalence"
                        ),
                    ));
                }
                _ => {}
            }

            // Validate allowed container generics.
            match ident.as_str() {
                "Option" | "Vec" => {
                    validate_unary_generic(&ident, &segment.arguments, segment.span())
                }
                "Result" => validate_result_generic(&segment.arguments, segment.span()),
                "HashMap" => validate_hashmap_generic(&segment.arguments, segment.span()),
                "bool" | "i8" | "i16" | "i32" | "u8" | "u16" | "u32" | "f32" | "f64" | "String" => {
                    if !matches!(segment.arguments, PathArguments::None) {
                        return Err(syn::Error::new(
                            segment.arguments.span(),
                            format!("primitive `{ident}` cannot take generic arguments"),
                        ));
                    }
                    Ok(())
                }
                _ => {
                    // Named user record / enum / error type (must not be generic).
                    if !matches!(segment.arguments, PathArguments::None) {
                        return Err(syn::Error::new(
                            segment.arguments.span(),
                            format!(
                                "generic user type `{ident}<...>` is outside the poly-core Type Lattice; use a concrete named record or enum"
                            ),
                        ));
                    }
                    Ok(())
                }
            }
        }
        other => Err(syn::Error::new(
            other.span(),
            "type is outside the poly-core Type Lattice",
        )),
    }
}

fn validate_unary_generic(
    name: &str,
    args: &PathArguments,
    span: proc_macro2::Span,
) -> syn::Result<()> {
    let PathArguments::AngleBracketed(ab) = args else {
        return Err(syn::Error::new(
            span,
            format!("`{name}` requires one type argument"),
        ));
    };
    if ab.args.len() != 1 {
        return Err(syn::Error::new(
            ab.span(),
            format!("`{name}` requires exactly one type argument"),
        ));
    }
    match ab.args.first().unwrap() {
        GenericArgument::Type(inner) => validate_type(inner),
        other => Err(syn::Error::new(
            other.span(),
            format!("`{name}` argument must be a type"),
        )),
    }
}

fn validate_result_generic(args: &PathArguments, span: proc_macro2::Span) -> syn::Result<()> {
    let PathArguments::AngleBracketed(ab) = args else {
        return Err(syn::Error::new(
            span,
            "`Result` requires `<T, E>` type arguments",
        ));
    };
    if ab.args.len() != 2 {
        return Err(syn::Error::new(
            ab.span(),
            "`Result` in a `#[port]` signature must specify both `T` and `E` (`Result<T, E>`)",
        ));
    }
    for arg in &ab.args {
        match arg {
            GenericArgument::Type(inner) => validate_type(inner)?,
            other => {
                return Err(syn::Error::new(
                    other.span(),
                    "`Result` arguments must be types",
                ));
            }
        }
    }
    Ok(())
}

fn validate_hashmap_generic(args: &PathArguments, span: proc_macro2::Span) -> syn::Result<()> {
    let PathArguments::AngleBracketed(ab) = args else {
        return Err(syn::Error::new(
            span,
            "`HashMap` requires `<String, V>` type arguments",
        ));
    };
    if ab.args.len() != 2 {
        return Err(syn::Error::new(
            ab.span(),
            "`HashMap` requires `<String, V>` type arguments",
        ));
    }
    let key = &ab.args[0];
    let val = &ab.args[1];
    match key {
        GenericArgument::Type(Type::Path(tp))
            if tp.qself.is_none()
                && tp.path.segments.last().is_some_and(|s| {
                    s.ident == "String" && matches!(s.arguments, PathArguments::None)
                }) => {}
        _ => {
            return Err(syn::Error::new(
                key.span(),
                "`HashMap` keys in the poly-core Type Lattice must be `String` (JSON object keys are strings)",
            ));
        }
    }
    match val {
        GenericArgument::Type(inner) => validate_type(inner),
        other => Err(syn::Error::new(
            other.span(),
            "`HashMap` value argument must be a type",
        )),
    }
}
