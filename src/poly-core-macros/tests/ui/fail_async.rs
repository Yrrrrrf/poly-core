use poly_core_macros::port;

#[port]
pub async fn bad_async(x: i32) -> i32 {
    x
}

fn main() {}
