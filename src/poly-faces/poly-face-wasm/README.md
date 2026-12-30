# poly-face-wasm

The in-process WASM face of [poly-core](https://github.com/Yrrrrrf/poly-core): generates `wasm-bindgen` glue **inside the cargo crate** (`Lane::InProcess`).

```toml
# poly.toml
[target.wasm]
out = "examples/calc/src/face"   # required
crate = "crate"                  # path to the crate root from the face module (default)
```

The glue calls the crate's `registry()` (`call_port_json`) and each typed port, using `serde_wasm_bindgen::Serializer::json_compatible()` so `HashMap` becomes a plain object and `None` becomes `null`, matching the exe lane value for value.
