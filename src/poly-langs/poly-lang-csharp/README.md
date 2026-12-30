# poly-lang-csharp

The C# (.NET) target of [poly-core](https://github.com/Yrrrrrf/poly-core): implements `poly_contract::Target` for the exe lane.

NativeAOT-safe shim (`JsonSerializerContext`), `PolyCore` + `PolyCore.Tests` projects, `dotnet run` harness with a dispatcher generated from the manifest.

Hand-written support files live in `templates/` and are emitted verbatim, so everything under `dist/` is generated and checked by `poly gen --check`.
