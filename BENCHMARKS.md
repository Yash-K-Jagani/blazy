# Benchmarks

Measured on the release binary (`target/release/blazy.exe`) built with `opt-level = "z"`, `lto = "thin"`, `strip = true`, `codegen-units = 1`, and `panic = "abort"`.

## Test Environment

| Property | Value |
| --- | --- |
| **Version** | `blazy 0.3.2` |
| **Release Binary Size** | `1,633,280` bytes (`1.56 MiB`) |
| **OS** | Microsoft Windows 11 Home Single Language |
| **CPU** | 13th Gen Intel(R) Core(TM) i5-13420H |
| **RAM** | 15.6 GB |
| **Rust Toolchain** | `rustc 1.100.1 (2026-11-25)` |

## Methodology

- Each command was run against `target/release/blazy.exe` with 1 unmeasured warmup run followed by `N` timed runs using PowerShell `System.Diagnostics.Stopwatch`.
- All numbers below are wall-clock process execution times (process spawn + execution + exit).

## Results

### CLI Startup & Zero-Provider Commands

| Command | Runs | Min | Median | Avg | Max | Notes |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `blazy --help` | 15 | 17.65 ms | **18.37 ms** | 18.71 ms | 20.51 ms | CLI parse + help render |
| `blazy --version` | 15 | 19.14 ms | **22.83 ms** | 23.98 ms | 37.55 ms | CLI startup |
| `blazy --json env` | 10 | 18.68 ms | **24.93 ms** | 34.80 ms | 125.97 ms | Project marker & local bin scan |
| `blazy completions powershell` | 10 | 26.76 ms | **29.89 ms** | 30.70 ms | 40.53 ms | Full `clap_complete` script generation |

### Catalog & PATH-Indexed Planning (Zero-Network)

These commands scan `PATH` once into an in-memory `OnceLock` index and resolve cross-ecosystem aliases via an O(1) `OnceLock<HashMap>` catalog index without spawning external package managers:

| Command | Runs | Min | Median | Avg | Max | Notes |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `blazy --json plan install github:sharkdp/fd` | 10 | 927.14 ms | **980.66 ms** | 984.29 ms | 1133.32 ms | Deterministic GitHub release plan |
| `blazy --json inspect rg` | 10 | 901.53 ms | **994.21 ms** | 981.96 ms | 1074.05 ms | Catalog lookup + `PATH` shadowing + plan |
| `blazy --json install ripgrep --dry-run` | 10 | 969.49 ms | **1039.37 ms** | 1041.03 ms | 1145.07 ms | Instant catalog resolution vs ~5.59 s `scoop search` |

### Live Provider Subprocess Commands

These commands invoke external package managers concurrently via `tokio::task::JoinSet`:

| Command | Runs | Min | Median | Avg | Max | Notes |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `blazy --json list --in cargo` | 3 | 1068.73 ms | **1169.75 ms** | 1137.25 ms | 1173.27 ms | `PATH` index + `cargo install --list` |
| `blazy --json doctor` | 3 | 3711.01 ms | **3912.53 ms** | 3848.27 ms | 3921.27 ms | Parallel `--version` probe across all 28 providers |
| `blazy --json search ripgrep --in scoop` | 3 | 5518.19 ms | **5589.43 ms** | 5579.37 ms | 5630.50 ms | Dominated by PowerShell `scoop search` subprocess |
| `blazy --json list --in scoop` | 3 | 5471.10 ms | **5777.15 ms** | 5689.61 ms | 5820.58 ms | Dominated by PowerShell `scoop list` subprocess |

## Key Takeaways

1. **Compact single binary (`1.56 MiB`)**: No runtime dependencies, ~18–25 ms cold-to-warm startup for `--help`, `--version`, `env`, and `completions`.
2. **~5.4x faster resolution than live search**: `blazy install ripgrep --dry-run` resolves in **1.04 s** (0 network calls) compared to **5.59 s** for `scoop search ripgrep`.
3. **Parallel 28-provider health check**: `blazy doctor` probes all 28 package managers concurrently in **3.91 s** median.

## Reproduce Locally

```powershell
cargo build --release --locked
$exe = ".\target\release\blazy.exe"
Measure-Command { & $exe --version }
Measure-Command { & $exe --json install ripgrep --dry-run }
Measure-Command { & $exe --json doctor }
```
