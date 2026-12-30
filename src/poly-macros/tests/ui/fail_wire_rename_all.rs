use poly_macros::Wire;
use serde::Serialize;

#[derive(Serialize, Wire)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Renamed {
    pub my_field: i32,
}

fn main() {}
