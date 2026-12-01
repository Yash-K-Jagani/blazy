# Benchmarks

Measured on the release binary (`target/release/blazy.exe`) built with `opt-level = "z"`, `lto = "thin"`, `strip = true`, `codegen-units = 1`, and `panic = "abort"`.

## Test Environment

| Property | Value |
| --- | --- |
| **Version** | `blazy 0.3.3` |
| **Release Binary Size** | `1,637,888` bytes (`1.56 MiB`) |
| **OS** | Microsoft Windows 11 Home Single Language |
| **CPU** | 13th Gen Intel(R) Core(TM) i5-13420H |
| **RAM** | 15.6 GB |
| **Rust Toolchain** | `rustc 1.100.1 (2026-11-25)` |

## Methodology

- Each command was run against `target/release/blazy.exe` with 1 unmeasured warmup run followed by `N` timed runs using PowerShell `System.Diagnostics.Stopwatch`.
- All numbers below are wall-clock process execution times (process spawn + execution + exit).

## Results

### CLI Startup & Zero-Network Planning

| Command | Runs | Min | Median | Avg | Max | Notes |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `blazy --version` | 15 | 18.09 ms | **18.82 ms** | 19.36 ms | 21.16 ms | CLI startup |
| `blazy --help` | 15 | 18.23 ms | **20.28 ms** | 29.19 ms | 136.56 ms | CLI parse + help render |
| `blazy --json env` | 10 | 20.96 ms | **22.88 ms** | 24.40 ms | 33.37 ms | Project marker & local bin scan |
| `blazy --json plan install github:sharkdp/fd` | 10 | 26.95 ms | **28.38 ms** | 29.17 ms | 32.35 ms | Direct `PATH` probe + deterministic plan (**34.5x** faster than v0.3.2's 980.66 ms) |
| `blazy completions powershell` | 10 | 29.04 ms | **30.53 ms** | 31.56 ms | 38.51 ms | Full `clap_complete` script generation |
| `blazy --json install ripgrep --dry-run` | 10 | 655.27 ms | **736.87 ms** | 719.12 ms | 786.49 ms | Instant catalog resolution vs ~5.34 s `scoop search` |
| `blazy --json inspect rg` | 10 | 913.92 ms | **979.33 ms** | 993.20 ms | 1236.64 ms | Catalog lookup + full `PATH` shadowing check + plan |

### Live Provider Subprocess Commands

These commands invoke external package managers concurrently via `tokio::task::JoinSet`:

| Command | Runs | Min | Median | Avg | Max | Notes |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `blazy --json list --in cargo` | 3 | 164.11 ms | **168.28 ms** | 172.33 ms | 184.62 ms | Targeted `cargo` probe + `cargo install --list` (**6.95x** faster than v0.3.2's 1169.75 ms) |
| `blazy --json doctor` | 3 | 3035.03 ms | **3042.93 ms** | 3051.90 ms | 3077.73 ms | Parallel `--version` probe across all 28 providers |
| `blazy --json list --in scoop` | 3 | 4760.91 ms | **4793.24 ms** | 4920.81 ms | 5208.30 ms | Dominated by PowerShell `scoop list` subprocess |
| `blazy --json search ripgrep --in scoop` | 3 | 4645.75 ms | **5341.77 ms** | 5197.92 ms | 5606.25 ms | Dominated by PowerShell `scoop search` subprocess |

## Key Takeaways

1. **Compact single binary (`1.56 MiB`)**: No runtime dependencies, ~18–23 ms startup for `--version`, `--help`, and `env`.
2. **28 ms explicit plans**: Direct `PATH` probing and targeted provider detection make explicit plans (`github:sharkdp/fd`) **34.5x faster** than full `PATH` enumeration.
3. **~7.2x faster than live search**: `blazy install ripgrep --dry-run` resolves in **0.74 s** (0 network calls) compared to **5.34 s** for `scoop search ripgrep`.
4. **Parallel 28-provider health check**: `blazy doctor` probes all 28 package managers concurrently in **3.04 s** median.

## Reproduce Locally

```powershell
cargo build --release --locked
$exe = ".\target\release\blazy.exe"
Measure-Command { & $exe --version }
Measure-Command { & $exe --json plan install github:sharkdp/fd }
Measure-Command { & $exe --json install ripgrep --dry-run }
Measure-Command { & $exe --json doctor }
```
