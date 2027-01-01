# fiches

Personal, local-first bibliographic manager with three-way synchronization for project `.bib` files while preserving project-local `citekey`s.

## Workspace Layout

- `crates/core`: pure, synchronous domain model, identifiers, file-backed atomic JSON store, project linking, and health checks (`doctor`). Zero dependencies on UI, `fluent`, `tokio`, or MCP transport.

Planned crates: `cli`, `i18n` (TUI only), `tui` (Ratatui), `mcp`.

## Verification

```sh
cargo test
cargo clippy --all-targets --all-features -- -D warnings
cargo fmt --check
```
