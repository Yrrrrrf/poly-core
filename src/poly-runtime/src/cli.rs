//! The command line every cargo crate's executable serves.
//!
//! * Standalone: `fn main() -> ExitCode { poly_core::runtime::cli::run(&registry(), env!("CARGO_BIN_NAME")) }`
//! * Embedded: add [`PolyCommand`] to an existing clap CLI (`#[command(flatten)]` or as a
//!   subcommand) and hand it to [`execute`].
//!
//! Output contract (what every exe-lane shim relies on): with `--json`, stdout carries
//! exactly one BOM-free JSON [`WireEnvelope`] line, even when reading input fails, and the
//! exit code is 0 only for `ok`.

use std::io::{self, Read, Write};
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use crate::error::RuntimeError;
use crate::registry::Registry;
use crate::wire::WireEnvelope;

#[derive(Debug, Parser)]
#[command(version, about = "Serves this crate's ports to every poly-core target")]
struct Cli {
    #[command(subcommand)]
    command: PolyCommand,
}

/// The poly-core protocol commands.
#[derive(Debug, Clone, Subcommand)]
pub enum PolyCommand {
    /// Call a stateless port with a JSON payload.
    Call {
        /// Port name (e.g. `add`).
        port: String,

        /// Inline JSON payload; if omitted, reads from stdin.
        #[arg(long, value_name = "JSON")]
        input: Option<String>,

        /// Emit the canonical JSON wire envelope on stdout.
        #[arg(long)]
        json: bool,
    },

    /// Print the manifest (`ports.json`) this executable serves.
    Ir,
}

/// Parse the process arguments and run them: a whole `main`.
pub fn run(registry: &Registry, binary: &str) -> ExitCode {
    let cli = Cli::parse();
    execute(registry, binary, cli.command)
}

/// Run one protocol command against `registry`.
pub fn execute(registry: &Registry, binary: &str, command: PolyCommand) -> ExitCode {
    match command {
        PolyCommand::Call { port, input, json } => call(registry, &port, input, json),
        PolyCommand::Ir => ir(registry, binary),
    }
}

fn read_payload(inline: Option<String>) -> io::Result<String> {
    match inline {
        Some(s) => Ok(s),
        None => {
            let mut buf = String::new();
            io::stdin().read_to_string(&mut buf)?;
            Ok(buf)
        }
    }
}

fn print_json<T: serde::Serialize>(value: &T, pretty: bool) -> bool {
    let rendered = if pretty {
        serde_json::to_string_pretty(value)
    } else {
        serde_json::to_string(value)
    };
    match rendered {
        Ok(text) => {
            let mut stdout = io::stdout().lock();
            writeln!(stdout, "{text}").is_ok() && stdout.flush().is_ok()
        }
        Err(err) => {
            eprintln!("failed to serialize output: {err}");
            false
        }
    }
}

fn exit(ok: bool) -> ExitCode {
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn call(registry: &Registry, port: &str, input: Option<String>, json: bool) -> ExitCode {
    let payload = match read_payload(input) {
        Ok(payload) => payload,
        Err(err) => {
            let err = RuntimeError::InvalidInput {
                message: format!("failed to read input: {err}"),
            };
            if json {
                let envelope: WireEnvelope<serde_json::Value> = WireEnvelope::Err {
                    error: err.to_wire(),
                };
                print_json(&envelope, false);
            } else {
                eprintln!("{err}");
            }
            return ExitCode::FAILURE;
        }
    };

    if json {
        let envelope = registry.call_envelope(port, &payload);
        let ok = envelope.is_ok();
        return exit(print_json(&envelope, false) && ok);
    }

    match registry.call(port, &payload) {
        Ok(value) => exit(print_json(&value, true)),
        Err(report) => {
            eprintln!("{report:?}");
            ExitCode::FAILURE
        }
    }
}

fn ir(registry: &Registry, binary: &str) -> ExitCode {
    let manifest = registry.manifest(binary);
    if let Err(err) = manifest.validate() {
        eprintln!("invalid manifest: {err}");
        return ExitCode::FAILURE;
    }
    exit(print_json(&manifest, true))
}
