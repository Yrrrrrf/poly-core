use std::collections::HashMap;

use poly_core_macros::{Wire, port};

#[derive(Wire)]
pub struct Req {
    pub x: i32,
    pub tags: Vec<String>,
    pub meta: HashMap<String, Option<i32>>,
    pub raw: Vec<u8>,
}

#[derive(Wire)]
pub struct Resp {
    pub y: i32,
}

pub struct Err;

#[port]
pub fn valid_port(_req: Req) -> Result<Resp, Err> {
    Ok(Resp { y: 0 })
}

fn main() {}
