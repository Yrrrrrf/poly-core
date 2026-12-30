//! Compile-time checks for `#[port]` functions and `#[derive(Wire)]` types.
//!
//! The Type Lattice itself lives in `poly_contract::lattice`. This module only does what
//! needs `syn`: reject shapes that have no type-string form (references, tuples, ...),
//! lower each `syn::Type` to its canonical string, and ask the contract — so the macro
//! and `Manifest::validate` can never disagree. Errors point at the offending tokens.

use poly_contract::lattice::{LatticeType, banned_reason};
use syn::{FnArg, GenericArgument, ItemFn, PathArguments, ReturnType, Type, spanned::Spanned};

/// Port signature metadata for `(req: Input) -> Result<Output, Error>`.
pub(crate) struct PortMeta {
    pub input: String,
    pub output: String,
    pub error: String,
}

/// Strip the invisible `Group` (from `macro_rules!` `$t:ty`) and `Paren` wrappers.
fn peel(ty: &Type) -> &Type {
    match ty {
        Type::Group(group) => peel(&group.elem),
        Type::Paren(paren) => peel(&paren.elem),
        other => other,
    }
}

/// Lower a wire type to its canonical lattice string (`Vec<u8>`, `HashMap<String, i32>`,
/// `AddRequest`), validating it against the Type Lattice on the way.
///
/// Paths keep their last segment only (`std::string::String` → `String`): the manifest is
/// language-neutral and has no module paths.
pub(crate) fn lower(ty: &Type) -> syn::Result<String> {
    let ty = peel(ty);
    let ir = match ty {
        Type::Tuple(tuple) if tuple.elems.is_empty() => {
            return Err(syn::Error::new(
                tuple.span(),
                "unit `()` is not a valid `#[derive(Wire)]` record field",
            ));
        }
        Type::Tuple(tuple) => {
            return Err(syn::Error::new(
                tuple.span(),
                "tuples are outside the poly-core Type Lattice (UniFFI requires named record fields); define a named struct instead",
            ));
        }
        Type::Reference(reference) => {
            return Err(syn::Error::new(
                reference.span(),
                "borrowed references (`&T` / `&mut T`) are outside the poly-core Type Lattice; pass owned values (`String`, `Vec<u8>`, or a record)",
            ));
        }
        Type::Slice(slice) => {
            return Err(syn::Error::new(
                slice.span(),
                "slices (`[T]`) are outside the poly-core Type Lattice; use `Vec<T>` instead",
            ));
        }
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
            let name = segment.ident.to_string();
            if let Some(reason) = banned_reason(&name) {
                return Err(syn::Error::new(segment.ident.span(), reason));
            }
            match &segment.arguments {
                PathArguments::None => name,
                PathArguments::AngleBracketed(ab) => {
                    let mut args = Vec::with_capacity(ab.args.len());
                    for arg in &ab.args {
                        match arg {
                            GenericArgument::Type(inner) => args.push(lower(inner)?),
                            other => {
                                return Err(syn::Error::new(
                                    other.span(),
                                    format!("`{name}` arguments must be types"),
                                ));
                            }
                        }
                    }
                    format!("{name}<{}>", args.join(", "))
                }
                PathArguments::Parenthesized(args) => {
                    return Err(syn::Error::new(
                        args.span(),
                        "function-trait types are outside the poly-core Type Lattice",
                    ));
                }
            }
        }
        other => {
            return Err(syn::Error::new(
                other.span(),
                "type is outside the poly-core Type Lattice — ports may only use plain owned data types",
            ));
        }
    };
    LatticeType::parse(&ir).map_err(|reason| syn::Error::new(ty.span(), reason))?;
    Ok(ir)
}

/// Lower a type that must be a named record (port input/output/error), not a primitive
/// or container.
fn lower_named(ty: &Type, role: &str) -> syn::Result<String> {
    let ir = lower(ty)?;
    match LatticeType::parse(&ir) {
        Ok(LatticeType::Named(_)) => Ok(ir),
        _ => Err(syn::Error::new(
            peel(ty).span(),
            format!(
                "{role} must be a concrete named `#[derive(Wire)]` struct (not a primitive, container, or `()`)"
            ),
        )),
    }
}

/// Validate that a `#[port]` function obeys statelessness, the strict
/// `(req: Input) -> Result<Output, Error>` shape, and the Type Lattice.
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
                lower(&pat_ty.ty)?;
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
    let input = lower_named(arg_types[0], "port input")?;

    let ReturnType::Type(_, ret_ty) = &sig.output else {
        return Err(syn::Error::new(
            sig.span(),
            "`#[port]` functions must return `Result<Response, Error>`",
        ));
    };
    let Some((ok_ty, err_ty)) = extract_result_types(ret_ty) else {
        return Err(syn::Error::new(
            ret_ty.span(),
            "`#[port]` functions must return `Result<Response, Error>`",
        ));
    };

    Ok(PortMeta {
        input,
        output: lower_named(ok_ty, "port output")?,
        error: lower_named(err_ty, "port error")?,
    })
}

fn extract_result_types(ty: &Type) -> Option<(&Type, &Type)> {
    let Type::Path(tp) = peel(ty) else {
        return None;
    };
    let seg = tp.path.segments.last()?;
    if seg.ident != "Result" {
        return None;
    }
    let PathArguments::AngleBracketed(ab) = &seg.arguments else {
        return None;
    };
    match (ab.args.first(), ab.args.get(1), ab.args.len()) {
        (Some(GenericArgument::Type(ok)), Some(GenericArgument::Type(err)), 2) => Some((ok, err)),
        _ => None,
    }
}
