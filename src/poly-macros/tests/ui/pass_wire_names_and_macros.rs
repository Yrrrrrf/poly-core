//! Raw identifiers carry their wire name, `macro_rules!` types (invisible groups) and
//! full paths lower to the canonical lattice string, and `deny_unknown_fields` is fine.
use poly_macros::Wire;
use serde::Serialize;

macro_rules! record {
    ($name:ident, $field:ident: $ty:ty) => {
        #[derive(Serialize, Wire)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            pub $field: $ty,
            pub r#type: std::string::String,
        }
    };
}

#[allow(unused_parens)] // the parentheses are the point: `Type::Paren` must lower too
mod generated {
    use super::*;
    record!(Generated, values: Vec<(u8)>);
}

fn main() {
    // serde writes `r#type` as `type`; the manifest must say the same.
    let (name, _, fields) = generated::Generated::wire_spec();
    assert_eq!(name, "Generated");
    assert_eq!(fields, &[("values", "Vec<u8>"), ("type", "String")]);
}
