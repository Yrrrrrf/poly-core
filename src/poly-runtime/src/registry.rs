//! The port table a cargo crate builds with `ports!`.

use miette::{Diagnostic, Report};
use poly_contract::{Manifest, PortDef, SCHEMA_VERSION, TypeDef};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::error::{RuntimeError, wire_error};
use crate::wire::WireEnvelope;

/// Static metadata `#[port]` emits: `(name, doc, input, output, error)`.
pub type PortMeta = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

/// Static metadata `#[derive(Wire)]` emits: `(name, doc, [(field, type)])`.
pub type WireSpec = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

type Caller = Box<dyn Fn(&str) -> Result<Value, Report> + Send + Sync>;

/// One port: its manifest entry and a type-erased JSON caller.
pub struct PortEntry {
    def: PortDef,
    call: Caller,
}

impl PortEntry {
    /// Wrap a `#[port]` function. Input is decoded with `serde_json`, output encoded back;
    /// decoding failures become [`RuntimeError::InvalidInput`].
    pub fn new<F, Req, Resp, E>(meta: PortMeta, port: F) -> Self
    where
        F: Fn(Req) -> Result<Resp, E> + Send + Sync + 'static,
        Req: DeserializeOwned,
        Resp: Serialize,
        E: Diagnostic + Send + Sync + 'static,
    {
        let call = move |input: &str| -> Result<Value, Report> {
            let req: Req = serde_json::from_str(input).map_err(|err| {
                Report::new(RuntimeError::InvalidInput {
                    message: err.to_string(),
                })
            })?;
            let resp = port(req).map_err(Report::new)?;
            serde_json::to_value(resp).map_err(|err| {
                Report::new(RuntimeError::InvalidInput {
                    message: err.to_string(),
                })
            })
        };
        Self {
            def: PortDef::from_meta(meta),
            call: Box::new(call),
        }
    }

    pub fn def(&self) -> &PortDef {
        &self.def
    }
}

/// Every wire type and port a cargo crate serves.
pub struct Registry {
    package: String,
    version: String,
    types: Vec<TypeDef>,
    ports: Vec<PortEntry>,
}

impl Registry {
    pub fn new(package: &str, version: &str) -> Self {
        Self {
            package: package.to_owned(),
            version: version.to_owned(),
            types: Vec::new(),
            ports: Vec::new(),
        }
    }

    pub fn with_type(mut self, spec: WireSpec) -> Self {
        self.types.push(TypeDef::from_wire(spec));
        self
    }

    pub fn with_port(mut self, entry: PortEntry) -> Self {
        self.ports.push(entry);
        self
    }

    /// Port names, in registration order.
    pub fn port_names(&self) -> impl Iterator<Item = &str> {
        self.ports.iter().map(|entry| entry.def.name.as_str())
    }

    /// The manifest (`ports.json`) for this registry. `binary` is the executable that
    /// serves it, supplied by the binary itself so the library never names it.
    pub fn manifest(&self, binary: &str) -> Manifest {
        Manifest {
            schema_version: SCHEMA_VERSION,
            package: self.package.clone(),
            version: self.version.clone(),
            binary: binary.to_owned(),
            types: self.types.clone(),
            ports: self.ports.iter().map(|entry| entry.def.clone()).collect(),
        }
    }

    /// Run `port` on a JSON payload. The error keeps its full diagnostic.
    pub fn call(&self, port: &str, input_json: &str) -> Result<Value, Report> {
        let entry = self
            .ports
            .iter()
            .find(|entry| entry.def.name == port)
            .ok_or_else(|| {
                Report::new(RuntimeError::UnknownPort {
                    name: port.to_owned(),
                })
            })?;
        (entry.call)(input_json)
    }

    /// Run `port` and wrap the answer in the canonical [`WireEnvelope`].
    pub fn call_envelope(&self, port: &str, input_json: &str) -> WireEnvelope<Value> {
        match self.call(port, input_json) {
            Ok(value) => WireEnvelope::Ok { value },
            Err(report) => WireEnvelope::Err {
                error: wire_error(&*report),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use miette::Diagnostic;
    use pretty_assertions::assert_eq;
    use serde::{Deserialize, Serialize};
    use thiserror::Error;

    use super::*;
    use crate::wire::WireError;

    #[derive(Deserialize)]
    struct Req {
        n: i32,
    }

    #[derive(Serialize)]
    struct Resp {
        n: i32,
    }

    #[derive(Debug, Error, Diagnostic)]
    #[error("negative: {0}")]
    #[diagnostic(code(test::negative))]
    struct Negative(i32);

    fn double(req: Req) -> Result<Resp, Negative> {
        if req.n < 0 {
            return Err(Negative(req.n));
        }
        Ok(Resp { n: req.n * 2 })
    }

    fn registry() -> Registry {
        Registry::new("test", "0.0.0")
            .with_type(("Req", "", &[("n", "i32")]))
            .with_type(("Resp", "", &[("n", "i32")]))
            .with_port(PortEntry::new(
                ("double", "Doubles.", "Req", "Resp", "Negative"),
                double,
            ))
    }

    fn err(code: &str, message: &str) -> WireEnvelope<Value> {
        WireEnvelope::Err {
            error: WireError {
                code: code.to_owned(),
                message: message.to_owned(),
            },
        }
    }

    #[test]
    fn dispatches_ok_and_port_errors() {
        let reg = registry();
        assert_eq!(
            reg.call_envelope("double", r#"{"n":21}"#),
            WireEnvelope::Ok {
                value: serde_json::json!({"n": 42})
            }
        );
        assert_eq!(
            reg.call_envelope("double", r#"{"n":-1}"#),
            err("test::negative", "negative: -1")
        );
    }

    #[test]
    fn reports_protocol_errors_with_stable_codes() {
        let reg = registry();
        assert_eq!(
            reg.call_envelope("nope", "{}"),
            err("poly_core::port::unknown", "unknown port `nope`")
        );
        let WireEnvelope::Err { error } = reg.call_envelope("double", "{") else {
            panic!("malformed JSON must fail");
        };
        assert_eq!(error.code, "poly_core::contract::invalid_input");
    }

    #[test]
    fn exports_a_valid_manifest() {
        let manifest = registry().manifest("bin");
        manifest.validate().unwrap();
        assert_eq!(manifest.binary, "bin");
        assert_eq!(manifest.ports[0].name, "double");
        assert_eq!(registry().port_names().collect::<Vec<_>>(), ["double"]);
    }
}
