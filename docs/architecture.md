# How `blazy` Thinks

`blazy` is a **routing and planning layer** on top of your existing 34 OS and language package managers. It never replaces `scoop`, `brew`, `apt`, `cargo`, or `uv`—it picks the safest, fastest route to the right one.

## Routing Layer Overview

```mermaid
flowchart TD
    A["CLI Input: blazy [flags] &lt;args&gt;"] --> B["Shorthand Normalizer"]
    B -->|"blazy scoop install rg"| C["Explicit Provider: scoop"]
    B -->|"blazy install rg"| D{"Contains provider:pkg or --provider?"}
    D -->|Yes| E{"Built-in ProviderId or custom_providers?"}
    E -->|Built-in| F["Targeted detect_fast() on 1 provider"]
    E -->|Custom| G["Render [[custom_providers]] template from config.toml"]
    D -->|No| H["O(1) Catalog Lookup (4,208 tools)"]
    H -->|Hit| I["Sort mappings by provider_priority & filter denied_providers"]
    I --> J["Probe OS-relevant mapped providers via direct PATH stat"]
    H -->|Miss| K["Parallel search_all() across available providers"]
    K --> L["Score & filter candidates (zero-alloc ASCII matcher)"]
    F --> M["ExecutionPlan"]
    G --> M
    J --> M
    L --> M
    M --> N{"Policy & Safety Gate"}
    N -->|"requires_elevation && !allow_elevation"| O["Block with actionable fix hint"]
    N -->|"--dry-run"| P["Print Plan / JSON without mutating"]
    N -->|Approved| Q["Execute subprocess -> Record history.jsonl & blazy.lock"]
```

## Why It Stays Fast

1. **Direct `PATH` Probing (`find_executable`)**: Instead of reading every file in `C:\Windows\System32` on startup, `blazy` probes `PATH` directories directly with `PATHEXT` and caches results in memory (`OnceLock` + `EXEC_CACHE`).
2. **OS-Aware Skipping (`is_os_relevant`)**: On Windows, `blazy` skips Linux/macOS-only OS managers (`apt`, `pacman`, `dnf`, `apk`, `zypper`, `snap`, `flatpak`, `brew`) during fast detection; on Unix, it skips Windows-only managers (`scoop`, `winget`, `choco`).
3. **O(1) Merged Catalog (`ALL_DYNAMIC_CATALOG`)**: Merges `~/.config/blazy/catalog.json` (user overrides), 38 curated multi-OS mappings, and 4,208 embedded tools into a single `OnceLock<HashMap>` on first lookup.
4. **Concurrent `JoinSet` Execution**: `doctor`, `search`, `list`, `outdated`, `update *`, and `sync` run independent provider subprocesses concurrently.

## Safety Guarantees

- **No silent elevation**: Providers that may trigger UAC/`sudo` (`winget`, `choco`, `apt`, `pacman`, `dnf`) are blocked by default unless `--allow-elevation` or `allow_elevation = true` is set.
- **No shell interpolation**: Commands execute directly with explicit `program` + `args` arrays.
- **Frozen JSON Contract (`schema_version: "1.0"`)**: Every `--json` response uses a stable `{ schema_version, ok, data | error, warnings }` envelope.
