# Changelog

All notable changes to `blazy` are documented in this file.

## [1.4.0] - 2026-12-18

### Added
- **13-Tool MCP Server (`blazy mcp`):** Added `audit_cve`, `lang_status`, `lang_setup` (defaults to `dry_run: true`), and `checkpoint_save` tools.
- **Opt-In Full-Screen TUI (`--features tui`):** Added a `ratatui` + `crossterm` dashboard behind the optional `tui` Cargo feature (`cargo install blazy --features tui`), keeping the default binary minimal.
- **JSON Mode for `[[custom_providers]]`:** Added `format = "json"` to `CustomProviderConfig` for structured `search`, `list`, and `outdated` output.

## [1.3.0] - 2026-12-18

### Added
- **Unix GitHub Release Progress Bar & SHA256 Verification:** `github:` installs on Linux/macOS now show `curl -fL#` download progress and verify `SHA256SUMS` when published (matching Windows), plus spinner on `blazy catalog update`.
- **Full `[[custom_providers]]` Execution:** Custom providers in `config.toml` now execute during `blazy search`, `blazy list`, and `blazy outdated` in addition to `install`/`uninstall`/`update`.
- **Auto-Activating Shell Hook (`blazy shell-hook <pwsh|bash|zsh>`):** Generates `cd`/prompt hooks that auto-run `blazy env` in project directories.
- **Natural-Language Planner (`blazy ask "<prompt>" [--dry-run]`):** Matches natural-language tool requests against the 4,208-tool catalog and generates/runs `ExecutionPlan`s.
- **1-Command Machine Setup (`blazy setup <gist-or-file> [--dry-run]`):** Pulls a Gist (or local `blazy.toml`) and runs `blazy sync` in one step.
- **Upgraded `blazy ui`:** Added `[8] Ask Natural Language` and `[9] Warm Status Cache`.

## [1.2.0] - 2026-12-18

### Added
- **Live Progress Bar (`ProgressBar`):** Added `[#####-----] N/M (%)` loading & progress bars for `blazy update *` and `blazy sync` on interactive terminals.
- **Instant Status Cache (`blazy cache warm|status|clear` + `--cached`):** Cache `doctor` and `outdated` snapshots to `~/.config/blazy/status_cache.json` for sub-30ms `--cached` queries.
- **Enterprise Policy (`blazy-policy.toml`) & Extended `[[custom_providers]]`:** Enforce `denied_providers`, `allowed_providers`, and `block_elevation` org-wide; added `search`, `list`, and `outdated` template fields to `CustomProviderConfig`.
- **Upgraded `blazy ui` Dashboard:** Interactive selective outdated updates (`a` or item index), language toolchains (`[6]`), and live CVE scan (`[7]`).
- **Web Catalog & Stack Builder (`web/index.html`):** Zero-dependency `blazy.dev` web UI for searching 4,200+ tools and generating `blazy.toml` stacks.

## [1.1.1] - 2026-12-15

### Added
- **`blazy checkpoint restore <name>`:** Complete the checkpoint/rollback workflow by restoring from saved `.toml` snapshots (with `--dry-run`).
- **OSV.dev Parser & Unit Tests:** Extracted `parse_osv_batch_response` with unit test coverage.

### Changed
- **Sub-100ms Catalog Install Plans:** `resolve_and_plan` now stops probing once the highest-priority available catalog provider is found.
- **Modular `src/commands/` Architecture:** Split `src/commands.rs` into `commands/mod.rs`, `commands/cve.rs`, and `commands/ops.rs`.
- **Updated Dependencies:** Updated yanked `serde` and `pin-project-lite` versions in `Cargo.lock`.

## [1.1.0] - 2026-12-15

