---
name: rust-lsp
description: Navigate and inspect Rust code semantically using the rust-analyzer MCP tools (definitions, references, hover types/docs, document symbols, diagnostics, code actions, rename previews). Use when exploring, debugging, or refactoring Rust crates instead of text grep.
---

# Rust Analyzer LSP (`rust-analyzer-mcp`)

The repo-scoped `rust-analyzer` MCP server exposes 11 LSP-backed tools for `astonia3-modded`:

| Tool | Required Args | Purpose |
| --- | --- | --- |
| `rust_analyzer_set_workspace` | `workspace_path` | Set the active crate root (relative, absolute, or `file://` URI). |
| `rust_analyzer_symbols` | `file_path` | List document symbols (functions, structs, consts, tests) with ranges. |
| `rust_analyzer_hover` | `file_path`, `line`, `character` | Get inferred type signature, module path, and doc comments. |
| `rust_analyzer_definition` | `file_path`, `line`, `character` | Go to symbol definition. |
| `rust_analyzer_references` | `file_path`, `line`, `character` | Find all semantic references across the workspace. |
| `rust_analyzer_completion` | `file_path`, `line`, `character` | Code completion suggestions at position. |
| `rust_analyzer_code_actions` | `file_path`, `line`, `character`, `end_line`, `end_character` | Available quick fixes and refactors for a range. |
| `rust_analyzer_format` | `file_path` | Format a Rust file via `rust-analyzer`. |
| `rust_analyzer_rename` | `file_path`, `line`, `character`, `new_name` | Compute workspace-wide rename edits (does not write files; apply edits yourself). |
| `rust_analyzer_diagnostics` | `file_path` | Compiler diagnostics (errors, warnings, hints) for one file. |
| `rust_analyzer_workspace_diagnostics` | *(none)* | All compiler diagnostics across the workspace. |

## `astonia3-modded` Crate Roots

This repo has no root `Cargo.toml`. Call `rust_analyzer_set_workspace` with one of:

- `astonia_proto`
- `astonia_server`
- `Astonia_3_Client/render_rs`
- `xtask`

Switch workspaces when moving between crates.

## Important Conventions

1. **0-based coordinates:** Every `line` and `character` parameter is **0-based** (subtract 1 from 1-based editor/tool line numbers).
2. **`file_path` format:** Accepts paths relative to the active crate root (e.g., `src/lib.rs`), absolute paths, or `file://` URIs.
3. **Cold-start indexing:** Right after starting or switching workspaces, `rust-analyzer` indexes in the background (~10–20 s for small crates, longer for `Astonia_3_Client/render_rs`). During indexing, `rust_analyzer_hover` may return `null` and `rust_analyzer_references` may return `[]` or `null`; retry after a short pause rather than assuming the symbol has no info.
4. **Non-Rust / raw text searches:** For `.wgsl`, `.toml`, `.md`, logs, legacy `Astonia_3_Server/*.c`, or raw literal string matches, use `rg <pattern> <path>` (always passing an explicit path such as `.` so `rg` never blocks waiting on stdin in non-interactive shells) instead of PowerShell `Select-String`.
5. **Recommended workflow:**
   - Call `rust_analyzer_symbols` on the file to get exact 0-based symbol ranges.
   - Call `rust_analyzer_hover` on the symbol identifier for type/doc metadata.
   - Call `rust_analyzer_definition` or `rust_analyzer_references` for semantic navigation and refactor impact analysis.
   - Call `rust_analyzer_diagnostics` / `rust_analyzer_workspace_diagnostics` to inspect errors and warnings without running a full build.

## Local Setup

Each developer machine needs:

```powershell
rustup component add rust-analyzer
cargo install rust-analyzer-mcp
```
