use std::collections::HashMap;

use poly_macros::Wire;

#[derive(Wire)]
pub struct BadKey {
    pub scores: HashMap<i32, String>,
}

fn main() {}