### Added
- **Polyglot Language Project Engine (`blazy lang status` / `blazy lang setup`):** Inspect all language package managers and auto-detect/bootstrap project manifests (`Cargo.toml`, `package.json`, `pnpm-lock.yaml`, `bun.lock`, `pyproject.toml`, `requirements.txt`, `go.mod`, `Gemfile`, `composer.json`, `pubspec.yaml`, `deno.json`, `dune-project`, `vcpkg.json`).
- **Live CVE Scanner (`blazy audit --cve`):** Batch-queries `api.osv.dev` across installed language packages (`crates.io`, `npm`, `PyPI`, `Go`, `RubyGems`, `Packagist`, `NuGet`, `Pub`) and prints actionable `blazy update` fix commands.
- **Container & Devcontainer Export (`blazy export --dockerfile`, `--devcontainer`):** Generate reproducible `Dockerfile` and `.devcontainer/devcontainer.json` setups from `blazy.toml`.
- **Cross-OS Migration (`blazy migrate --to <windows|macos|linux>`):** Translate your current environment or `blazy.toml` to target OS equivalents via the catalog.
- **Cloud Gist Sync (`blazy cloud push` / `pull`):** Back up and restore `blazy.toml` via private GitHub Gists (`gh`).
- **Environment Checkpoints (`blazy checkpoint save` / `list`):** Save pinned snapshots of installed packages before bulk updates.
- **Homebrew Cross-Mapping in `catalog-sync.yml`:** Weekly catalog sync now also cross-maps Homebrew Formulae from `formulae.brew.sh`.

## [1.0.0] - 2026-12-01

### Stability
- **CLI & JSON Freeze (`v1.0.0`):** Committed to Semantic Versioning across `1.x` for all CLI subcommands, global flags, `--json` `schema_version: "1.0"` envelopes, and exit codes.

### Added
- **5-Minute Quickstart & Visual Architecture Guide:** Added `docs/quickstart.md` and `docs/architecture.md` (with Mermaid routing-layer diagram).
- **TTY Progress Spinner & Actionable Error Hints:** Added non-intrusive `stderr` spinner for interactive `doctor`, `search`, `list`, `outdated`, and `update *`, plus `fix:` remediation hints for timeouts, elevation, policy denials, missing managers, and conflicts.

### Changed
- **Faster `PATH` & OS Detection:** Filtered `build_path_index()` on Windows by `PATHEXT` before allocating paths and skipped non-native OS managers in `detect_fast()` / `detect()`.

## [0.4.2] - 2026-12-01

### Fixed
- **GitHub Release Workflow (`.github/workflows/release.yml`):** Removed invalid `secrets.*` reference in step `if:` condition so multi-platform GitHub Releases build and publish properly.

## [0.4.1] - 2026-12-01

### Fixed
- **`blazy update *` (`bun update -g`):** Treat `bun update -g` returning `No package.json, so nothing to update` as a clean no-op instead of failing `blazy update *`.
- **`blazy update *` (`gem update`):** Pass `--no-document` to `gem install` and `gem update` to prevent 300s `rdoc`/`ri` doc-generation timeouts.

### Added
- **Executable `[[custom_providers]]` Plans:** `blazy install <custom>:<pkg>`, `uninstall`, `update`, and `plan` now resolve and execute templates defined in `config.toml`.
- **CycloneDX 1.5 SBOM Export (`blazy export --sbom`):** Export installed packages across all detected managers into `blazy.cdx.json`.
- **Automated Catalog Sync (`.github/workflows/catalog-sync.yml`):** Weekly workflow keeping `catalog.json` up to date.

## [0.4.0] - 2026-12-01

### Added
- **4,208-Tool Embedded & Syncable Catalog (`catalog.json`):** Expanded the catalog to 4,208 verified tools (including 38 curated multi-OS mappings + full Scoop `main` & `extras` coverage), embedded into `blazy` and served by `blazy catalog list` and `blazy install <tool>`.
- **34 Total Package Managers (+6 Language Managers):** Added `pipx` (Python CLI), `cabal` (Haskell), `opam` (OCaml), `nimble` (Nim), `cpanm` (Perl), and `vcpkg` (C/C++).

## [0.3.5] - 2026-12-01

