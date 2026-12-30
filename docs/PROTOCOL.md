# poly-core Protocol v1 — DRAFT

> **Status:** draft for review. Nothing here is implemented yet. Each decision gives its
> reasons and the alternatives it rejects, so the review can argue with the reasons
> instead of the conclusion. Open questions are collected in §13.

The key words MUST, MUST NOT, SHOULD, SHOULD NOT and MAY are used as in RFC 2119.

---

## 0. Why this document exists

Today the protocol lives only in code: the `call <port> --json` subcommand in
`poly-runtime`, the envelope in `wire.rs`, and five emitters that each re-implement the
calling side from memory. Nobody could rebuild poly-core from a description of it.

The aim is that this document, the conformance suite (§11) and the manifest schema are
**the product**. Generators, runtimes and CLIs are implementations of them and may be
rewritten. If every line of poly-core were deleted, this file plus `conformance/` should
be enough to build a compatible implementation in any language.

### 0.1 Principles

1. **Small.** Every feature must justify itself against a real consumer. Room for growth
   comes from versioning (§5), not from speculative features.
2. **One process model.** A one-shot call and a long-running service are the same thing
   with different lifetimes (§3).
3. **Explicit evolution.** Versions and features are negotiated, and contract changes are
   classified as compatible or breaking by a tool, not by memory (§9).
4. **Generate data, not logic.** The logic of the calling side (spawning, framing,
   timeouts, errors) is written once per language as reviewed, tested code. Generators
   only emit declarations: types, port wrappers, constants (§10).
5. **The conformance suite is the definition of "supported".** A language is supported
   when it passes the suite, not when its generator compiles (§11).
6. **Consumers validate the design; they do not define it.** Axion is the first real
   service (§12). If the design only fits axion, it is wrong. If axion cannot be
   expressed, it is also wrong.

### 0.2 Terms

| Term | Meaning |
| --- | --- |
| **cargo crate** | The Rust crate holding the logic, built on `poly-core`. |
| **executable** | The cargo crate's binary (`polyc` in the example). The *child*. |
| **host** | The program in another language that starts the executable. The *parent*. |
| **shim** | The code a host uses: a handwritten runtime per language plus generated declarations. |
| **contract** | What the executable offers: types, ports, services, commands, constants. Serialized as the manifest (`ports.json`). |
| **session** | One running child process and the message stream over its stdio. |
| **port** | A stateless function: one request record in, one response record or error out. |
| **service** | Something the child starts and keeps running (a server) until the session ends. |
| **command** | A foreground program run with the terminal attached, outside the message protocol. |

---

## 1. Layers

```
 ┌──────────────────────────────────────────────────────────────┐
 │ Contract      types · ports · services · commands · constants │  §6–§8
 ├──────────────────────────────────────────────────────────────┤
 │ Messages      hello · call · start · shutdown · results        │  §4
 ├──────────────────────────────────────────────────────────────┤
 │ Session       spawn · handshake · lifetime · exit              │  §3, §5
 ├──────────────────────────────────────────────────────────────┤
 │ Framing       UTF-8 NDJSON on stdin/stdout; stderr is free     │  §2
 └──────────────────────────────────────────────────────────────┘
```

Each layer may change independently: new message types are features (§5); new contract
items are compatible changes (§9); framing is fixed for the life of v1.

---

## 2. Framing

- The host writes messages to the child's **stdin**; the child writes messages to its
  **stdout**. Each message is one JSON object, UTF-8, terminated by `\n` (NDJSON).
- A message MUST NOT contain a raw newline. (JSON escapes newlines in strings, so any
  conforming serializer already guarantees this when it does not pretty-print.)
- **stdout carries protocol messages only.** The child MUST NOT write anything else to
  stdout during a session. Logs, progress and human reports go to **stderr**, which the
  host forwards or captures but never parses.
- A host MUST drain stderr concurrently (otherwise a chatty child blocks on a full pipe).
- A line that is not a JSON object is a protocol error (`poly::malformed_output`, §7.3).
- Maximum message size: a host MUST accept messages of at least 64 MiB.

**Why NDJSON.** Every language has a line reader and a JSON parser; it is debuggable with
`cat`, `jq` and a shell; it needs no length bookkeeping.
*Rejected:* LSP-style `Content-Length` headers (more machinery for no gain while messages
are JSON); a binary format such as CBOR or protobuf (harder to debug, and it needs a
library in every language; can be added later as a negotiated feature if size or speed ever
matters).

