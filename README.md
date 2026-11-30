# blazy

**One package manager to rule all your package managers — built for humans and AI.**

`blazy` unifies **21 OS and language package managers** (`scoop`, `winget`, `choco`, `brew`, `apt`, `pacman`, `dnf`, `npm`, `pnpm`, `yarn`, `bun`, `deno`, `uv`, `pip`, `cargo`, `go`, `dotnet`, `gem`, `composer`, `luarocks`, `dart`) behind one fast Rust CLI and a built-in MCP server.

---

## Why `blazy`?

- **No more guessing package IDs:** `blazy install python` or `blazy install rg` resolves the right package across ecosystems (`scoop:ripgrep`, `winget:BurntSushi.ripgrep.MSVC`, `apt:fd-find`, `winget:Microsoft.VisualStudioCode`).
- **See your entire machine at once:** `blazy doctor`, `blazy outdated`, and `blazy update *` work across all your installed managers together.
- **Catch `PATH` conflicts & duplicates:** `blazy which <cmd>` shows shadowed binaries and who owns them; `blazy audit` flags tools installed by multiple managers.
- **Built for AI agents:** `--json`, `--ndjson` streaming, zero-side-effect `plan` / `--dry-run`, elevation guardrails, `history`/`undo`, `blazy skill`, and `blazy mcp`.

---

## Installation

### Prebuilt Binary (Windows PowerShell)
Download the latest release from [GitHub Releases](https://github.com/Yash-K-Jagani/blazy/releases) or install with:
```powershell
irm https://github.com/Yash-K-Jagani/blazy/releases/latest/download/blazy-windows-x86_64.zip -OutFile blazy.zip
Expand-Archive blazy.zip -DestinationPath "$env:USERPROFILE\.local\bin" -Force
```

### From Source (Cargo)
```powershell
cargo install --git https://github.com/Yash-K-Jagani/blazy
```

### Scoop
```powershell
scoop install https://raw.githubusercontent.com/Yash-K-Jagani/blazy/main/packaging/scoop/blazy.json
```

---

## Quick Start (Humans)

```powershell
# 1. Inspect available package managers on your machine
blazy doctor

# 2. Set your preferred package manager priority (~/.config/blazy/config.toml)
blazy config prefer scoop uv bun cargo

# 3. Install without typing a manager name
blazy install python
blazy install rg

# 4. Check for updates & update everything together
blazy outdated
blazy update *

# 5. Diagnose shadowed binaries or cross-provider duplicates
blazy which cargo
blazy audit

# 6. Run a tool ephemerally without installing globally
blazy run ruff -- --version

# 7. Bootstrap a missing package manager
blazy bootstrap pnpm
```

---

## Quick Start (AI Agents & MCP)

### CLI JSON / NDJSON Mode
```powershell
blazy --json doctor
blazy --json plan install rg
blazy --ndjson --yes install scoop:ripgrep
blazy skill --out SKILL.md
```

### MCP Server (`blazy mcp`)
Add `blazy` to your MCP client configuration (Claude Desktop, Cursor, Antigravity, etc.):

```json
{
  "mcpServers": {
    "blazy": {
      "command": "blazy",
      "args": ["mcp"]
    }
  }
}
```

Exposed MCP tools:
- `detect_providers`
- `search_packages`
- `list_installed`
- `plan_action`
- `apply_plan`
- `which_command`
- `audit_duplicates`
- `check_outdated`

---

## Declarative Manifests & Rollback

```powershell
blazy init                  # Create starter blazy.toml
blazy export                # Export installed packages into blazy.toml
blazy sync --dry-run        # Preview missing packages
blazy sync                  # Install missing packages
blazy history               # View audit log
blazy undo                  # Roll back the last add/remove action
```