### Added
- **GitHub Action (`.github/actions/setup-blazy/action.yml`):** Composite CI action for Linux, macOS, and Windows with optional `blazy sync --locked`.
- **Expanded Built-In Catalog (38 Tools):** Added `kubectl`, `terraform`, `helm`, `eza`, `btop`, `delta`, `hyperfine`, `tokei`, `sqlite`, `yt-dlp`, `pandoc`, and `yq`.
- **Starter Presets (`blazy init --preset <minimal|rust|python|web|devops>`):** One-command tailored `blazy.toml` generation.
- **Cross-OS Migration (`blazy export --portable`):** Maps installed catalog tools to canonical cross-OS names in `tools` for machine-to-machine migration.
- **Custom Providers in `config.toml`:** Added `[[custom_providers]]` schema (`name`, `executable`, `install`, `uninstall`, `update`) with `blazy doctor` PATH status reporting.

### Fixed
- Updated `llms.txt` MCP tool count to 9 (`inspect_package` included).

## [0.3.4] - 2026-12-01

### Changed
- **Zero-Syscall `DirEntry::file_type()` in `build_path_index`:** Uses `WIN32_FIND_DATA` file type metadata instead of issuing extra `stat` calls across `PATH` directories (cutting `blazy inspect rg` from **994.21 ms** to **109.12 ms** — **9.1x faster**).
- **Catalog-Scoped Probing in `resolve_and_plan`:** When resolving a catalog-matched package (`blazy install ripgrep`), probes only the catalog-mapped providers instead of all 28 providers (cutting `blazy install ripgrep --dry-run` from **1039.37 ms** to **252.39 ms** — **4.1x faster**).
- **Zero-Allocation `probe_executable_direct`:** Reuses a single `String` buffer when probing `PATHEXT` extensions on Windows.
- **Warning-Free Manifest:** Removed redundant `package.homepage` in `Cargo.toml` so `cargo` builds with 0 warnings.

## [0.3.3] - 2026-12-01

### Changed
- **Direct `PATH` Probing (`find_executable`):** Avoids full `PATH` directory enumeration unless `find_all_executables` is needed (`doctor`/`inspect`), cutting `plan install github:sharkdp/fd` from **980.66 ms** to **28.38 ms** (34.5x faster) and `list --in cargo` from **1169.75 ms** to **168.28 ms** (6.95x faster).
- **Targeted Provider Detection:** `eligible_providers`, `plan_update_all`, and `resolve_and_plan` now probe only the requested/explicit providers instead of all 28 when `--in` or `--provider` / `provider:pkg` is specified.
- **Zero-Clone O(1) Dynamic Catalog & Zero-Alloc Filtering:** Merged `CATALOG` and `user_catalog()` into `ALL_DYNAMIC_CATALOG`, replaced heap-allocating `.to_ascii_lowercase()`/`to_lowercase()` calls in sorting/scoring/filtering with zero-allocation ASCII comparators, and added `BENCHMARKS.md`.

### Added
- **`blazy outdated --filter` (`-f`) & `blazy list --filter` (`-f`):** Case-insensitive substring filtering across package names and IDs.
- **Global `--timeout <SECS>` & `blazy info` alias:** Per-command query timeout override and `info` alias for `inspect`.

## [0.3.2] - 2026-11-30

### Added
- **`blazy self-update`:** Check for or install the latest `blazy` release (`--check`, `--dry-run`, `--json`) across Scoop, Cargo, Homebrew, and GitHub installer scripts.
- **`blazy upgrade` alias:** Added `upgrade` as an alias for `blazy update`.
- **Per-Provider Breakdown:** `blazy list` and `blazy outdated` now display per-provider package counts in their summary lines.
- **MCP `inspect_package` Tool:** Added `inspect_package` to the MCP server (now 9 tools total).

### Changed
- **Performance & Size:** Added `OnceLock<HashMap<...>>` `CATALOG_INDEX` for O(1) catalog lookups, `#[derive(Clone)]` on `ProviderRegistry` with `Arc<Vec<...>>` for zero-alloc parallel task cloning, `opt-level = "s"` release optimization, and skipped providers without list support in `list_all`.
- **Cleanup:** Removed unused `candidates_from_catalog()`.

