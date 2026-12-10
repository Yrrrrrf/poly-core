use std::sync::Arc;

use poly_core_macros::port;

#[port]
pub fn bad_arc(x: Arc<String>) -> i32 {
    x.len() as i32
}

fn main() {}
