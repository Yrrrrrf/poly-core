# poly-lang-go

The Go target of [poly-core](https://github.com/Yrrrrrf/poly-core): implements `poly_contract::Target` for the exe lane.

`ByteArray` JSON arrays, `//go:embed` + content-addressed cache extraction, `go test` harness and a dispatcher generated from the manifest.

Hand-written support files live in `templates/` and are emitted verbatim, so everything under `dist/` is generated and checked by `poly gen --check`.