## [0.3.1] - 2026-11-30

### Fixed
- Removed duplicate `run_interactive_ui` definition in `src/commands.rs` and silenced unused warning in `src/catalog.rs`.

## [0.3.0] - 2026-11-30

### Added
- **Parallel Execution:** `blazy update *` and `blazy sync` now run independent provider operations concurrently via `JoinSet`.
- **Dynamic Catalog & Inspection:** Added `catalog.json` runtime loading (`~/.config/blazy/catalog.json`) and `blazy inspect <pkg>` pre-install diagnostics.
- **28 Providers:** Added Alpine Linux `apk` and openSUSE `zypper` with parser unit tests.
- **Project Environment & Interactive Dashboard:** Added `blazy env [--shell pwsh|bash|zsh]` and interactive `blazy ui`.
- **Zero-Install MCP Launcher:** Added `packages/blazy-mcp` (`npx -y blazy-mcp`) and automated Scoop/Homebrew sync in `release.yml`.

## [0.2.5] - 2026-11-30

### Added
- **Provider-First CLI Shorthand:** `blazy <provider> <install|uninstall|update|search|list|outdated|plan> ...` (e.g. `blazy scoop install ripgrep`, `blazy cargo search bat`).
- **Codex & Agent Distribution:** Added `codex` to `blazy skill --install`, coding-agent MCP/skill setup guides in `README.md`, and live Scoop (`Yash-K-Jagani/scoop-blazy`) and Homebrew (`Yash-K-Jagani/homebrew-blazy`) repositories.

## [0.2.4] - 2026-11-30

### Fixed
- **MCP Structured Errors:** `mcp` tool errors now return JSON payloads (`ok: false`, `error: { code, message, remediation }`) instead of plain text strings.
- **Tighter Search Filtering:** Unrestricted `blazy search` and MCP `search_packages` filter out low-confidence non-matching results unless `--all` is passed.
- **Docs Consistency:** Fixed remaining `"22"` provider count references in `README.md` and `docs/commands.md`, and added a regression test in `tests/cli_integration.rs`.

## [0.2.3] - 2026-11-30

### Fixed
- **Scoop `WARN` Bug:** `scoop search` returning `WARN  No matches found.` is no longer parsed as a real package; missing targets now fail cleanly with `PACKAGE_NOT_FOUND`.
- **Search & MCP Context Control:** Added `--limit <N>` (default `20`) and `--all` to `blazy search`, and capped MCP `search_packages` to 20 results by default.
- **GitHub Provider & UX Polish:** Added SHA256 verification to `github:` Windows plans, aligned `blazy run --keep` hint with `blazy tool`, and documented `check_outdated` fields + `history` scope.

## [0.2.2] - 2026-11-30

### Added
- **4 New Providers (26 total):** `nix`, `mise`, `flatpak`, and `snap` with search/list/plan support and parser tests.
- **Global `--quiet` (`-q`) Flag:** Suppresses informational warnings in human output mode.
- **Tests & Docs:** Added `composer`/`luarocks` parser helpers + tests in `src/providers/lang.rs`, expanded `docs/mcp.md` with JSON-RPC examples for all 8 MCP tools, and set `homepage` in `Cargo.toml`.

## [0.2.1] - 2026-11-30

### Added
- **CLI & MCP:** `blazy tool <alias>`, `blazy doctor --check`, `blazy skill --install <opencode|claude|cursor|antigravity>`, `--no-color`, `blazy which --fix --apply -y`, and MCP `apply_plan` defaulting to `dry_run: true`.
- **Integration & Parser Tests:** Added `tests/cli_integration.rs` (including `--json doctor` 22-provider schema contract) and expanded unit tests in `scoop.rs`, `choco.rs`, `node.rs`, and `python.rs`.
- **Release & Docs:** `SHA256SUMS.txt` generation and verification in `install.ps1`, `install.sh`, `llms.txt`, `docs/commands.md`, `docs/mcp.md`, `SECURITY.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, and Winget/Homebrew packaging.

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
