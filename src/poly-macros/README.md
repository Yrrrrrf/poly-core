# poly-macros

Proc-macros for [poly-core](https://github.com/Yrrrrrf/poly-core), kept separate from domain logic on purpose. Cargo crates use them through the `poly-core` facade.

## Macros

* `#[port]` — marks a function as a stateless port (`fn name(req: Request) -> Result<Response, Error>`), enforces Law 2 & Law 3 (the Type Lattice) at compile time, and emits static `__POLY_PORT_<NAME>` metadata.
* `#[derive(Wire)]` — validates named record fields against the Type Lattice and emits `const fn wire_spec()`.
* `ports! { types: [...], ports: [...] }` — the one registration table. Expands to `pub fn registry()`, which the executable's `call` / `ir` commands and every in-process face read.
