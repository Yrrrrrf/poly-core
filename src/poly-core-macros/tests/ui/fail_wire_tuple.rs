use poly_core_macros::Wire;

#[derive(Wire)]
pub struct BadTupleWire(pub i32, pub String);

fn main() {}
