use std::collections::HashMap;

use poly_core_macros::port;

pub struct Req {
    pub x: i32,
}

pub struct Resp {
    pub y: i32,
}

pub struct Err;

#[port]
pub fn valid_port(
    _req: Req,
    _tags: Vec<String>,
    _meta: HashMap<String, Option<i32>>,
) -> Result<Resp, Err> {
    Ok(Resp { y: 0 })
}

fn main() {}