**Why stdout is exclusive.** Mixing report text into stdout forces every host to guess
which lines are protocol (axion does this today, §12). With one rule (stdout = protocol,
stderr = humans) the guessing disappears.

---

## 3. Session model

One model covers every use:

```
host                                   child (executable)
 │ spawn  <binary> session              │
 │──── hello ─────────────────────────▶│
 │◀─────────────────────────── hello ───│   handshake (§5)
 │──── call / start / … ──────────────▶│
 │◀──────────────────── result / … ─────│
 │   …                                  │
 │──── shutdown  (or close stdin) ────▶│
 │◀──────────────────────────── bye ────│
 │                              exit 0  │
```

| Use | Shape |
| --- | --- |
| One-shot call | spawn → hello → call → result → close stdin → exit. |
| Many calls | One session, many `call`s; saves a process start per call. |
| Service | spawn → hello → `start` → `ready` → … the service runs … → shutdown → exit. |

- The child is started as `<binary> session`. No other arguments are part of the protocol.
  Everything else (configuration, secrets) travels as messages.
- **Closing stdin means shutdown.** When the child reads EOF on stdin it MUST behave as if
  it received `shutdown` (§4.5). This guarantees the child dies with its host even when the
  host crashes, on every OS, without signals.
- The host MAY pipeline: send `hello` and then requests without waiting for the child's
  `hello`. The child processes messages in order.

**Why one model.** A separate "service lane" would mean two process models, two
supervisors per language and two test suites that drift. Here, a service is just a session
that is told to start something.
*Rejected:* a one-shot `call <port> --json` per call as the primary form (it stays as a
compatibility profile, §12.2); signals for shutdown (not portable to Windows, and they
cannot carry a reason).

---

## 4. Messages

Every message is an object with a `type` string. Requests sent by the host carry an `id`
chosen by the host: an integer in `0..=2^31-1`, unique among requests still pending in the
session. Replies carry the same `id`.

Receivers MUST ignore fields they do not know (§9.1). A child that receives an unknown
`type` with an `id` MUST reply with `poly::unsupported`; one without an `id` is ignored.

### 4.1 `hello` (both directions)

Host → child:

```json
{"type":"hello","protocol":{"min":1,"max":1},"features":["services"],"contract":"sha256:…"}
```

Child → host:

```json
{"type":"hello","protocol":1,"features":["services"],
 "package":"poly-example-calc","version":"0.0.2","binary":"polyc","contract":"sha256:…"}
```

See §5 for the rules.

### 4.2 `call` → `result`

```json
{"type":"call","id":1,"port":"add","input":{"left":2,"right":2}}
{"type":"result","id":1,"status":"ok","value":{"sum":4}}
{"type":"result","id":2,"status":"err","error":{"code":"poly_core::math::overflow","message":"…"}}
```

The `status` / `value` / `error` part is exactly the existing `WireEnvelope`, so every
current test vector keeps its meaning.

### 4.3 `start` → `ready` | `result` (err)

```json
{"type":"start","id":3,"service":"serve","config":{ … }}
{"type":"ready","id":3,"value":{"url":"http://127.0.0.1:41733"}}
{"type":"result","id":3,"status":"err","error":{"code":"axion::address_in_use","message":"…"}}
```

- `config` is a record declared in the contract (§8.2); `ready.value` is the service's
  declared ready record. The protocol knows no URLs, drivers or ports: those are fields of
  the consumer's records.
- Secrets (database URLs, tokens) travel inside `config` over the pipe, never in argv
  (visible in `ps`) and never in temporary files (left behind on crashes).
- Startup timeout is enforced by the host (§8.2). On timeout the host kills the child and
  reports `poly::timeout`.

### 4.4 `stopped` (child → host, unsolicited)

```json
{"type":"stopped","service":"serve","error":{"code":"…","message":"…"}}
```

Sent when a started service ends on its own (crash, fatal error). `error` is absent for a
clean stop. After `stopped` the session stays usable for calls.

### 4.5 `shutdown` → `bye`

```json
{"type":"shutdown","id":9}
{"type":"bye","id":9}
```

The child stops every running service, replies `bye`, and exits with code 0. The host
waits up to the shutdown timeout (§8.2), then kills the child. After EOF on stdin the
child does the same but sends no `bye` (nobody would read it).

### 4.6 Message summary

