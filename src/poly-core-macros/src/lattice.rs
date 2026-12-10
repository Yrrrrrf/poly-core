//! Compile-time Type Lattice validator for `#[port]` functions and `#[derive(Wire)]` types.
//!
//! Enforces Law 2 (stateless functions) and Law 3 (the Type Lattice:
//! the intersection of UniFFI, PyO3, wasm-bindgen, and JSON).

use quote::ToTokens;
use syn::{FnArg, GenericArgument, ItemFn, PathArguments, ReturnType, Type, spanned::Spanned};

/// Context in which a type is being validated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TypeContext {
    /// Field inside a `#[derive(Wire)]` record (no `Result`, no `()`).
    Field,
    /// Top-level `#[port]` argument or return type.
    PortSignature,
}

/// Extracted port signature metadata for `(req: Input) -> Result<Output, Error>` ports.
pub(crate) struct PortMeta {
    pub input: String,
    pub output: String,
    pub error: String,
}

/// Validate that a `#[port]` function obeys statelessness, strict `(req: Input) -> Result<Output, Error>`
/// shape, and the Type Lattice.
pub fn validate_port_fn(func: &ItemFn) -> syn::Result<PortMeta> {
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

    let mut arg_types = Vec::new();
    for arg in &sig.inputs {
        match arg {
            FnArg::Receiver(receiver) => {
                return Err(syn::Error::new(
                    receiver.span(),
                    "`#[port]` functions must be stateless (no `self`, `&self`, or `&mut self`)",
                ));
            }
            FnArg::Typed(pat_ty) => {
                validate_type(&pat_ty.ty, TypeContext::Field)?;
                arg_types.push(&*pat_ty.ty);
            }
        }
    }

    if arg_types.len() != 1 {
        return Err(syn::Error::new(
            sig.inputs.span(),
            "`#[port]` functions must take exactly one owned request parameter (`fn name(req: Request) -> Result<Response, Error>`)",
        ));
    }
    ensure_named_record(arg_types[0], "port input")?;

    let ReturnType::Type(_, ret_ty) = &sig.output else {
        return Err(syn::Error::new(
            sig.span(),
            "`#[port]` functions must return `Result<Response, Error>`",
        ));
    };

    validate_type(ret_ty, TypeContext::PortSignature)?;
    let Some((ok_ty, err_ty)) = extract_result_types(ret_ty) else {
        return Err(syn::Error::new(
            ret_ty.span(),
            "`#[port]` functions must return `Result<Response, Error>`",
        ));
    };
    ensure_named_record(ok_ty, "port output")?;
    ensure_named_record(err_ty, "port error")?;

    Ok(PortMeta {
        input: type_to_ir_string(arg_types[0]),
        output: type_to_ir_string(ok_ty),
        error: type_to_ir_string(err_ty),
    })
}

fn ensure_named_record(ty: &Type, role: &str) -> syn::Result<()> {
    if let Type::Path(tp) = ty
        && tp.qself.is_none()
        && let Some(seg) = tp.path.segments.last()
        && matches!(seg.arguments, PathArguments::None)
    {
        let ident = seg.ident.to_string();
        let is_primitive = matches!(
            ident.as_str(),
            "bool" | "i8" | "i16" | "i32" | "u8" | "u16" | "u32" | "f32" | "f64" | "String"
        );
        if !is_primitive {
            return Ok(());
        }
    }
    Err(syn::Error::new(
        ty.span(),
        format!(
            "{role} must be a concrete named `#[derive(Wire)]` struct (not a primitive, container, or `()`)"
        ),
    ))
}

fn extract_result_types(ty: &Type) -> Option<(&Type, &Type)> {
    let Type::Path(tp) = ty else {
        return None;
    };
    let seg = tp.path.segments.last()?;
    if seg.ident != "Result" {
        return None;
    }
    let PathArguments::AngleBracketed(ab) = &seg.arguments else {
        return None;
    };
    if ab.args.len() != 2 {
        return None;
    }
    let GenericArgument::Type(ok_ty) = &ab.args[0] else {
        return None;
    };
    let GenericArgument::Type(err_ty) = &ab.args[1] else {
        return None;
    };
    Some((ok_ty, err_ty))
}

/// Normalize a lattice `syn::Type` into a canonical IR string (e.g. `Vec<u8>`, `i32`, `AddRequest`).
pub(crate) fn type_to_ir_string(ty: &Type) -> String {
    if let Type::Path(tp) = ty
        && tp.qself.is_none()
        && let Some(seg) = tp.path.segments.last()
    {
        return match &seg.arguments {
            PathArguments::None => seg.ident.to_string(),
            PathArguments::AngleBracketed(ab) => {
                let args: Vec<String> = ab
                    .args
                    .iter()
                    .map(|arg| match arg {
                        GenericArgument::Type(inner) => type_to_ir_string(inner),
                        other => other.to_token_stream().to_string(),
                    })
                    .collect();
                format!("{}<{}>", seg.ident, args.join(", "))
            }
            other => format!("{}{}", seg.ident, other.to_token_stream()),
        };
    }

    ty.to_token_stream()
        .to_string()
        .replace(" :: ", "::")
        .replace(" < ", "<")
        .replace(" >", ">")
        .replace(" , ", ", ")
}

pub(crate) fn validate_type(ty: &Type, ctx: TypeContext) -> syn::Result<()> {
    match ty {
        Type::Tuple(tuple) if tuple.elems.is_empty() => {
            if ctx == TypeContext::Field {
                return Err(syn::Error::new(
                    tuple.span(),
                    "unit `()` is not a valid `#[derive(Wire)]` record field",
                ));
            }
            Ok(())
        }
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
                "u64" | "i64" | "u128" | "i128" => {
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
                "char" => {
                    return Err(syn::Error::new(
                        segment.span(),
                        "`char` is banned by the poly-core Type Lattice (UTF-8 vs UTF-16 divergence across JS/C#/Kotlin); use `String`",
                    ));
                }
                "PathBuf" | "OsString" => {
                    return Err(syn::Error::new(
                        segment.span(),
                        format!(
                            "`{ident}` is banned by the poly-core Type Lattice (OS-specific non-UTF-8 paths cannot cross JSON/WASM); use `String`"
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
                "BTreeMap" => {
                    return Err(syn::Error::new(
                        segment.span(),
                        "`BTreeMap` is banned by the poly-core Type Lattice; use `HashMap<String, V>`",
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
                "Result" => {
                    if ctx == TypeContext::Field {
                        return Err(syn::Error::new(
                            segment.span(),
                            "`Result<T, E>` is only allowed as a `#[port]` return type, not inside a `#[derive(Wire)]` record field",
                        ));
                    }
                    validate_result_generic(&segment.arguments, segment.span())
                }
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
        GenericArgument::Type(inner) => {
            if name == "Option"
                && let Type::Path(tp) = inner
                && tp.path.segments.last().is_some_and(|s| s.ident == "Option")
            {
                return Err(syn::Error::new(
                    inner.span(),
                    "nested `Option<Option<T>>` is banned by the poly-core Type Lattice (collapses to `null` in JSON and fails Kotlin/C# compilation)",
                ));
            }
            validate_type(inner, TypeContext::Field)
        }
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
            GenericArgument::Type(inner) => validate_type(inner, TypeContext::Field)?,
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
        GenericArgument::Type(inner) => validate_type(inner, TypeContext::Field),
        other => Err(syn::Error::new(
            other.span(),
            "`HashMap` value argument must be a type",
        )),
    }
}
