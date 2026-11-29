# blazy

A unified meta-package manager for **humans and AI** — built in Rust.

`blazy` routes package operations across Windows system managers (`scoop`, `winget`, `choco`) and universal dev toolchains (`npm`, `pnpm`, `uv`, `pip`, `cargo`) through one consistent CLI, deterministic dry-run plans, structured `--json` output, and a built-in MCP server (`blazy mcp`).

## Features

- **Unified CLI:** `doctor`, `search`, `plan`, `add`, `remove`, `update`, `list`
- **Explicit or Smart Resolution:**
  - Explicit provider: `blazy add scoop:ripgrep`, `blazy add uv:ruff@0.9.0`, `blazy add npm:@biomejs/biome`
  - Smart resolution: `blazy add ripgrep` searches available providers and picks the best match by exactness and priority
- **AI-First Contracts:**
  - `--json` envelope (`schema_version`, `ok`, `data`, `warnings`, `error`)
  - `blazy plan <add|remove|update> <target>` or `--dry-run` for zero-side-effect inspection
  - `blazy mcp` stdio JSON-RPC 2.0 server (`detect_providers`, `search_packages`, `list_installed`, `plan_action`, `apply_plan`)
- **Safety Policy (`blazy.toml` or `~/.config/blazy/config.toml`):**
  - Blocks elevation-requiring actions by default unless `--allow-elevation` or `allow_elevation = true`
  - Supports `provider_priority` and `denied_providers`

## Quick Start

```powershell
# Inspect available package managers
cargo run -- doctor

# Search across all available providers
cargo run -- search ripgrep

# Preview an execution plan as JSON (no system changes)
cargo run -- --json plan add scoop:ripgrep

# Start the MCP stdio server
cargo run -- mcp
```
