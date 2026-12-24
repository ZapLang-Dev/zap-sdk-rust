# zepa-sdk — Rust SDK for Zepa

Zero-dependency Rust SDK for the
[Zepa](https://github.com/ZepaLang-Dev/Zepa-Docs) programming language:
CLI client with structured JSON diagnostics + AI-agent tool SDK.

Status: v0.2.0, publish-ready for crates.io (not yet published; crates.io
account/token is owner-gated). Requires a `zepa` binary on PATH —
[Zepa v2.12.0](https://github.com/hidecard/zepa/releases/tag/v2.12.0)
release assets are published. The shipped CLI is the Rust reference
(`self_hosted=false`); post-rename B4 evidence is still being re-earned,
so no full-green/B4 claim is made here. The AI-agent registry governs
calls made through it only — it is not an OS sandbox; native
`[permissions]` enforcement is a later increment.

Scaffold limits (honest): check parsing extracts the first
diagnostic's fields without a JSON crate; agent inputs are
string-valued and audit hashes are FNV-1a hex, not SHA-256. A serde +
sha2 feature is a later owner decision.

## Install (after publish)

```toml
[dependencies]
zepa-sdk = "0.2"
```

## CLI client

```rust
use zepa_sdk::Client;
let zepa = Client::default(); // or Client::new("/path/to/zepa")
let result = zepa.check("./my-api")?;
if !result.ok {
    for d in &result.diagnostics { println!("{:?} {}", d.code, d.message); }
}
zepa.run("main.zp", &["--port", "8080"])?;
zepa.test(".")?; zepa.build(".")?; zepa.fmt("main.zp", true)?;
zepa.lint("main.zp")?; zepa.doctor(Some("."))?; zepa.version()?;
```

| Method | CLI | Result |
|---|---|---|
| check(path) | `zepa check --json <path>` | parsed diagnostics (schema v1 + legacy), exit 1 = data, exit 2 = error |
| run(file, args) | `zepa run <file> [args]` | raw code/stdout/stderr |
| test(path) / build(path) | `zepa test/build --json <path>` | JSON envelope when present, else raw |
| fmt(file, check) | `zepa fmt [--check] --json <file>` | changed flag on check |
| lint(file) / doctor(dir) | `zepa lint/doctor --json` | JSON envelope when present |
| init/add/remove/clean | same-named CLI commands | raw result |
| version() | `zepa --version` | trimmed string |

Exit contract: 0 ok / 1 diagnostics (data) / 2 usage (`CliError`).
No shell, timeout, output cap (default 8 MiB).

## AI-agent SDK

Deny-by-default tool registry, same contract in every language:

- Tool: name, description, input schema (field -> type), permission,
  timeout, retry, handler.
- Grants are resource-scoped: `fs.read:./data` covers `./data/x`,
  not `./database`; `pure:` covers pure tools. No grant = denied.
- Invalid input = structured `schema_error` naming the missing field,
  never a crash. Unknown tool and step-budget overflow are also data.
- Every call appends an audit event (schema v1): seq, agent/session
  id, tool, input hash, output hash, permission
  (`allowed`/`denied`/`not_checked`), status, error, attempts.
  Secret values are never logged.
- `replay()` returns the audit sequence for deterministic review.

```rust
use std::collections::HashMap;
use zepa_sdk::agent::{Tool, ToolRegistry};
let mut tools = ToolRegistry::new(vec!["fs.read:./data".into(), "pure:".into()]);
tools.define(Tool { name: "read_note".into(), description: String::new(),
    input_schema: vec![("path".into(), "string".into())],
    permission: "fs.read".into(), retry: 0,
    handler: Box::new(|i| Ok(i["path"].clone())) });
let mut input = HashMap::new();
input.insert("path".to_string(), "./data/n.txt".to_string());
let r = tools.call("read_note", &input, "./data/n.txt");
```

Example: `examples/check.rs` · Tests: `cargo test` · MIT.
