use poly_core_macros::port;

#[port]
pub fn bad_u64(left: u64, right: u64) -> u64 {
    left + right
}

fn main() {}
