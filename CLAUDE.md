# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Commands

```sh
cargo build                          # build
cargo test                           # run all unit tests
cargo test --test round_trip         # integration test (requires NUMCP_INTEGRATION=1)
NUMCP_INTEGRATION=1 cargo test --test round_trip
cargo clippy -- -D warnings          # lint
cargo fmt                            # format
```

Run a single test by name:

```sh
cargo test parse_minimal_config      # matches by substring across all test modules
```

Run the integration test end-to-end (requires a release build on PATH):

```sh
cargo build --release
NUMCP_INTEGRATION=1 cargo test --test round_trip -- --include-ignored
```

## Architecture

`numcp` is a single-crate MCP server. The data flow on each tool call is:

```text
MCP client (stdio)
  → NumcpServer (rmcp ServerHandler)
    → ToolRegistry.get(name)
      → NuExecutor.run(handler.nu, args as $in)
        → Nu engine (nu_cmd_lang + nu_command builtins)
          → NUON string returned as MCP text content
```

**`src/config.rs`** — `Config` / `ToolConfig` / `ParamSpec`. Parses `numcp.toml` via serde.
`Config::parse` validates for duplicate tool names. `Config::from_file` is the entry point
for the binary.

**`src/registry.rs`** — `ToolRegistry`. Wraps an `IndexMap<String, RegisteredTool>`.
`load` resolves handler paths relative to the config file's directory and verifies they exist.
`load_unchecked` skips existence checks (used in unit tests and fuzz targets).
`list()` emits MCP JSON Schema entries (`inputSchema` with `properties` + `required`).

**`src/executor.rs`** — `NuExecutor`. Holds a single shared `EngineState` (all Nu builtins
loaded once). `run()` reads the handler `.nu` file, parses and evaluates it inside
`tokio::task::spawn_blocking`, passes `serde_json::Value` args as `$in` via `json_to_nu`,
and serialises the output back to a NUON string via `nuon::to_nuon`.

**`src/server.rs`** — `NumcpServer`. Implements `rmcp::ServerHandler`. `list_tools` delegates
to `ToolRegistry::list`. `call_tool` delegates to `NuExecutor::run`; tool errors are returned
as MCP error content (not protocol errors) so the client sees them gracefully.

**`src/warm.rs`** — `warm()`. Startup helper that loads config, builds registry, inits executor,
and pings handlers with no required params (best-effort). Emits a JSON status line to stderr.

**`src/main.rs`** — `numcp serve --config <path>` wires the above together and attaches to
`rmcp::transport::io::stdio()`.

## Tool Handler Contract

A handler is a `.nu` script that receives args as `$in` (a Nu record) and returns any Nu value.
The output is serialised to NUON and returned as MCP text content. Example:

```nushell
# tools/web_search.nu
let q = $in.query
http get $"https://example.com/search?q=($q | url encode)" | get results | to yaml
```

## Testing Patterns

- Unit tests live inline (`#[cfg(test)]`) in each module.
- Executor and server tests write `.nu` fixtures to `std::env::temp_dir()`.
- The integration test (`tests/integration/round_trip.rs`) is `#[ignore]` gated on
  `NUMCP_INTEGRATION=1` and spawns the real binary via `rmcp::transport::child_process`.
- Fuzz targets are in `fuzz/fuzz_targets/` (cargo-fuzz). Run with:

  ```sh
  cargo +nightly fuzz run fuzz_tool_toml
  cargo +nightly fuzz run fuzz_mcp_tools_call
  ```

## Key Dependencies

| Crate                                                                                  | Role                                                  |
| -------------------------------------------------------------------------------------- | ----------------------------------------------------- |
| `rmcp`                                                                                 | Official MCP Rust SDK — stdio transport, server trait |
| `nu-mcp`, `nu-engine`, `nu-parser`, `nu-protocol`, `nu-cmd-lang`, `nu-command`, `nuon` | Nu engine at v0.113.1                                 |
| `clap`                                                                                 | CLI (`serve` subcommand)                              |
| `indexmap`                                                                             | Ordered tool registry and parameter maps              |
| `tokio`                                                                                | Async runtime; Nu eval runs in `spawn_blocking`       |
