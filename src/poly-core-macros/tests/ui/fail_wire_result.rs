use poly_core_macros::Wire;

#[derive(Wire)]
pub struct BadWireResult {
    pub inner: Result<i32, String>,
}

fn main() {}
