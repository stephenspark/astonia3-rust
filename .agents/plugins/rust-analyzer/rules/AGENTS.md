# Rust Analyzer LSP

When working in Rust code in `astonia3-modded`, prefer the `rust-analyzer` MCP tools over text grep / `Select-String` for semantic navigation and metadata. For non-Rust text searches (`.wgsl`, `.toml`, `.md`, logs, legacy `Astonia_3_Server/*.c`), use `rg <pattern> <path>` (always passing an explicit path such as `.` so `rg` does not wait on stdin in non-TTY shells) instead of PowerShell `Select-String`.

## Standalone Crates (No Root `Cargo.toml`)

Call `rust_analyzer_set_workspace` first with the target crate directory before querying symbols, hover, references, or diagnostics, and switch workspaces when moving to another crate:

- `astonia_proto` — shared wire-protocol crate
- `astonia_server` — pure-Rust SQLite game server
- `Astonia_3_Client/render_rs` — pure-Rust `wgpu` client
- `xtask` — repo build/test/QA task runner

## Available Tools

- **Workspace setup:** `rust_analyzer_set_workspace`
- **Symbols:** `rust_analyzer_symbols` — list structs, functions, constants, and tests in a `.rs` file
- **Hover types & docs:** `rust_analyzer_hover` — inspect inferred types, signatures, and doc comments
- **Navigation:** `rust_analyzer_definition` and `rust_analyzer_references`
- **Completions, actions, formatting, rename:** `rust_analyzer_completion`, `rust_analyzer_code_actions`, `rust_analyzer_format`, `rust_analyzer_rename` (returns edits without modifying files)
- **Diagnostics:** `rust_analyzer_diagnostics` (single file) and `rust_analyzer_workspace_diagnostics` (whole crate) — live Clippy is enabled via `--config check.command=clippy`.

All `line` and `character` positions are **0-based**. On first workspace load, `rust-analyzer` may take ~10–20 seconds to finish indexing before `hover` / `references` return non-null results; wait and retry once if it returns `null` immediately after `rust_analyzer_set_workspace`.

## Local Prerequisite

Requires `rustup component add rust-analyzer` and `cargo install rust-analyzer-mcp` (with `rust-analyzer-mcp` on `PATH`).
