//! `polyc` — this crate's executable: the one every exe-lane target spawns.
//!
//! Zero decisions here: the protocol (`call`, `ir`) comes from `poly-runtime`, the
//! ports from `registry()`.

use std::process::ExitCode;

fn main() -> ExitCode {
    poly_core::runtime::cli::run(&poly_example_calc::registry(), env!("CARGO_BIN_NAME"))
}
