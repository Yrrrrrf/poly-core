use poly_core_macros::Wire;

#[derive(Wire)]
pub struct BadWireI128 {
    pub big: i128,
}

fn main() {}