| Type | Direction | Has `id` | Feature |
| --- | --- | --- | --- |
| `hello` | both | no | core |
| `call` | host → child | yes | core |
| `result` | child → host | yes | core |
| `shutdown` | host → child | yes | core |
| `bye` | child → host | yes | core |
| `start` | host → child | yes | `services` |
| `ready` | child → host | yes | `services` |
| `stopped` | child → host | no | `services` |

---

## 5. Handshake, versions and features

- `protocol` is a single integer that changes only for **incompatible** changes to framing
  or core messages. The host offers a range; the child picks the highest version it speaks
  inside that range, or replies with `poly::protocol_mismatch` and exits.
- `features` are strings naming optional capabilities. The session uses the
  **intersection** of both lists. A side MUST NOT send a message belonging to a feature the
  other side did not list.
- New capabilities arrive as features, not as protocol versions. Examples that are
  deliberately *not* in v1: `concurrent` (out-of-order results), `cancel`, `stream`,
  `progress`, `binary-frames`.
- `contract` is the SHA-256 of the canonical manifest (§8.4). A mismatch is **not** fatal:
  the host logs it and continues, because compatible changes (§9) are allowed between
  shim and executable. A call to a port the executable lacks fails with
  `poly::unknown_port`. Hosts MAY offer a strict mode that fails on mismatch.

**Why negotiate.** A shim generated in 2027 will meet an executable built in 2031, and the
other way round. Negotiation lets both sides find what they share instead of failing or,
worse, misreading each other. *Rejected:* a bare `protocol_version` field checked for
equality (what axion does now): it allows no overlap between versions.

---

## 6. Ports

Unchanged in spirit from poly-core v0.0.2 (Law 2):

- One request record in, one response record or one error out.
- Stateless: no `self`, no globals, no I/O required by the contract.
- Synchronous from the caller's point of view. In v1 the child handles messages in order,
  one at a time; a slow call delays the next. `concurrent` is a future feature.

---

## 7. Errors

### 7.1 Shape

```json
{"code":"poly_core::math::overflow","message":"integer overflow adding 2147483647 and 1"}
```

- `code`: stable, namespaced with `::`, lowercase. Callers branch on it. Changing a code is
  a breaking change (§9).
- `message`: for humans. Callers MUST NOT parse it.
- Future optional fields (`help`, `labels` with spans) are allowed by §9.1 and will be
  ignored by older hosts.

### 7.2 Namespaces

| Prefix | Owner |
| --- | --- |
| `poly::` | This protocol. Reserved. |
| anything else | The cargo crate (its `#[diagnostic(code(...))]`). |

### 7.3 Protocol codes

| Code | Raised by | Meaning |
| --- | --- | --- |
| `poly::invalid_input` | child | Request does not match the declared record. |
| `poly::unknown_port` | child | No such port. |
| `poly::unknown_service` | child | No such service. |
| `poly::unsupported` | child | Message type not supported or not negotiated. |
| `poly::protocol_mismatch` | either | No common protocol version. |
| `poly::internal` | child | Error without a code (a bug in the cargo crate). |
| `poly::spawn_failed` | host | The executable could not be started. |
| `poly::exited` | host | The child exited while a request was pending. |
| `poly::timeout` | host | Startup or shutdown exceeded its limit. |
| `poly::malformed_output` | host | The child wrote something that is not a valid message. |

Host-raised codes use the same shape, so callers handle every failure in one place.
(Today's codes `poly_core::contract::invalid_input`, `poly_core::port::unknown` and
`poly_core::internal` would be renamed; see §13.)

---

## 8. Contract (the manifest)

### 8.1 Type system

The Type Lattice already in `poly-contract`, with these changes:

| Type | JSON | Status |
| --- | --- | --- |
| `bool` | `true`/`false` | as today |
| `i8 i16 i32 u8 u16 u32` | number | as today |
| `f32 f64` | number; NaN and ±∞ are rejected | as today |
| `String` | string | as today |
| `Vec<T>` | array | as today |
| `HashMap<String, V>` | object | as today |
| `Option<T>` | value or `null`; **absent key = `null`** | rule added |
| record | object | as today |
| `Bytes` (`Vec<u8>`) | **base64 string** (RFC 4648, padded) | **changed**; today an array of numbers |
| unit enum | string, the variant's name | **new** |
| `Json` | any JSON value | **new**: escape hatch for free-form settings |

Not in v1, but not ruled out: 64-bit integers (would be decimal strings), tagged unions,
timestamps. Each needs a real consumer first.

