# `blazy` Command Reference

## Global Flags
- `--json`: Emit structured JSON envelope (`schema_version`, `ok`, `data`, `warnings`, `error`).
- `--ndjson`: Stream newline-delimited JSON events (`plan`, `stdout`, `stderr`, `result`, `error`).
- `--no-color`: Disable ANSI color codes in human output.
- `-y`, `--yes`: Skip interactive confirmation prompts.
- `--allow-elevation`: Permit actions that may require administrator / `sudo` elevation.

## How `provider_priority` Works (`install` vs `search`)
- **`blazy search <query>`** queries **all** available, non-denied providers concurrently and returns all matches sorted by exactness, score, and `provider_priority`.
- **`blazy install <name>`** (when no `provider:` prefix is given) checks the built-in cross-ecosystem catalog first (instant, zero-network) and picks the highest-priority available provider from `provider_priority` in `~/.config/blazy/config.toml`. If not in the catalog, it falls back to `search_all`.

## Commands
- `blazy <provider> <install|uninstall|update|search|list|outdated|plan> ...` — Shorthand to target a specific manager directly (e.g. `blazy scoop install ripgrep`, `blazy uv search ruff`).
- `blazy doctor [--check]` — Detect all 28 providers, versions, `PATH` shadowing, and project context (`--check` exits 1 on issues).
- `blazy inspect <target>` — Show catalog mappings, `PATH` status, elevation risk, and best plan before installing.
- `blazy env [--shell pwsh|bash|zsh]` — Emit shell `PATH` exports for local project toolchains.
- `blazy ui` — Open an interactive terminal dashboard.
- `blazy install <target>` (`add`, `i`) / `blazy uninstall <target>` (`remove`, `rm`)
- `blazy update [target|*]` — Update one package or all eligible user-space providers together.
- `blazy outdated [--in scoop,pip,...]` — Check available updates across providers.
- `blazy run [--keep <alias>] <target> [-- args...]` — Run tools ephemerally (`uvx`, `bunx`, `pnpm dlx`, `npx`, `deno`, `go run`).
- `blazy tool <alias> [-- args...]` — Run a cached `--keep` alias.
- `blazy which <cmd> [--fix] [--apply -y]` — Diagnose shadowed binaries on `PATH`.
- `blazy audit [--fix] [-y]` — Detect and clean up cross-provider duplicate installs.
- `blazy config <init|show|prefer ...>` — Manage preferred providers and per-provider timeouts.
- `blazy init` / `blazy export [--pin]` / `blazy sync [--dry-run] [--locked]` — Declarative `blazy.toml` & `blazy.lock`.
- `blazy history` / `blazy undo` — Audit log (records mutating `add`/`remove`/`update` actions; ephemeral `blazy run` is not recorded) and rollback.
- `blazy bootstrap <manager>` — Install missing package managers (`scoop`, `uv`, `bun`, `pnpm`, `rustup`, `brew`).
- `blazy catalog <list|update>` — Inspect or update the cross-ecosystem catalog.
- `blazy skill [--install opencode|claude|cursor|antigravity]` — Generate or install `SKILL.md`.
- `blazy completions <powershell|bash|zsh|fish|elvish>` — Generate shell completions.
- `blazy mcp` — Run the stdio MCP JSON-RPC 2.0 server.
