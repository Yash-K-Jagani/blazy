# blazy

[![CI](https://github.com/Yash-K-Jagani/blazy/actions/workflows/ci.yml/badge.svg)](https://github.com/Yash-K-Jagani/blazy/actions/workflows/ci.yml)
[![Crates.io](https://img.shields.io/crates/v/blazy)](https://crates.io/crates/blazy)
[![Release](https://img.shields.io/github/v/release/Yash-K-Jagani/blazy)](https://github.com/Yash-K-Jagani/blazy/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Platforms](https://img.shields.io/badge/OS-Windows%20%7C%20macOS%20%7C%20Linux-informational)](#installation)

Install `ripgrep` on any machine without guessing whether to use `scoop`, `winget`, `apt`, or `brew`; run ephemeral tools once (`blazy run ruff -- --version`) or cache them (`--keep`); audit cross-manager duplicates and `PATH` conflicts; and let AI agents manage packages safely via `--json`, `--ndjson`, or `blazy mcp`.

> Built in a day, actively maintained — view the [commit history](https://github.com/Yash-K-Jagani/blazy/commits/main).

![blazy terminal demo](assets/demo.gif)

### Quick Terminal Demo
```text
$ blazy doctor
PROVIDER   STATUS     VERSION                  EXECUTABLE
scoop      available  v0.5.2                   C:\Users\gamer\scoop\shims\scoop.cmd
winget     available  v1.29.380                ...\winget.exe
uv         available  uv 0.13.10               C:\Users\gamer\scoop\shims\uv.exe
cargo      available  cargo 1.100.1            ...\cargo.exe

$ blazy --json plan install rg
{ "ok": true, "data": { "provider": "scoop", "target": "ripgrep", "requires_elevation": false } }

$ blazy which cargo --fix
PATH resolution for 'cargo':
  [active  ] (scoop) C:\Users\gamer\scoop\persist\rustup-gnu\.cargo\bin\cargo.exe
  [shadowed] (cargo) C:\Users\gamer\.cargo\bin\cargo.exe
```

---

## Key Workflows

### 1. Ephemeral & Cached Tools (`blazy run` / `blazy tool`)
Run CLI tools across `uvx`, `bunx`, `pnpm dlx`, `npx`, `deno`, and `go run` without polluting your global system—or cache your favorites with `--keep`:
```powershell
blazy run ruff -- --version          # Run ephemerally via uvx
blazy run --keep ruff ruff -- --version
blazy tool ruff -- check .            # Instant reuse from cache
```

### 2. One-Command Install, Outdated & Update Across 34 Managers
```powershell
blazy config prefer scoop winget npm bun uv cargo
blazy install rg                      # Resolves scoop:ripgrep / winget:BurntSushi.ripgrep.MSVC / apt:ripgrep
blazy scoop install ripgrep           # Or target a specific manager directly (`blazy <manager> install <pkg>`)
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
blazy skill --install codex           # Install SKILL.md (codex | claude | opencode | cursor | antigravity)
blazy mcp                             # Stdio MCP server (apply_plan defaults to dry_run=true)
```

#### Coding Agent Setup (Claude Code, Codex, OpenCode, Cursor, Antigravity)
Any coding agent can install `blazy`, register its skill, and connect via MCP in seconds:
- **Claude Code:**
  ```sh
  claude mcp add blazy -- blazy mcp
  blazy skill --install claude
  ```
- **OpenAI Codex CLI:**
  ```sh
  blazy skill --install codex
  ```
  And add to `~/.codex/config.toml`:
  ```toml
  [mcp_servers.blazy]
  command = "blazy"
  args = ["mcp"]
  ```
- **OpenCode / Cursor / Antigravity:**
  ```sh
  blazy skill --install opencode   # or: cursor | antigravity
  ```
  And configure `"command": "blazy", "args": ["mcp"]` in your MCP settings.

---

## Comparison

| Capability | `blazy` | `scoop` / `winget` / `brew` | `mise` / `asdf` | `nix` |
| :--- | :---: | :---: | :---: | :---: |
| Unifies 34 existing OS + language managers | **Yes** | Single ecosystem | Language runtimes | Own store |
| Cross-provider `which --fix` & `audit` | **Yes** | No | No | No |
| Ephemeral `run` + `--keep` alias | **Yes** | No | No | `nix run` |
| Native `--json`, `--ndjson`, & `mcp` server | **Yes** | Partial / No | Partial | Partial |
| Replaces underlying package managers | **No** | — | Partially | Yes |

**What `blazy` is not:** `blazy` does not replace `scoop`, `winget`, `apt`, `brew`, `uv`, or `cargo`, and it does not sandbox OS-level builds like `nix`. It is the unified routing, diagnostics, manifest, and AI-safety layer on top of the managers you already have.

---

## Installation

### Windows (PowerShell — installs to `%LOCALAPPDATA%\blazy\bin` & updates User `PATH`)
```powershell
irm https://raw.githubusercontent.com/Yash-K-Jagani/blazy/main/install.ps1 | iex
```

### macOS & Linux
```sh
curl -fsSL https://raw.githubusercontent.com/Yash-K-Jagani/blazy/main/install.sh | sh
```

Verify release checksums via `SHA256SUMS.txt` on [GitHub Releases](https://github.com/Yash-K-Jagani/blazy/releases).

### Cargo
```powershell
cargo install blazy --locked
```

### Scoop / Winget / Homebrew
- **Scoop:**
  ```powershell
  scoop bucket add blazy https://github.com/Yash-K-Jagani/scoop-blazy
  scoop install blazy
  ```
- **Homebrew (macOS & Linux):**
  ```sh
  brew tap Yash-K-Jagani/blazy https://github.com/Yash-K-Jagani/homebrew-blazy
  brew install blazy
  ```
- **Winget manifest:** [YashKJagani.blazy.yaml](packaging/winget/YashKJagani.blazy.yaml) (ready for `wingetcreate submit`)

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

## Why It's Fast
- **Single-pass `PATH` index (`OnceLock`):** Scans `PATH` directories once per run instead of spawning `--version` subprocesses on every `plan`, `search`, or `install`.
- **Zero-network catalog resolution:** `blazy install rg` or `blazy plan install python` resolves canonical aliases instantaneously before falling back to network search.
- **Targeted `uninstall` / `update`:** Checks `PATH` ownership and catalog mappings first instead of running `list` across all 34 providers.
- **Parallel `sync` & `update *`:** Runs independent provider installs/updates concurrently across different managers.

---

## Benchmarks

Measured on Windows 11 (`13th Gen Intel Core i5-13420H`, `15.6 GB RAM`) with `blazy v0.3.4` (`1.56 MiB` / `1,638,400` bytes release binary):

| Command | Before (`v0.3.2`) | After (`v0.3.4`) | Speedup |
| --- | ---: | ---: | ---: |
| `blazy --json plan install github:sharkdp/fd` | 980.66 ms | **30.91 ms** | **31.7x faster** |
| `blazy --json inspect rg` | 994.21 ms | **109.12 ms** | **9.1x faster** |
| `blazy --json list --in cargo` | 1169.75 ms | **201.46 ms** | **5.8x faster** |
| `blazy --json install ripgrep --dry-run` | 1039.37 ms | **252.39 ms** | **4.1x faster** |
| `blazy --json doctor` | 3912.53 ms | **3451.30 ms** | **1.13x faster** |
| `blazy --help` / `blazy --version` | 18.37 ms / 22.83 ms | **19.50 ms / 20.24 ms** | ~20 ms CLI startup |

See [BENCHMARKS.md](BENCHMARKS.md) for full results, methodology, and reproduction commands.

---

## Stability & Semantic Versioning (`v1.0.0`)

`blazy` follows [Semantic Versioning](https://semver.org/). Starting with `v1.0.0`, the CLI subcommands, global flags, `--json` `schema_version: "1.0"` envelope, and exit codes are **frozen** across all `1.x` releases.

---

## Documentation
- [docs/quickstart.md](docs/quickstart.md) — **5-Minute Quickstart**
- [docs/architecture.md](docs/architecture.md) — **How `blazy` Thinks** (routing layer diagrams)
- [BENCHMARKS.md](BENCHMARKS.md) — release binary benchmarks & methodology
- [docs/commands.md](docs/commands.md) — full command reference & `provider_priority` behavior
- [docs/mcp.md](docs/mcp.md) — MCP server tools and safety defaults
- [llms.txt](llms.txt) — concise index for AI coding agents
- [CHANGELOG.md](CHANGELOG.md)
- [SECURITY.md](SECURITY.md) — threat model, elevation guardrails, and MCP safety
- [CONTRIBUTING.md](CONTRIBUTING.md) — how to add a new `Provider` and tests
