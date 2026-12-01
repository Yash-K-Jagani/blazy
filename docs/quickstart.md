# 5-Minute Quickstart

Get productive with `blazy` in under 5 minutes.

## 1. Install `blazy` (30 seconds)

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/Yash-K-Jagani/blazy/main/install.ps1 | iex
```

**macOS / Linux:**
```bash
curl -fsSL https://raw.githubusercontent.com/Yash-K-Jagani/blazy/main/install.sh | sh
```

**Or via Cargo / Scoop / Homebrew:**
```bash
cargo install blazy --locked
```

## 2. Diagnose Your Machine (30 seconds)

```bash
blazy doctor
```

`blazy doctor` probes all 34 OS and language package managers in parallel, shows active versions, checks `config.toml`, and flags `PATH` shadowing issues (e.g. two copies of `python` or `cargo`).

- If no managers are found: `blazy bootstrap scoop` (Windows) or `blazy bootstrap brew` (macOS/Linux).
- To inspect a shadowed binary: `blazy which python`.

## 3. Preview Before Installing (1 minute)

```bash
blazy inspect rg
blazy install ripgrep --dry-run
```

- `blazy inspect rg` shows cross-ecosystem mappings, `PATH` status, and the exact install command without touching your system.
- `blazy install ripgrep` (or `blazy add rg` / `blazy i rg`) installs via your highest-priority available manager.
- Need a specific manager? Use `blazy scoop install ripgrep` or `blazy install cargo:ripgrep`.

## 4. Keep Everything Updated & Clean (1 minute)

```bash
blazy outdated            # Check updates across all managers
blazy update *            # Update all user-space managers concurrently
blazy audit               # Detect duplicate tools installed in multiple managers
```

## 5. Declarative Setup & AI Agents (2 minutes)

**Create a team manifest:**
```bash
blazy init --preset rust  # Or: minimal, python, web, devops
blazy sync --dry-run      # Preview missing tools
blazy sync --locked       # CI drift check
```

**Connect to Claude Code, Codex, or Cursor:**
```bash
blazy skill --install codex
blazy mcp
```

Next: read [How blazy Thinks](architecture.md) or the full [Command Reference](commands.md).
