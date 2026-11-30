# Changelog

All notable changes to `blazy` are documented in this file.

## [0.2.0] - 2026-11-30

### Added
- **22 Providers:** Windows (`scoop`, `winget`, `choco`), macOS/Linux (`brew`, `apt`, `pacman`, `dnf`), JS/TS (`npm`, `pnpm`, `yarn`, `bun`, `deno`), Python (`uv`, `pip`), Rust (`cargo`), Go (`go`), .NET (`dotnet`), Ruby (`gem`), PHP (`composer`), Lua (`luarocks`), Dart (`dart`), and GitHub Releases (`github:owner/repo`).
- **Natural Commands & Aliases:** `blazy install` (`add`, `i`), `blazy uninstall` (`remove`, `rm`), `blazy outdated`, and multi-provider `blazy update *`.
- **Ephemeral Execution & Caching:** `blazy run <tool> [--keep <alias>]` and `blazy tool <alias>`.
- **Diagnostics & Fixes:** `blazy which <cmd> [--fix]` (dry-run `PATH` reorder) and `blazy audit [--fix]` (false-positive suppression + safe priority-based cleanup).
- **Preferences, Manifests & Lockfile:** `blazy config` (`init`, `show`, `prefer`), cross-OS `tools = [...]` in `blazy.toml`, `blazy sync --locked`, and `blazy.lock`.
- **AI & MCP Safety:** `blazy mcp` with cached provider detection and `apply_plan` defaulting to `dry_run = true`; `blazy skill --install <opencode|claude|cursor|antigravity>`.
- **Performance:** Single-pass `OnceLock` `PATH` index, `PATH`-only fast detection for non-`doctor` commands, per-provider timeouts (`gem = 90s`), and ANSI-stripped `scoop` parsing.

## [0.1.0] - 2026-11-29

### Added
- Initial release with unified `Provider` trait, Windows + dev toolchain adapters, `--json` / `--ndjson` output, `blazy plan`, `history`/`undo`, and `blazy mcp` stdio server.
