use poly_macros::Wire;
use serde::Serialize;

#[derive(Serialize, Wire)]
pub struct Skipped {
    pub kept: i32,
    #[serde(skip)]
    pub hidden: i32,
}

fn main() {}
