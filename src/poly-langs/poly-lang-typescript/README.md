# poly-lang-typescript

The TypeScript target of [poly-core](https://github.com/Yrrrrrf/poly-core): implements `poly_contract::Target` for the exe lane.

Node / Bun shim (`spawnSync`), `test/vectors.test.ts` (runs with `bun`, or `node` ≥ 22.18).

Hand-written support files live in `templates/` and are emitted verbatim, so everything under `dist/` is generated and checked by `poly gen --check`.
