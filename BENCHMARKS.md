# Benchmarks

Measured on the release binary (`target/release/blazy.exe`) built with `opt-level = "z"`, `lto = "thin"`, `strip = true`, `codegen-units = 1`, and `panic = "abort"`.

## Test Environment

| Property | Value |
| --- | --- |
| **Version** | `blazy 0.3.4` |
| **Release Binary Size** | `1,638,400` bytes (`1.56 MiB`) |
| **OS** | Microsoft Windows 11 Home Single Language |
| **CPU** | 13th Gen Intel(R) Core(TM) i5-13420H |
| **RAM** | 15.6 GB |
| **Rust Toolchain** | `rustc 1.100.1 (2026-11-25)` |

## Methodology

- Each command was run against `target/release/blazy.exe` with 1 unmeasured warmup run followed by `N` timed runs using PowerShell `System.Diagnostics.Stopwatch`.
- All numbers below are wall-clock process execution times (process spawn + execution + exit).

## Before vs After (`v0.3.2` vs `v0.3.4`)

| Command | Before (`v0.3.2`) | After (`v0.3.4`) | Speedup |
| --- | ---: | ---: | ---: |
| `blazy --json plan install github:sharkdp/fd` | 980.66 ms | **30.91 ms** | **31.7x faster** |
| `blazy --json inspect rg` | 994.21 ms | **109.12 ms** | **9.1x faster** |
| `blazy --json list --in cargo` | 1169.75 ms | **201.46 ms** | **5.8x faster** |
| `blazy --json install ripgrep --dry-run` | 1039.37 ms | **252.39 ms** | **4.1x faster** |
| `blazy --json list --in scoop` | 5777.15 ms | **4692.39 ms** | **1.23x faster** |
| `blazy --json doctor` | 3912.53 ms | **3451.30 ms** | **1.13x faster** |

## Full `v0.3.4` Results

### CLI Startup & Zero-Network Planning

| Command | Runs | Min | Median | Avg | Max | Notes |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `blazy --help` | 15 | 18.52 ms | **19.50 ms** | 20.81 ms | 33.27 ms | CLI parse + help render |
| `blazy --version` | 15 | 18.71 ms | **20.24 ms** | 20.45 ms | 24.36 ms | CLI startup |
| `blazy --json env` | 10 | 20.97 ms | **23.32 ms** | 23.80 ms | 28.97 ms | Project marker & local bin scan |
| `blazy --json plan install github:sharkdp/fd` | 10 | 27.56 ms | **30.91 ms** | 30.20 ms | 33.82 ms | Direct `PATH` probe + deterministic plan |
| `blazy completions powershell` | 10 | 29.58 ms | **30.92 ms** | 31.14 ms | 33.35 ms | Full `clap_complete` script generation |
| `blazy --json inspect rg` | 10 | 91.03 ms | **109.12 ms** | 119.14 ms | 223.02 ms | Catalog lookup + `DirEntry::file_type()` `PATH` scan + plan |
| `blazy --json install ripgrep --dry-run` | 10 | 233.50 ms | **252.39 ms** | 253.01 ms | 286.84 ms | Catalog-scoped probing (~20.6x faster than `scoop search` at 5.20 s) |

### Live Provider Subprocess Commands

These commands invoke external package managers concurrently via `tokio::task::JoinSet`:

| Command | Runs | Min | Median | Avg | Max | Notes |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `blazy --json list --in cargo` | 3 | 182.62 ms | **201.46 ms** | 198.80 ms | 212.33 ms | Targeted `cargo` probe + `cargo install --list` |
| `blazy --json doctor` | 3 | 3290.63 ms | **3451.30 ms** | 3425.97 ms | 3535.99 ms | Parallel `--version` probe across all 28 providers |
| `blazy --json list --in scoop` | 3 | 4422.44 ms | **4692.39 ms** | 4759.29 ms | 5163.04 ms | Dominated by PowerShell `scoop list` subprocess |
| `blazy --json search ripgrep --in scoop` | 3 | 5089.69 ms | **5195.00 ms** | 5217.99 ms | 5369.27 ms | Dominated by PowerShell `scoop search` subprocess |

## Reproduce Locally

```powershell
cargo build --release --locked
$exe = ".\target\release\blazy.exe"
Measure-Command { & $exe --version }
Measure-Command { & $exe --json plan install github:sharkdp/fd }
Measure-Command { & $exe --json inspect rg }
Measure-Command { & $exe --json install ripgrep --dry-run }
Measure-Command { & $exe --json doctor }
```
