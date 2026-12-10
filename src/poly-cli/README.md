# poly-cli

CLI binaries for [poly-core](https://github.com/Yrrrrrf/poly-core):

- **`polyc`** — the universal subprocess runtime ("the floor"). The *only* crate in the workspace that enables `miette/fancy`. Zero domain decisions; dispatches directly to `polyglot-core`.
- **`poly`** — workspace developer tool (`poly ir [--check]`, `poly gen [--check]`). Never shipped to end users.
