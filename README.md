# blazy

A unified meta-package manager for **humans and AI** — built in Rust.

`blazy` routes package operations across Windows (`scoop`, `winget`, `choco`), macOS/Linux (`brew`, `apt`, `pacman`, `dnf`), and universal language toolchains (`npm`, `pnpm`, `yarn`, `bun`, `deno`, `uv`, `pip`, `cargo`, `go`, `dotnet`, `gem`, `composer`, `luarocks`, `dart`) through one consistent CLI, deterministic dry-run plans, structured `--json` / `--ndjson` output, and a built-in MCP server (`blazy mcp`).

## Features

- **Unified CLI:** `install` (`add`/`i`), `uninstall` (`remove`/`rm`), `update` (`<pkg>` or `*` for all), `outdated`, `search`, `plan`, `list`, `doctor`
- **User Preferences (`~/.config/blazy/config.toml`):** `blazy config show`, `blazy config init`, `blazy config prefer scoop uv bun` to set your preferred manager priority order
- **Ephemeral Runner & Bootstrapping:** `blazy run <tool> [args...]` (`uvx`, `bunx`, `pnpm dlx`, `npx`, `deno`, `go`) and `blazy bootstrap <manager>` (`scoop`, `uv`, `bun`, `pnpm`, `rustup`, `brew`)
- **Cross-Ecosystem Catalog:** Instant, zero-network alias resolution (`rg` → `scoop:ripgrep` / `winget:BurntSushi.ripgrep.MSVC`, `fd` → `apt:fd-find`, `vscode` → `winget:Microsoft.VisualStudioCode` / `brew:visual-studio-code`)
- **Conflict & Shadow Diagnostics:** `blazy which <cmd>` (detects shadowed binaries on `PATH` and owning manager) and `blazy audit` (flags cross-provider duplicates)
- **Declarative Manifests:** `blazy init`, `blazy export`, `blazy sync` using `blazy.toml`
- **Audit Log & Rollback:** `blazy history` and `blazy undo` backed by a local JSONL audit log
- **Explicit or Smart Resolution:**
  - Explicit provider: `blazy add scoop:ripgrep`, `blazy add uv:ruff@0.9.0`, `blazy add npm:@biomejs/biome`
  - Smart resolution: `blazy add ripgrep` searches available providers and picks the best match by exactness and priority
- **AI-First Contracts:**
  - `--json` envelope (`schema_version`, `ok`, `data`, `warnings`, `error`)
  - `--ndjson` streaming progress events (`plan`, `stdout`, `stderr`, `result`, `error`)
  - `blazy plan <add|remove|update> <target>` or `--dry-run` for zero-side-effect inspection
  - `blazy skill` to generate a ready-to-use `SKILL.md` for AI coding agents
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

# Preview an execution plan as JSON or NDJSON (no system changes)
cargo run -- --json plan add scoop:ripgrep
cargo run -- --ndjson add --dry-run scoop:ripgrep

# Create/sync a declarative manifest
cargo run -- init
cargo run -- sync --dry-run

# Print an AI agent SKILL.md
cargo run -- skill

# Start the MCP stdio server
cargo run -- mcp
```
