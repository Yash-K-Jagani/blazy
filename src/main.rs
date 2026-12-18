mod bootstrap;
mod catalog;
mod cli;
mod commands;
mod config;
mod diagnostics;
mod history;
mod lockfile;
mod manifest;
mod mcp;
mod model;
mod output;
mod providers;
mod runner;

use crate::cli::{CatalogAction, Cli, Commands, EnvShell, SkillClient};
use crate::commands::{
    agent_skill_markdown, confirm_prompt, emit_error, handle_config_command, print_doctor_summary,
    run_mutating_action, run_sync, run_update_all, suggest_remediation,
};
use crate::config::BlazyConfig;
use crate::manifest::Manifest;
use crate::model::ActionKind;
use crate::output::{
    print_doctor_human, print_json_ok, print_list_human, print_outdated_human, print_plan_human,
    print_result_human, print_search_human, set_no_color, set_quiet, stdin_is_tty,
};
use crate::providers::ProviderRegistry;
use clap::{CommandFactory, Parser};
use std::io;
use std::process::ExitCode;

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let raw_args: Vec<String> = std::env::args().collect();
    let normalized = normalize_provider_shorthand(raw_args);
    let cli = Cli::parse_from(normalized);
    set_no_color(cli.no_color);
    set_quiet(cli.quiet);
    let (mut config, config_warnings) = BlazyConfig::load();
    if let Some(secs) = cli.timeout {
        config.query_timeout_secs = secs.max(1);
    }
    let registry = ProviderRegistry::new();

    match cli.command {
        Commands::Mcp => {
            if let Err(err) = mcp::run_stdio_server(registry, config).await {
                eprintln!("blazy mcp error: {err}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Commands::Doctor { check, cached } => {
            let mut warnings = config_warnings;
            let statuses = if cached {
                if let Some(c) = commands::StatusCache::load() {
                    c.doctor
                } else {
                    warnings.push("status cache not found; running live doctor probe".to_string());
                    let spinner = output::Spinner::start(!cli.json && !cli.ndjson, "Probing 34 package managers");
                    let s = registry.detect_all().await;
                    spinner.finish().await;
                    s
                }
            } else {
                let spinner = output::Spinner::start(!cli.json && !cli.ndjson, "Probing 34 package managers");
                let s = registry.detect_all().await;
                spinner.finish().await;
                s
            };
            let any_available = statuses.iter().any(|s| s.available);
            let mut has_shadowing = false;
            if cli.json {
                print_json_ok(statuses, warnings);
            } else {
                print_doctor_human(&statuses, &warnings);
                if !any_available {
                    println!("\nFix: No package managers found. Run `blazy bootstrap scoop` (Windows) or `blazy bootstrap brew` (macOS/Linux).");
                }
                has_shadowing = print_doctor_summary();
                if !config.custom_providers.is_empty() {
                    println!("\nCustom Providers (config.toml):");
                    for cp in &config.custom_providers {
                        let exe = cp.executable.as_deref().unwrap_or(&cp.name);
                        let found = providers::exec::find_executable(&[exe]).is_some();
                        println!(
                            "  - {} ({}): {}",
                            cp.name,
                            exe,
                            if found { "available" } else { "not on PATH" }
                        );
                    }
                }
            }
            if check && (!any_available || has_shadowing) {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }
        Commands::Search { query, r#in, limit, all } => {
            let spinner = output::Spinner::start(!cli.json && !cli.ndjson, "Searching providers");
            let (raw_candidates, mut warnings) = registry.search_all(&query, &r#in, &config).await;
            spinner.finish().await;
            let mut candidates = if all {
                raw_candidates
            } else {
                providers::filter_plausible_candidates(raw_candidates, &query)
            };
            let total_found = candidates.len();
            if !all && candidates.len() > limit {
                candidates.truncate(limit);
                warnings.push(format!(
                    "Showing top {limit} of {total_found} candidates (pass --all or --limit <N> to see more)"
                ));
            }
            warnings.extend(config_warnings);
            if cli.json {
                print_json_ok(candidates, warnings);
            } else {
                print_search_human(&candidates, &warnings);
            }
            ExitCode::SUCCESS
        }
        Commands::List { r#in, filter } => {
            let spinner = output::Spinner::start(!cli.json && !cli.ndjson, "Listing installed packages");
            let (mut packages, mut warnings) = registry.list_all(&r#in, &config).await;
            spinner.finish().await;
            if let Some(pat) = filter.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                packages.retain(|p| {
                    providers::contains_ascii_ci(&p.name, pat)
                        || providers::contains_ascii_ci(&p.id, pat)
                });
            }
            warnings.extend(config_warnings);
            if cli.json {
                print_json_ok(packages, warnings);
            } else {
                print_list_human(&packages, &warnings);
            }
            ExitCode::SUCCESS
        }
        Commands::Init { file, force, preset } => {
            let path = std::path::Path::new(&file);
            if path.exists() && !force {
                let msg = format!("manifest '{}' already exists (pass --force to overwrite)", path.display());
                emit_error(cli.json, "MANIFEST_EXISTS", &msg, None);
                return ExitCode::FAILURE;
            }
            let starter = match preset {
                Some(p) => Manifest::for_preset(p),
                None => Manifest::starter(),
            };
            match starter.save(path) {
                Ok(()) => {
                    if cli.json {
                        print_json_ok(serde_json::json!({ "file": file, "manifest": starter }), config_warnings);
                    } else {
                        println!("Created starter manifest at {file}");
                    }
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    emit_error(cli.json, "MANIFEST_WRITE_FAILED", &err, None);
                    ExitCode::FAILURE
                }
            }
        }
        Commands::Export { file, r#in, force, pin, portable, sbom, dockerfile, devcontainer } => {
            let out_file = if dockerfile && file == "blazy.toml" {
                "Dockerfile".to_string()
            } else if devcontainer && file == "blazy.toml" {
                ".devcontainer/devcontainer.json".to_string()
            } else if sbom && file == "blazy.toml" {
                "blazy.cdx.json".to_string()
            } else {
                file
            };
            let path = std::path::Path::new(&out_file);
            if path.exists() && !force {
                let msg = format!("manifest '{}' already exists (pass --force to overwrite)", path.display());
                emit_error(cli.json, "MANIFEST_EXISTS", &msg, None);
                return ExitCode::FAILURE;
            }
            if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
                let _ = std::fs::create_dir_all(parent);
            }
            if dockerfile {
                let content = Manifest::to_dockerfile();
                return match std::fs::write(path, content) {
                    Ok(()) => {
                        if cli.json {
                            print_json_ok(serde_json::json!({ "file": out_file, "format": "dockerfile" }), config_warnings);
                        } else {
                            println!("Exported Dockerfile to {out_file}");
                        }
                        ExitCode::SUCCESS
                    }
                    Err(err) => {
                        emit_error(cli.json, "MANIFEST_WRITE_FAILED", &format!("failed to write {out_file}: {err}"), None);
                        ExitCode::FAILURE
                    }
                };
            }
            if devcontainer {
                let rendered = serde_json::to_string_pretty(&Manifest::to_devcontainer_json()).unwrap_or_default();
                return match std::fs::write(path, rendered) {
                    Ok(()) => {
                        if cli.json {
                            print_json_ok(serde_json::json!({ "file": out_file, "format": "devcontainer" }), config_warnings);
                        } else {
                            println!("Exported devcontainer config to {out_file}");
                        }
                        ExitCode::SUCCESS
                    }
                    Err(err) => {
                        emit_error(cli.json, "MANIFEST_WRITE_FAILED", &format!("failed to write {out_file}: {err}"), None);
                        ExitCode::FAILURE
                    }
                };
            }
            let (installed, mut warnings) = registry.list_all(&r#in, &config).await;
            warnings.extend(config_warnings);
            if sbom {
                let bom = Manifest::to_cyclonedx_json(&installed);
                let rendered = serde_json::to_string_pretty(&bom).unwrap_or_else(|_| "{}".to_string());
                match std::fs::write(path, rendered) {
                    Ok(()) => {
                        if cli.json {
                            print_json_ok(serde_json::json!({ "file": out_file, "format": "cyclonedx-1.5", "exported_count": installed.len() }), warnings);
                        } else {
                            println!("Exported {} installed packages as CycloneDX SBOM to {out_file}", installed.len());
                        }
                        return ExitCode::SUCCESS;
                    }
                    Err(err) => {
                        emit_error(cli.json, "MANIFEST_WRITE_FAILED", &format!("failed to write SBOM {}: {err}", path.display()), None);
                        return ExitCode::FAILURE;
                    }
                }
            }
            let manifest = Manifest::from_installed_opts(&installed, pin, portable);
            match manifest.save(path) {
                Ok(()) => {
                    if cli.json {
                        print_json_ok(serde_json::json!({ "file": out_file, "exported_count": installed.len() }), warnings);
                    } else {
                        println!("Exported {} installed packages to {out_file}", installed.len());
                    }
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    emit_error(cli.json, "MANIFEST_WRITE_FAILED", &err, None);
                    ExitCode::FAILURE
                }
            }
        }
        Commands::Sync { file, dry_run, locked } => {
            run_sync(
                &file,
                dry_run,
                locked,
                cli.json,
                cli.yes,
                cli.allow_elevation,
                &config,
                config_warnings,
                &registry,
            )
            .await
        }
        Commands::History { limit } => {
            let path = history::default_history_path();
            match history::read_entries_from(&path, limit) {
                Ok(entries) => {
                    if cli.json {
                        print_json_ok(entries, config_warnings);
                    } else if entries.is_empty() {
                        println!("No history recorded yet ({}).", path.display());
                    } else {
                        println!("{:<8} {:<9} {:<24} {:<8} {}", "ACTION", "PROVIDER", "TARGET", "STATUS", "DURATION");
                        println!("{}", "-".repeat(66));
                        for e in entries {
                            let status = if e.success { "ok" } else { "failed" };
                            println!(
                                "{:<8} {:<9} {:<24} {:<8} {}ms",
                                e.action.to_string(),
                                e.provider.as_str(),
                                e.target,
                                status,
                                e.duration_ms
                            );
                        }
                    }
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    emit_error(cli.json, "HISTORY_READ_FAILED", &err, None);
                    ExitCode::FAILURE
                }
            }
        }
        Commands::Undo { dry_run } => {
            let path = history::default_history_path();
            let entries = match history::read_entries_from(&path, 50) {
                Ok(e) => e,
                Err(err) => {
                    emit_error(cli.json, "HISTORY_READ_FAILED", &err, None);
                    return ExitCode::FAILURE;
                }
            };
            let Some(last) = entries.into_iter().find(|e| e.success) else {
                emit_error(cli.json, "NOTHING_TO_UNDO", "no successful action found in history", None);
                return ExitCode::FAILURE;
            };
            let (inv_action, inv_target, inv_provider) = match last.inverse() {
                Ok(v) => v,
                Err(err) => {
                    emit_error(cli.json, "UNDO_NOT_SUPPORTED", &err, None);
                    return ExitCode::FAILURE;
                }
            };
            run_mutating_action(
                inv_action,
                &inv_target,
                Some(inv_provider),
                dry_run,
                cli.json,
                cli.ndjson,
                cli.yes,
                cli.allow_elevation,
                &config,
                config_warnings,
                &registry,
            )
            .await
        }
        Commands::Skill { out, install } => {
            let skill_md = agent_skill_markdown();
            if let Some(client) = install {
                let home = std::env::var_os("USERPROFILE")
                    .or_else(|| std::env::var_os("HOME"))
                    .map(std::path::PathBuf::from)
                    .unwrap_or_else(|| std::path::PathBuf::from("."));
                let dest = match client {
                    SkillClient::Codex => home.join(".codex").join("skills").join("blazy").join("SKILL.md"),
                    SkillClient::Opencode => home.join(".config").join("opencode").join("skills").join("blazy").join("SKILL.md"),
                    SkillClient::Claude => home.join(".claude").join("skills").join("blazy").join("SKILL.md"),
                    SkillClient::Cursor => home.join(".cursor").join("skills").join("blazy").join("SKILL.md"),
                    SkillClient::Antigravity => home.join(".gemini").join("antigravity").join("skills").join("blazy").join("SKILL.md"),
                };
                if let Some(parent) = dest.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Err(err) = std::fs::write(&dest, skill_md) {
                    emit_error(cli.json, "SKILL_INSTALL_FAILED", &err.to_string(), None);
                    return ExitCode::FAILURE;
                }
                if cli.json {
                    print_json_ok(serde_json::json!({ "installed": dest.display().to_string() }), config_warnings);
                } else {
                    println!("Installed blazy skill to {}", dest.display());
                }
            } else if let Some(path) = out {
                if let Err(err) = std::fs::write(&path, skill_md) {
                    emit_error(cli.json, "SKILL_WRITE_FAILED", &err.to_string(), None);
                    return ExitCode::FAILURE;
                }
                if cli.json {
                    print_json_ok(serde_json::json!({ "file": path }), config_warnings);
                } else {
                    println!("Wrote AI agent skill to {path}");
                }
            } else if cli.json {
                print_json_ok(serde_json::json!({ "skill": skill_md }), config_warnings);
            } else {
                print!("{skill_md}");
            }
            ExitCode::SUCCESS
        }
        Commands::Which { command, fix, apply } => {
            let report = diagnostics::inspect_which(&command);
            if cli.json {
                print_json_ok(report, config_warnings);
            } else if report.matches.is_empty() {
                println!("'{}' was not found on PATH.", report.command);
            } else {
                println!("PATH resolution for '{}':", report.command);
                for m in &report.matches {
                    let status = if m.active { "active  " } else { "shadowed" };
                    let owner = m.likely_provider.as_deref().unwrap_or("unknown");
                    println!("  [{status}] ({owner}) {}", m.path);
                }
                if report.has_shadowing {
                    println!("\nwarning: multiple installations found on PATH; the first [active] binary wins.");
                    if fix {
                        let dirs: Vec<String> = report
                            .matches
                            .iter()
                            .filter_map(|m| {
                                std::path::Path::new(&m.path)
                                    .parent()
                                    .map(|p| p.display().to_string())
                            })
                            .collect();
                        if let Some(primary) = dirs.first() {
                            let shadowed: Vec<&str> = dirs.iter().skip(1).map(String::as_str).collect();
                            println!("\nDry-run PATH fix (keep '{primary}', remove shadowed dirs):");
                            if cfg!(windows) {
                                let ps_cmd = format!(
                                    "$env:PATH = (\"{primary};\" + (($env:PATH -split ';' | Where-Object {{ $_ -notin @({}) }}) -join ';'))",
                                    shadowed.iter().map(|d| format!("'{d}'")).collect::<Vec<_>>().join(", ")
                                );
                                println!("  {ps_cmd}");
                                if apply {
                                    if !cli.yes {
                                        println!("\nRefusing to modify User PATH without `-y` / `--yes`.");
                                    } else {
                                        let set_user_ps = format!(
                                            "$cur = [Environment]::GetEnvironmentVariable('Path', 'User'); \
$parts = ($cur -split ';') | Where-Object {{ $_ -and $_ -notin @({}) }}; \
$newPath = (@('{primary}') + $parts) -join ';'; \
[Environment]::SetEnvironmentVariable('Path', $newPath, 'User'); \
Write-Output 'Updated User PATH (open a new shell to take effect).'",
                                            shadowed.iter().map(|d| format!("'{d}'")).collect::<Vec<_>>().join(", ")
                                        );
                                        match providers::exec::run_command(
                                            "powershell.exe",
                                            &["-NoProfile".into(), "-Command".into(), set_user_ps],
                                            10,
                                        )
                                        .await
                                        {
                                            Ok(out) if out.success() => println!("{}", out.stdout.trim()),
                                            Ok(out) => eprintln!("error: {}", out.stderr.trim()),
                                            Err(err) => eprintln!("error: {err}"),
                                        }
                                    }
                                }
                            } else {
                                println!(
                                    "  export PATH=\"{primary}:$(echo \"$PATH\" | tr ':' '\\n' | grep -vxF -e {} | paste -sd: -)\"",
                                    shadowed.iter().map(|d| format!("'{d}'")).collect::<Vec<_>>().join(" -e ")
                                );
                            }
                        }
                    }
                }
            }
            ExitCode::SUCCESS
        }
        Commands::Audit { r#in, fix, cve } => {
            let spinner = output::Spinner::start(!cli.json && !cli.ndjson, "Auditing installed packages");
            let (installed, mut warnings) = registry.list_all(&r#in, &config).await;
            spinner.finish().await;
            warnings.extend(config_warnings);
            if cve {
                let cve_spinner = output::Spinner::start(!cli.json && !cli.ndjson, "Querying OSV.dev for CVEs");
                let cve_res = commands::run_cve_audit(&installed, config.query_timeout_secs).await;
                cve_spinner.finish().await;
                match cve_res {
                    Ok(findings) => {
                        if cli.json {
                            print_json_ok(
                                serde_json::json!({
                                    "total_packages": installed.len(),
                                    "vulnerable_count": findings.len(),
                                    "findings": findings
                                }),
                                warnings,
                            );
                        } else if findings.is_empty() {
                            println!("CVE audit clean: 0 known vulnerabilities across {} packages.", installed.len());
                        } else {
                            println!("Found {} vulnerable package(s):\n", findings.len());
                            for f in &findings {
                                println!(
                                    "  - {}:{}@{} [{}] -> {}",
                                    f.provider,
                                    f.package,
                                    f.version,
                                    f.ecosystem,
                                    f.vuln_ids.join(", ")
                                );
                                println!("    fix: {}", f.fix_command);
                            }
                        }
                        return if findings.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE };
                    }
                    Err(err) => {
                        emit_error(cli.json, "CVE_AUDIT_FAILED", &err, commands::suggest_remediation(&err));
                        return ExitCode::FAILURE;
                    }
                }
            }
            let duplicates = diagnostics::find_duplicates(&installed);
            if cli.json {
                print_json_ok(
                    serde_json::json!({
                        "total_packages": installed.len(),
                        "duplicate_count": duplicates.len(),
                        "duplicates": duplicates
                    }),
                    warnings,
                );
            } else if duplicates.is_empty() {
                println!("Audit clean: scanned {} packages with 0 cross-provider duplicates.", installed.len());
            } else {
                println!(
                    "Found {} cross-provider duplicate(s) across {} packages:\n",
                    duplicates.len(),
                    installed.len()
                );
                for d in &duplicates {
                    let list: Vec<String> = d
                        .owners
                        .iter()
                        .map(|o| format!("{}:{} ({})", o.provider, o.id, o.version.as_deref().unwrap_or("-")))
                        .collect();
                    println!("  - {} -> {}", d.canonical, list.join(", "));
                }
                if fix {
                    println!();
                    for d in &duplicates {
                        let mut sorted = d.owners.clone();
                        sorted.sort_by_key(|o| {
                            config
                                .provider_priority
                                .iter()
                                .position(|p| *p == o.provider)
                                .unwrap_or(usize::MAX)
                        });
                        if let Some(keep) = sorted.first() {
                            println!("Keeping {}:{} (highest priority):", keep.provider, keep.id);
                            for extra in sorted.iter().skip(1) {
                                let uninstall_cmd = format!("blazy uninstall {}:{}", extra.provider, extra.id);
                                if cli.yes {
                                    println!("  Running: {uninstall_cmd}");
                                    if let Ok((plan, _)) = registry
                                        .resolve_and_plan(
                                            ActionKind::Remove,
                                            &extra.id,
                                            Some(extra.provider),
                                            &config,
                                        )
                                        .await
                                    {
                                        match registry
                                            .execute_plan(plan, &config, cli.allow_elevation)
                                            .await
                                        {
                                            Ok(res) => print_result_human(&res),
                                            Err(err) => eprintln!("  error: {err}"),
                                        }
                                    }
                                } else {
                                    println!("  Loser: {uninstall_cmd}  (pass -y to execute)");
                                }
                            }
                        }
                    }
                }
            }
            ExitCode::SUCCESS
        }
        Commands::Completions { shell } => {
            let mut cmd = Cli::command();
            clap_complete::generate(shell, &mut cmd, "blazy", &mut io::stdout());
            ExitCode::SUCCESS
        }
        Commands::Config { action } => handle_config_command(action, cli.json),
        Commands::Run {
            target,
            dry_run,
            keep,
            args,
        } => {
            let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
            match runner::plan_ephemeral_run(&target, &args, &cwd) {
                Ok(plan) => {
                    if dry_run {
                        if cli.json {
                            print_json_ok(plan, config_warnings);
                        } else {
                            println!("Ephemeral Run Plan:");
                            println!("  Runner:  {}", plan.runner);
                            println!("  Command: {}", plan.command_line());
                        }
                        return ExitCode::SUCCESS;
                    }
                    match providers::exec::run_command(&plan.command, &plan.args, config.action_timeout_secs).await {
                        Ok(out) => {
                            let mut kept_alias = None;
                            if out.success() {
                                if let Some(ref alias) = keep {
                                    let base_len = plan.args.len().saturating_sub(args.len());
                                    let base_args = plan.args[..base_len].to_vec();
                                    let cache_path = runner::RunCache::default_path();
                                    let mut cache = runner::RunCache::load(&cache_path);
                                    cache.entries.insert(
                                        alias.clone(),
                                        runner::CachedRun {
                                            runner: plan.runner.clone(),
                                            command: plan.command.clone(),
                                            base_args,
                                        },
                                    );
                                    if cache.save(&cache_path).is_ok() {
                                        kept_alias = Some(alias.clone());
                                    }
                                }
                            }
                            if cli.json {
                                print_json_ok(
                                    serde_json::json!({
                                        "plan": plan,
                                        "kept_alias": kept_alias,
                                        "exit_code": out.exit_code,
                                        "stdout": out.stdout,
                                        "stderr": out.stderr,
                                        "duration_ms": out.duration_ms
                                    }),
                                    config_warnings,
                                );
                            } else {
                                if !out.stdout.trim().is_empty() {
                                    println!("{}", out.stdout.trim_end());
                                }
                                if !out.stderr.trim().is_empty() {
                                    eprintln!("{}", out.stderr.trim_end());
                                }
                                if let Some(alias) = kept_alias {
                                    println!("\nCached alias '{alias}' (reuse with `blazy tool {alias} -- ...`).");
                                }
                            }
                            if out.success() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
                        }
                        Err(err) => {
                            emit_error(cli.json, "RUN_FAILED", &err, None);
                            ExitCode::FAILURE
                        }
                    }
                }
                Err(err) => {
                    emit_error(cli.json, "RUN_PLAN_FAILED", &err, None);
                    ExitCode::FAILURE
                }
            }
        }
        Commands::Tool { alias, args } => {
            let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
            match runner::plan_ephemeral_run(&alias, &args, &cwd) {
                Ok(plan) => {
                    match providers::exec::run_command(&plan.command, &plan.args, config.action_timeout_secs).await {
                        Ok(out) => {
                            if cli.json {
                                print_json_ok(
                                    serde_json::json!({
                                        "plan": plan,
                                        "exit_code": out.exit_code,
                                        "stdout": out.stdout,
                                        "stderr": out.stderr,
                                        "duration_ms": out.duration_ms
                                    }),
                                    config_warnings,
                                );
                            } else {
                                if !out.stdout.trim().is_empty() {
                                    println!("{}", out.stdout.trim_end());
                                }
                                if !out.stderr.trim().is_empty() {
                                    eprintln!("{}", out.stderr.trim_end());
                                }
                            }
                            if out.success() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
                        }
                        Err(err) => {
                            emit_error(cli.json, "TOOL_FAILED", &err, None);
                            ExitCode::FAILURE
                        }
                    }
                }
                Err(err) => {
                    emit_error(cli.json, "TOOL_PLAN_FAILED", &err, None);
                    ExitCode::FAILURE
                }
            }
        }
        Commands::Bootstrap { manager, dry_run } => {
            match bootstrap::plan_bootstrap(&manager) {
                Ok(plan) => {
                    if plan.already_installed {
                        if cli.json {
                            print_json_ok(plan, config_warnings);
                        } else {
                            println!(
                                "'{}' is already installed at {}",
                                plan.manager,
                                plan.existing_path.as_deref().unwrap_or("-")
                            );
                        }
                        return ExitCode::SUCCESS;
                    }
                    if dry_run {
                        if cli.json {
                            print_json_ok(plan, config_warnings);
                        } else {
                            println!("Bootstrap Plan for '{}':", plan.manager);
                            println!("  Command: {}", plan.command_line());
                            for note in &plan.notes {
                                println!("  Note:    {note}");
                            }
                        }
                        return ExitCode::SUCCESS;
                    }
                    if !cli.json && !cli.yes && stdin_is_tty() {
                        println!("Bootstrap Plan for '{}':", plan.manager);
                        println!("  Command: {}", plan.command_line());
                        if !confirm_prompt("\nProceed with bootstrap? [y/N]: ") {
                            println!("Aborted.");
                            return ExitCode::SUCCESS;
                        }
                    }
                    match providers::exec::run_command(&plan.command, &plan.args, config.action_timeout_secs).await {
                        Ok(out) => {
                            if cli.json {
                                print_json_ok(
                                    serde_json::json!({
                                        "plan": plan,
                                        "exit_code": out.exit_code,
                                        "stdout": out.stdout,
                                        "stderr": out.stderr
                                    }),
                                    config_warnings,
                                );
                            } else {
                                if !out.stdout.trim().is_empty() {
                                    println!("{}", out.stdout.trim_end());
                                }
                                if !out.stderr.trim().is_empty() {
                                    eprintln!("{}", out.stderr.trim_end());
                                }
                            }
                            if out.success() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
                        }
                        Err(err) => {
                            emit_error(cli.json, "BOOTSTRAP_FAILED", &err, None);
                            ExitCode::FAILURE
                        }
                    }
                }
                Err(err) => {
                    emit_error(cli.json, "BOOTSTRAP_PLAN_FAILED", &err, None);
                    ExitCode::FAILURE
                }
            }
        }
        Commands::Plan {
            action,
            target,
            provider,
        } => {
            match registry
                .resolve_and_plan(action.into(), &target, provider, &config)
                .await
            {
                Ok((plan, mut warnings)) => {
                    warnings.extend(config_warnings);
                    if cli.json {
                        print_json_ok(plan, warnings);
                    } else {
                        print_plan_human(&plan, &warnings);
                    }
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    let code = if err.contains("was not found") {
                        "PACKAGE_NOT_FOUND"
                    } else {
                        "PLAN_FAILED"
                    };
                    emit_error(cli.json, code, &err, suggest_remediation(&err));
                    ExitCode::FAILURE
                }
            }
        }
        Commands::Install {
            target,
            provider,
            dry_run,
        } => {
            run_mutating_action(
                ActionKind::Add,
                &target,
                provider,
                dry_run,
                cli.json,
                cli.ndjson,
                cli.yes,
                cli.allow_elevation,
                &config,
                config_warnings,
                &registry,
            )
            .await
        }
        Commands::Uninstall {
            target,
            provider,
            dry_run,
        } => {
            run_mutating_action(
                ActionKind::Remove,
                &target,
                provider,
                dry_run,
                cli.json,
                cli.ndjson,
                cli.yes,
                cli.allow_elevation,
                &config,
                config_warnings,
                &registry,
            )
            .await
        }
        Commands::Update {
            target,
            provider,
            dry_run,
        } => {
            let effective_target = target.unwrap_or_else(|| "*".to_string());
            if effective_target == "*" {
                run_update_all(
                    provider,
                    dry_run,
                    cli.json,
                    cli.ndjson,
                    cli.yes,
                    cli.allow_elevation,
                    &config,
                    config_warnings,
                    &registry,
                )
                .await
            } else {
                run_mutating_action(
                    ActionKind::Update,
                    &effective_target,
                    provider,
                    dry_run,
                    cli.json,
                    cli.ndjson,
                    cli.yes,
                    cli.allow_elevation,
                    &config,
                    config_warnings,
                    &registry,
                )
                .await
            }
        }
        Commands::Outdated { r#in, filter, cached } => {
            let (mut outdated, mut warnings) = if cached {
                if let Some(c) = commands::StatusCache::load() {
                    let list = if r#in.is_empty() {
                        c.outdated
                    } else {
                        c.outdated.into_iter().filter(|p| r#in.contains(&p.provider)).collect()
                    };
                    (list, Vec::new())
                } else {
                    let spinner = output::Spinner::start(!cli.json && !cli.ndjson, "Checking for outdated packages");
                    let res = registry.outdated_all(&r#in, &config).await;
                    spinner.finish().await;
                    res
                }
            } else {
                let spinner = output::Spinner::start(!cli.json && !cli.ndjson, "Checking for outdated packages");
                let res = registry.outdated_all(&r#in, &config).await;
                spinner.finish().await;
                res
            };
            if let Some(pat) = filter.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                outdated.retain(|p| {
                    providers::contains_ascii_ci(&p.name, pat)
                        || providers::contains_ascii_ci(&p.id, pat)
                });
            }
            warnings.extend(config_warnings);
            if cli.json {
                print_json_ok(outdated, warnings);
            } else {
                print_outdated_human(&outdated, &warnings);
            }
            ExitCode::SUCCESS
        }
        Commands::Catalog { action } => match action {
            CatalogAction::List => {
                let all = catalog::all_entries();
                if cli.json {
                    let entries: Vec<_> = all
                        .iter()
                        .map(|e| {
                            serde_json::json!({
                                "canonical": e.canonical,
                                "aliases": e.aliases,
                                "binary": e.binary,
                                "summary": e.summary,
                                "providers": e.mappings.iter().map(|m| serde_json::json!({
                                    "provider": m.provider,
                                    "package_id": m.package_id
                                })).collect::<Vec<_>>()
                            })
                        })
                        .collect();
                    print_json_ok(entries, config_warnings);
                } else {
                    println!("{:<18} {:<14} {}", "CANONICAL", "ALIASES", "SUMMARY");
                    println!("{}", "-".repeat(72));
                    for e in all {
                        let aliases = if e.aliases.is_empty() {
                            "-".to_string()
                        } else {
                            e.aliases.join(", ")
                        };
                        println!("{:<18} {:<14} {}", e.canonical, aliases, e.summary);
                    }
                    println!("\nTotal catalog entries: {}", all.len());
                }
                ExitCode::SUCCESS
            }
            CatalogAction::Update { url } => {
                let dest = config::BlazyConfig::global_config_path()
                    .parent()
                    .unwrap_or_else(|| std::path::Path::new("."))
                    .join("catalog.json");
                if let Some(parent) = dest.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let (cmd, args) = if cfg!(windows) {
                    (
                        "powershell.exe",
                        vec![
                            "-NoProfile".into(),
                            "-Command".into(),
                            format!("Invoke-WebRequest '{}' -OutFile '{}'", url, dest.display()),
                        ],
                    )
                } else {
                    (
                        "curl",
                        vec!["-fsSL".into(), url.clone(), "-o".into(), dest.display().to_string()],
                    )
                };
                let spinner = output::Spinner::start(!cli.json && !cli.ndjson, "Downloading catalog.json");
                let dl_res = providers::exec::run_command(cmd, &args, config.query_timeout_secs).await;
                spinner.finish().await;
                match dl_res {
                    Ok(out) if out.success() => {
                        if cli.json {
                            print_json_ok(
                                serde_json::json!({ "file": dest.display().to_string(), "url": url }),
                                config_warnings,
                            );
                        } else {
                            println!("Updated catalog at {}", dest.display());
                        }
                        ExitCode::SUCCESS
                    }
                    Ok(out) => {
                        emit_error(cli.json, "CATALOG_UPDATE_FAILED", out.stderr.trim(), None);
                        ExitCode::FAILURE
                    }
                    Err(err) => {
                        emit_error(cli.json, "CATALOG_UPDATE_FAILED", &err, None);
                        ExitCode::FAILURE
                    }
                }
            }
        },
        Commands::Inspect { target, provider } => {
            let entry = catalog::lookup_dynamic(&target);
            let which = entry
                .as_ref()
                .map(|e| diagnostics::inspect_which(&e.binary))
                .unwrap_or_else(|| diagnostics::inspect_which(&target));
            let plan_res = registry
                .resolve_and_plan(ActionKind::Add, &target, provider, &config)
                .await;

            if cli.json {
                let payload = serde_json::json!({
                    "target": target,
                    "catalog": entry,
                    "path_status": which,
                    "plan": plan_res.as_ref().ok().map(|(p, _)| p),
                    "plan_error": plan_res.as_ref().err(),
                });
                print_json_ok(payload, config_warnings);
            } else {
                println!("Inspect: {target}");
                if let Some(ref e) = entry {
                    println!("  Canonical: {} ({})", e.canonical, e.summary);
                    println!("  Binary:    {}", e.binary);
                    let maps: Vec<String> = e
                        .mappings
                        .iter()
                        .map(|m| format!("{}:{}", m.provider, m.package_id))
                        .collect();
                    println!("  Mappings:  {}", maps.join(", "));
                }
                if let Some(first) = which.matches.first() {
                    println!(
                        "  On PATH:   {} ({})",
                        first.path,
                        first.likely_provider.as_deref().unwrap_or("unknown")
                    );
                } else {
                    println!("  On PATH:   not installed");
                }
                match plan_res {
                    Ok((plan, _)) => {
                        println!("  Best Plan: {} -> {}", plan.provider, plan.command_line());
                        println!(
                            "  Elevation: {}",
                            if plan.requires_elevation { "may require admin/sudo" } else { "user-space (safe)" }
                        );
                    }
                    Err(err) => println!("  Plan:      unavailable ({err})"),
                }
            }
            ExitCode::SUCCESS
        }
        Commands::Env { shell } => {
            let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
            let ctx = runner::detect_project_context(&cwd);
            let mut extra_bins: Vec<String> = Vec::new();
            for rel in ["node_modules/.bin", ".venv/Scripts", ".venv/bin", "target/debug"] {
                let p = cwd.join(rel);
                if p.is_dir() {
                    extra_bins.push(p.display().to_string());
                }
            }
            let use_pwsh = match shell {
                Some(EnvShell::Pwsh) => true,
                Some(EnvShell::Bash | EnvShell::Zsh) => false,
                None => cfg!(windows),
            };
            if cli.json {
                print_json_ok(
                    serde_json::json!({
                        "project": ctx,
                        "path_entries": extra_bins
                    }),
                    config_warnings,
                );
            } else if extra_bins.is_empty() {
                println!("# No local project bin directories detected in {}", cwd.display());
            } else if use_pwsh {
                let joined = extra_bins.join(";");
                println!("$env:PATH = \"{joined};$env:PATH\"");
            } else {
                let joined = extra_bins.join(":");
                println!("export PATH=\"{joined}:$PATH\"");
            }
            ExitCode::SUCCESS
        }
        Commands::ShellHook { shell } => {
            match shell {
                EnvShell::Pwsh => {
                    println!(
                        "function prompt {{ if ((Test-Path 'blazy.toml') -or (Test-Path '.venv') -or (Test-Path 'node_modules\\.bin')) {{ blazy env --shell pwsh | Invoke-Expression }}; \"PS $($executionContext.SessionState.Path.CurrentLocation)> \" }}"
                    );
                }
                EnvShell::Bash => {
                    println!(
                        "_blazy_hook() {{ if [ -f blazy.toml ] || [ -d .venv ] || [ -d node_modules/.bin ]; then eval \"$(blazy env --shell bash)\"; fi; }}; PROMPT_COMMAND=\"_blazy_hook;$PROMPT_COMMAND\""
                    );
                }
                EnvShell::Zsh => {
                    println!(
                        "_blazy_chpwd() {{ if [[ -f blazy.toml || -d .venv || -d node_modules/.bin ]]; then eval \"$(blazy env --shell zsh)\"; fi; }}; autoload -Uz add-zsh-hook && add-zsh-hook chpwd _blazy_chpwd"
                    );
                }
            }
            ExitCode::SUCCESS
        }
        Commands::Ask { prompt, dry_run } => {
            commands::run_ask_command(&prompt, dry_run, cli.json, cli.yes, &config, config_warnings, &registry).await
        }
        Commands::Setup { source, dry_run } => {
            commands::run_setup_command(&source, dry_run, cli.json, cli.ndjson, cli.yes, &config, config_warnings, &registry).await
        }
        Commands::Ui => commands::run_interactive_ui(&config, &registry).await,
        Commands::SelfUpdate { check, dry_run } => {
            commands::run_self_update(check, dry_run, cli.json, &config, config_warnings).await
        }
        Commands::Lang { action } => {
            commands::run_lang_command(action, cli.json, &config, config_warnings, &registry).await
        }
        Commands::Migrate { to, file } => {
            commands::run_migrate(to, &file, cli.json, &config, config_warnings, &registry).await
        }
        Commands::Cloud { action } => {
            commands::run_cloud_command(action, cli.json, &config, config_warnings).await
        }
        Commands::Checkpoint { action } => {
            commands::run_checkpoint_command(
                action,
                cli.json,
                cli.ndjson,
                cli.yes,
                cli.allow_elevation,
                &config,
                config_warnings,
                &registry,
            )
            .await
        }
        Commands::Cache { action } => {
            commands::run_cache_command(action, cli.json, &config, config_warnings, &registry).await
        }
    }
}

/// Rewrites `blazy [global-flags] <provider> <subcommand> [args...]` into
/// `blazy [global-flags] <subcommand> [args...] --provider <provider>` (or `--in <provider>`).
fn normalize_provider_shorthand(args: Vec<String>) -> Vec<String> {
    use crate::model::ProviderId;
    use std::str::FromStr;

    let mut first_pos_idx = None;
    let mut i = 1;
    while i < args.len() {
        let a = &args[i];
        if a == "--timeout" {
            i += 2;
            continue;
        }
        if !a.starts_with('-') {
            first_pos_idx = Some(i);
            break;
        }
        i += 1;
    }
    let Some(first_pos_idx) = first_pos_idx else {
        return args;
    };

    let Ok(provider) = ProviderId::from_str(&args[first_pos_idx]) else {
        return args;
    };

    let Some(subcmd) = args.get(first_pos_idx + 1).map(|s| s.to_ascii_lowercase()) else {
        return args;
    };

    let mut out = Vec::with_capacity(args.len() + 2);
    out.extend_from_slice(&args[..first_pos_idx]);
    out.extend_from_slice(&args[first_pos_idx + 1..]);

    match subcmd.as_str() {
        "install" | "add" | "i" | "uninstall" | "remove" | "rm" | "update" | "upgrade" | "plan"
        | "inspect" | "info" => {
            out.push("--provider".to_string());
            out.push(provider.as_str().to_string());
        }
        "search" | "list" | "outdated" | "audit" => {
            out.push("--in".to_string());
            out.push(provider.as_str().to_string());
        }
        _ => return args,
    }
    out
}

#[cfg(test)]
mod tests {
    use super::normalize_provider_shorthand;

    #[test]
    fn rewrites_provider_first_shorthand() {
        let args = vec![
            "blazy".into(),
            "--json".into(),
            "scoop".into(),
            "install".into(),
            "ripgrep".into(),
        ];
        assert_eq!(
            normalize_provider_shorthand(args),
            vec!["blazy", "--json", "install", "ripgrep", "--provider", "scoop"]
        );

        let search_args = vec!["blazy".into(), "cargo".into(), "search".into(), "bat".into()];
        assert_eq!(
            normalize_provider_shorthand(search_args),
            vec!["blazy", "search", "bat", "--in", "cargo"]
        );
    }
}
