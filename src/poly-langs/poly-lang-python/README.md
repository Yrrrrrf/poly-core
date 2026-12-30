# poly-lang-python

The Python target of [poly-core](https://github.com/Yrrrrrf/poly-core): implements `poly_contract::Target` for the exe lane.

Dataclass shim with recursive `_from_wire`, `tests/test_vectors.py` generated from the manifest (runs with `python3`, `python`, or `uv run`).

Hand-written support files live in `templates/` and are emitted verbatim, so everything under `dist/` is generated and checked by `poly gen --check`.
