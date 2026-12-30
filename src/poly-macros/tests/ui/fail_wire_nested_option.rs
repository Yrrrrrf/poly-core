use poly_macros::Wire;

#[derive(Wire)]
pub struct Nested {
    pub maybe: Option<Option<i32>>,
}

fn main() {}
