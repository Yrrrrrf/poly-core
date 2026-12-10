//! `polyc` — the universal subprocess runtime ("the floor").
//!
//! This is the *only* crate in the workspace that enables `miette/fancy`.
//! It contains zero domain decisions: read input, hand it to `polyglot_core`,
//! and render the answer back.

use std::io::{self, Read};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use miette::Report;
use polyglot_core::{WireEnvelope, dispatch_envelope, dispatch_json};

#[derive(Debug, Parser)]
#[command(
    name = "polyc",
    version,
    about = "poly-core universal subprocess runtime"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Call a stateless `polyglot-core` port with a JSON payload.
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

fn main() -> ExitCode {
    let cli = Cli::parse();

    match cli.command {
        Command::Call { port, input, json } => {
            let payload = match read_payload(input) {
                Ok(p) => p,
                Err(err) => {
                    if json {
                        let env: WireEnvelope<serde_json::Value> = WireEnvelope::Err {
                            error: polyglot_core::CoreError::InvalidInput {
                                message: format!("failed to read input: {err}"),
                            }
                            .to_wire(),
                        };
                        println!(
                            "{}",
                            serde_json::to_string(&env).expect("envelope serializes to JSON")
                        );
                    } else {
                        eprintln!("failed to read input: {err}");
                    }
                    return ExitCode::FAILURE;
                }
            };

            if json {
                let envelope = dispatch_envelope(&port, &payload);
                let is_ok = matches!(envelope, WireEnvelope::Ok { .. });
                println!(
                    "{}",
                    serde_json::to_string(&envelope).expect("envelope serializes to JSON")
                );
                return if is_ok {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                };
            }

            match dispatch_json(&port, &payload) {
                Ok(value) => {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&value).expect("value serializes to JSON")
                    );
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("{:?}", Report::new(err));
                    ExitCode::FAILURE
                }
            }
        }
    }
}
