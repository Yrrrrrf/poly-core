# poly-core-macros

Proc-macros for [poly-core](https://github.com/Yrrrrrf/poly-core), kept separate from domain logic on purpose.

## Macros

* `#[port]` — marks a function as a stateless port (`fn name(req: Request) -> Result<Response, Error>`), enforces Law 2 & Law 3 (the Type Lattice) at compile time, and emits static `__POLY_PORT_<NAME>` IR metadata.
* `#[derive(Wire)]` — validates named record fields against the Type Lattice and emits `const fn wire_spec()` for automatic `ports.json` export.
