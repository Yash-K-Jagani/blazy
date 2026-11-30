# blazy

[![CI](https://github.com/Yash-K-Jagani/blazy/actions/workflows/ci.yml/badge.svg)](https://github.com/Yash-K-Jagani/blazy/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Yash-K-Jagani/blazy)](https://github.com/Yash-K-Jagani/blazy/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Platforms](https://img.shields.io/badge/OS-Windows%20%7C%20macOS%20%7C%20Linux-informational)](#installation)

Install `ripgrep` on any machine without guessing whether to use `scoop`, `winget`, `apt`, or `brew`; run ephemeral tools once (`blazy run ruff -- --version`) or cache them (`--keep`); audit cross-manager duplicates and `PATH` conflicts; and let AI agents manage packages safely via `--json`, `--ndjson`, or `blazy mcp`.

---

## Key Workflows

### 1. Ephemeral & Cached Tools (`blazy run` / `blazy tool`)
Run CLI tools across `uvx`, `bunx`, `pnpm dlx`, `npx`, `deno`, and `go run` without polluting your global system—or cache your favorites with `--keep`:
```powershell
blazy run ruff -- --version          # Run ephemerally via uvx
blazy run --keep ruff ruff -- --version
blazy tool ruff -- check .            # Instant reuse from cache
```

### 2. One-Command Install, Outdated & Update Across 22 Managers
```powershell
blazy config prefer scoop winget npm bun uv cargo
blazy install rg                      # Resolves scoop:ripgrep / winget:BurntSushi.ripgrep.MSVC / apt:ripgrep
blazy outdated                        # Unified update check across all managers
blazy update *                        # Update all eligible user-space managers together
```

### 3. Catch `PATH` Shadowing & Duplicate Installs
```powershell
blazy which cargo                     # Shows [active] vs [shadowed] binaries on PATH
blazy which cargo --fix               # Prints a dry-run PATH reorder command
blazy audit                           # Flags cross-provider duplicates
blazy audit --fix                     # Shows exact uninstall commands (requires -y to apply)
```

### 4. AI-Safe Automation & MCP Server
```powershell
blazy --json doctor --check           # Non-zero exit if environment has issues
blazy --json plan install rg          # Deterministic dry-run ExecutionPlan
blazy --ndjson --yes install rg       # Streaming line-by-line JSON progress
blazy skill --install antigravity     # Install SKILL.md (opencode | claude | cursor | antigravity)
blazy mcp                             # Stdio MCP server (apply_plan defaults to dry_run=true)
```

---

## Comparison

| Capability | `blazy` | `scoop` / `winget` / `brew` | `mise` / `asdf` | `nix` |
| :--- | :---: | :---: | :---: | :---: |
| Unifies 22 existing OS + language managers | **Yes** | Single ecosystem | Language runtimes | Own store |
| Cross-provider `which --fix` & `audit` | **Yes** | No | No | No |
| Ephemeral `run` + `--keep` alias | **Yes** | No | No | `nix run` |
| Native `--json`, `--ndjson`, & `mcp` server | **Yes** | Partial / No | Partial | Partial |
| Replaces underlying package managers | **No** | — | Partially | Yes |

**What `blazy` is not:** `blazy` does not replace `scoop`, `winget`, `apt`, `brew`, `uv`, or `cargo`, and it does not sandbox OS-level builds like `nix`. It is the unified routing, diagnostics, manifest, and AI-safety layer on top of the managers you already have.

---

## Installation

### Prebuilt Binary (Windows PowerShell)
```powershell
irm https://github.com/Yash-K-Jagani/blazy/releases/latest/download/blazy-windows-x86_64.zip -OutFile blazy.zip
Expand-Archive blazy.zip -DestinationPath "$env:USERPROFILE\.local\bin" -Force
```

### Cargo
```powershell
cargo install --git https://github.com/Yash-K-Jagani/blazy
```

### Scoop / Winget / Homebrew
- **Scoop:** `scoop install https://raw.githubusercontent.com/Yash-K-Jagani/blazy/main/packaging/scoop/blazy.json`
- **Winget manifest:** [YashKJagani.blazy.yaml](packaging/winget/YashKJagani.blazy.yaml)
- **Homebrew formula:** [blazy.rb](packaging/homebrew/blazy.rb)

---

## Manifests, CI & Rollback

```powershell
blazy init                            # Create starter blazy.toml (tools = [...] + [packages])
blazy export --pin                    # Export installed packages with pinned versions
blazy sync --dry-run                  # Preview missing packages
blazy sync --locked                   # CI drift check (exits 1 if manifest & system drift)
blazy history                         # View local audit log
blazy undo                            # Roll back last add/remove
```

---

## Documentation
- [CHANGELOG.md](CHANGELOG.md)
- [SECURITY.md](SECURITY.md) — threat model, elevation guardrails, and MCP safety
- [CONTRIBUTING.md](CONTRIBUTING.md) — how to add a new `Provider` and tests