**Why base64 for bytes.** `[104,105]` is about 4× larger than base64 and slow to parse in
every language. Changing it is cheap now and expensive later.
**Why `Json`.** Configuration often has open-ended parts (axion's `Settings`). Without an
escape hatch, contracts either mirror a schema they do not own or smuggle JSON in strings.
It is deliberately untyped; prefer records where the shape is known.

### 8.2 Services

```json
{"name":"serve","doc":"…","config":"ServeConfig","ready":"ServeReady","error":"ServeError",
 "startup_timeout_ms":60000,"shutdown_timeout_ms":6000}
```

Declared in Rust by something like `#[service] fn serve(config: ServeConfig, ctx: Service)
-> Result<ServeReady, ServeError>`. The function starts the work (threads, an async
runtime), returns once ready, and `ctx` tells it when to stop.

Services are the one place where state is allowed, and it is kept out of ports on purpose:
ports stay pure functions; services own processes, sockets and threads.

### 8.3 Commands and constants

```json
{"commands":[{"name":"full","doc":"Run the full server in the foreground."}],
 "constants":[{"name":"DOCS_PRESETS","ty":"HashMap<String, DocsConfig>","value":{…}}]}
```

- A **command** is outside the message protocol: the shim runs `<binary> <name> <args…>`
  with stdio inherited and returns its exit code. It exists so shims can offer `run(args)`
  for interactive tools, such as axion's `full`.
- A **constant** is a typed value the shims expose (presets, defaults, limits), so values
  are written once in Rust instead of copied into five languages.

### 8.4 Canonical form and hash

The canonical manifest is the manifest JSON with object keys sorted, no insignificant
whitespace, and `doc` fields removed (documentation changes do not change the contract).
`contract` in `hello` is `sha256:` plus its lowercase hex digest.

---

## 9. Evolution

### 9.1 Unknown fields

- Protocol messages: receivers MUST ignore unknown fields.
- Records: decoders MUST ignore unknown fields. **This replaces `deny_unknown_fields`**,
  because strict decoding turns every added field into a breaking change between a newer
  shim and an older executable. Typos are not a risk: both sides are generated.

### 9.2 Compatible and breaking changes

| Change | Old host, new executable | New host, old executable | Verdict |
| --- | --- | --- | --- |
| Add a port, service, command, constant | fine | `unknown_port` on use | compatible |
| Add an `Option` field | ignored (§9.1) | reads absent as `null` | compatible |
| Add a required field | missing → `invalid_input` | — | **breaking** |
| Remove or rename a field, port, type | — | — | **breaking** |
| Change a field's type | — | — | **breaking** |
| Add an enum variant | old host cannot decode it | fine | **breaking** for outputs, compatible for inputs |
| Change an error code | callers branch wrongly | — | **breaking** |
| Change docs | — | — | compatible |

### 9.3 Tooling

`poly compat <old-manifest>` compares the current manifest with a released one and lists
every change with its verdict. It fails on breaking changes unless the package's major
version changed. Run it in CI against the last release.

---

## 10. Implementation shape (per language)

| Part | Written | Size target |
| --- | --- | --- |
| Session runtime: spawn, framing, handshake, ids, timeouts, kill, stderr drain, errors | **by hand, once per language**, as a normal source file tested with that language's own tools | a few hundred lines |
| Executable discovery: override → env var → bundled `bin/` → `PATH` | by hand, same file | small |
| Records, enums, constants | generated | declarations only |
| Port wrappers, service starters | generated | one line of logic each |

Generated code should be boring enough that reviewing a diff of it is trivial.

**Executable override per package.** Today every shim reads `POLY_CORE_BIN`. Two poly-core
packages in one application would read the same variable. v1 derives the variable from
the binary name: `POLYC_BIN` for `polyc`, `AXION_BIN` for `axion`.

---

## 11. Conformance

`conformance/` holds language-neutral cases. Each is a transcript:

```jsonc
// conformance/session/shutdown_on_eof.json
{"steps":[
  {"spawn":{}},
  {"send":{"type":"hello","protocol":{"min":1,"max":1},"features":[]}},
  {"expect":{"type":"hello","protocol":1}},
  {"close_stdin":{}},
  {"expect_exit":{"code":0,"within_ms":2000}}
]}
```

Two suites run from the same files:

1. **Executable suite.** A neutral driver plays the host and checks any executable that
   claims v1. This checks `poly-runtime`.
2. **Shim suite.** A stand-in executable plays scripted children (correct, slow, crashing,
   lying, speaking v2 only) and checks that each language's shim reports the right result
   or error code. This is where timeouts, `poly::exited`, `malformed_output` and mismatched
   handshakes get tested, which today nothing tests.

The current request/response vectors become a third suite, unchanged in content.

---

## 12. Mapping axion onto v1

### 12.1 Mapping

| Axion today | v1 |
| --- | --- |
| `serve --ready-json --exit-on-stdin-close --config <tmp>` | `session`, then `start` service `serve` |
| JSON config file plus `AXION_DATABASE_URL` env var | `ServeConfig` record sent in `start`; the URL is a field |
| `ready {protocol_version, url, version, driver, grpc_url}` | `hello` (version) + `ready` value `ServeReady {url, driver, grpc_url}` |
| `startup_error {code, message}`, `address_in_use` | `result` err with `axion::address_in_use`; the host decides fallback |
| Report text on stdout | stderr |
| `exit-on-stdin-close` | the default (§3) |
| 60 s startup, 6 s shutdown | `startup_timeout_ms`, `shutdown_timeout_ms` in the manifest |
| `full` | command `full` |
| `DocsPresets` | constant `DOCS_PRESETS` |
| `Driver` string enum | unit enum |
| `Settings map[string]any` | `Json` |
| API settings JSON Schema | generated from the `ServeConfig` records |
| .NET release-version check | `hello.version` |
| Hand-written `generate.rs` renderers | gone: the manifest drives the shims |

Everything axion's launcher does has a place. Nothing in the protocol mentions databases,
URLs or ports.

### 12.2 Compatibility profiles

Existing executables keep working through *profiles*: a profile is a host-side adapter
selected in the manifest, not part of the protocol.

- `profile: "call-v0"`: today's `call <port> --json` per call. Lets current poly-core
  executables keep their shims during migration.
- `profile: "axion-launcher-v1"`: today's axion flags, filtering report lines from stdout.
  Lets axion move to generated shims before its executable speaks v1.

Profiles are temporary by design. Each must name its removal condition.

---

## 13. Open questions for review

1. **Own messages or JSON-RPC 2.0?** JSON-RPC is a standard with libraries everywhere.
   But its error codes are integers (ours are strings, so they would go in `error.data`),
   and its batching and notification rules buy little when both ends are generated.
   *Draft choice: own messages, close to JSON-RPC in shape. Worth arguing.*
2. **Rename the error codes to `poly::…`?** It breaks today's vectors, which is cheap now
   and never cheaper. *Draft choice: yes, before any external user.*
3. **Base64 bytes:** same trade-off. *Draft choice: yes.*
4. **Drop `deny_unknown_fields`** for records (§9.1)? *Draft choice: yes; it is the price
   of compatible evolution.*
5. **Should `start` wait for `ready` in the handwritten runtime, or return a handle at once
   with `await ready`?** Affects every language's API shape.
6. **Service shutdown order:** should `shutdown` stop services in reverse start order and
   report each, or stop all at once?
7. **Contract hash:** non-fatal by default (§5). Is a strict mode worth having?
8. **Windows:** closing stdin works everywhere, but killing the whole process tree (a
   service that spawned its own children) needs job objects on Windows and process groups
   on Unix. Required in v1 or not?
9. **The `poly` name prefix:** fine for codes and features, or is a more specific prefix
   needed to avoid clashing with other tools?

---

## 14. Plan once this is accepted

Each step is green before the next starts.

1. **Spec frozen as v1-rc;** conformance transcripts written *first*, failing.
2. **Rust runtime:** `session` in `poly-runtime`, `#[service]`, enums, `Json`, base64
   bytes; executable suite green.
3. **Contract tooling:** manifest additions, canonical hash, `poly compat`.
4. **Hand-written session runtime** in one language (TypeScript or Go), generators reduced
   to declarations; shim suite green for that language.
5. **Remaining languages,** one at a time, each through the full suite; Kotlin gets a real
   compiler in CI.
6. **Example service** in `examples/` (std-only HTTP) proving services end to end.
7. **Profiles** (`call-v0`, `axion-launcher-v1`), then the axion migration plan as its own
   document.

## 15. Not in v1

In-process bindings (PyO3, UniFFI, WASM beyond today's face), concurrent or streaming
calls, cancellation, binary framing, 64-bit integers, tagged unions. Each has a reserved
way in: a feature name (§5) or a lattice addition (§8.1).
