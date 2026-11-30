mod bootstrap;
mod catalog;
mod cli;
mod config;
mod diagnostics;
mod history;
mod manifest;
mod mcp;
mod model;
mod output;
mod providers;
mod runner;

use crate::cli::{Cli, Commands, ConfigAction};
use crate::config::BlazyConfig;
use crate::manifest::Manifest;
use crate::model::{ActionKind, ProviderId};
use crate::output::{
    print_doctor_human, print_json_err, print_json_ok, print_list_human, print_ndjson_event,
    print_outdated_human, print_plan_human, print_result_human, print_search_human, stdin_is_tty,
};
use crate::providers::ProviderRegistry;
use clap::{CommandFactory, Parser};
use std::io::{self, Write};
use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let (config, config_warnings) = BlazyConfig::load();
    let registry = ProviderRegistry::new();

    match cli.command {
        Commands::Mcp => {
            if let Err(err) = mcp::run_stdio_server(registry, config).await {
                eprintln!("blazy mcp error: {err}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Commands::Doctor => {
            let statuses = registry.detect_all().await;
            if cli.json {
                print_json_ok(statuses, config_warnings);
            } else {
                print_doctor_human(&statuses, &config_warnings);
                print_doctor_summary();
            }
            ExitCode::SUCCESS
        }
        Commands::Search { query, r#in } => {
            let (candidates, mut warnings) = registry.search_all(&query, &r#in, &config).await;
            warnings.extend(config_warnings);
            if cli.json {
                print_json_ok(candidates, warnings);
            } else {
                print_search_human(&candidates, &warnings);
            }
            ExitCode::SUCCESS
        }
        Commands::List { r#in } => {
            let (packages, mut warnings) = registry.list_all(&r#in, &config).await;
            warnings.extend(config_warnings);
            if cli.json {
                print_json_ok(packages, warnings);
            } else {
                print_list_human(&packages, &warnings);
            }
            ExitCode::SUCCESS
        }
        Commands::Init { file, force } => {
            let path = std::path::Path::new(&file);
            if path.exists() && !force {
                let msg = format!("manifest '{}' already exists (pass --force to overwrite)", path.display());
                emit_error(cli.json, "MANIFEST_EXISTS", &msg, None);
                return ExitCode::FAILURE;
            }
            let starter = Manifest::starter();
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
        Commands::Export { file, r#in, force, pin } => {
            let path = std::path::Path::new(&file);
            if path.exists() && !force {
                let msg = format!("manifest '{}' already exists (pass --force to overwrite)", path.display());
                emit_error(cli.json, "MANIFEST_EXISTS", &msg, None);
                return ExitCode::FAILURE;
            }
            let (installed, mut warnings) = registry.list_all(&r#in, &config).await;
            warnings.extend(config_warnings);
            let manifest = Manifest::from_installed_with_pin(&installed, pin);
            match manifest.save(path) {
                Ok(()) => {
                    if cli.json {
                        print_json_ok(serde_json::json!({ "file": file, "exported_count": installed.len() }), warnings);
                    } else {
                        println!("Exported {} installed packages to {file}", installed.len());
                    }
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    emit_error(cli.json, "MANIFEST_WRITE_FAILED", &err, None);
                    ExitCode::FAILURE
                }
            }
        }
        Commands::Sync { file, dry_run } => {
            run_sync(
                &file,
                dry_run,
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
        Commands::Skill { out } => {
            let skill_md = agent_skill_markdown();
            if let Some(path) = out {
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
        Commands::Which { command } => {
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
                }
            }
            ExitCode::SUCCESS
        }
        Commands::Audit { r#in, fix } => {
            let (installed, mut warnings) = registry.list_all(&r#in, &config).await;
            warnings.extend(config_warnings);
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
                                let should_remove = cli.yes
                                    || (stdin_is_tty()
                                        && confirm_prompt(&format!(
                                            "  Uninstall duplicate {}:{}? [y/N]: ",
                                            extra.provider, extra.id
                                        )));
                                if should_remove {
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
                    emit_error(cli.json, "PLAN_FAILED", &err, suggest_remediation(&err));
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
        Commands::Outdated { r#in } => {
            let (outdated, mut warnings) = registry.outdated_all(&r#in, &config).await;
            warnings.extend(config_warnings);
            if cli.json {
                print_json_ok(outdated, warnings);
            } else {
                print_outdated_human(&outdated, &warnings);
            }
            ExitCode::SUCCESS
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_update_all(
    provider: Option<ProviderId>,
    dry_run: bool,
    json: bool,
    ndjson: bool,
    yes: bool,
    allow_elevation: bool,
    config: &BlazyConfig,
    config_warnings: Vec<String>,
    registry: &ProviderRegistry,
) -> ExitCode {
    let (plans, mut warnings) = match registry
        .plan_update_all(provider, allow_elevation, config)
        .await
    {
        Ok(v) => v,
        Err(err) => {
            emit_error(json, "UPDATE_ALL_FAILED", &err, suggest_remediation(&err));
            return ExitCode::FAILURE;
        }
    };
    warnings.extend(config_warnings);

    if dry_run {
        if ndjson {
            for p in &plans {
                print_ndjson_event("plan", p);
            }
        } else if json {
            print_json_ok(plans, warnings);
        } else {
            println!("Update-all plan ({} providers):", plans.len());
            for p in &plans {
                println!("  - {} -> {}", p.provider.as_str(), p.command_line());
            }
            for w in &warnings {
                eprintln!("warning: {w}");
            }
        }
        return ExitCode::SUCCESS;
    }

    if !json && !ndjson && !yes && stdin_is_tty() {
        println!("Update-all plan ({} providers):", plans.len());
        for p in &plans {
            println!("  - {} -> {}", p.provider.as_str(), p.command_line());
        }
        if !confirm_prompt("\nProceed with updating all? [y/N]: ") {
            println!("Aborted.");
            return ExitCode::SUCCESS;
        }
    }

    let mut results = Vec::new();
    let mut all_ok = true;
    for plan in plans {
        if ndjson {
            print_ndjson_event("plan", &plan);
        }
        let exec = if ndjson {
            registry
                .execute_plan_streaming(plan, config, allow_elevation, |stream, line| {
                    print_ndjson_event(stream, serde_json::json!({ "line": line }));
                })
                .await
        } else if !json {
            registry
                .execute_plan_streaming(plan, config, allow_elevation, |stream, line| {
                    if stream == "stderr" {
                        eprintln!("{line}");
                    } else {
                        println!("{line}");
                    }
                })
                .await
        } else {
            registry.execute_plan(plan, config, allow_elevation).await
        };
        match exec {
            Ok(res) => {
                if !res.success {
                    all_ok = false;
                }
                if ndjson {
                    print_ndjson_event("result", &res);
                } else if !json {
                    if res.success {
                        println!(
                            "[ok] {} {}:{} ({}ms)",
                            res.plan.action, res.plan.provider, res.plan.target, res.duration_ms
                        );
                    } else {
                        eprintln!(
                            "[failed] {} {}:{} exited with {:?} ({}ms)",
                            res.plan.action, res.plan.provider, res.plan.target, res.exit_code, res.duration_ms
                        );
                    }
                }
                results.push(res);
            }
            Err(err) => {
                all_ok = false;
                if ndjson {
                    print_ndjson_event("error", serde_json::json!({ "message": err }));
                } else if !json {
                    eprintln!("error: {err}");
                }
            }
        }
    }

    if json {
        print_json_ok(serde_json::json!({ "ok": all_ok, "results": results }), warnings);
    }
    if all_ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_mutating_action(
    action: ActionKind,
    target: &str,
    provider: Option<ProviderId>,
    dry_run: bool,
    json: bool,
    ndjson: bool,
    yes: bool,
    allow_elevation: bool,
    config: &BlazyConfig,
    config_warnings: Vec<String>,
    registry: &ProviderRegistry,
) -> ExitCode {
    let mut chosen_target = target.to_string();
    let mut chosen_provider = provider;

    if action == ActionKind::Add
        && chosen_provider.is_none()
        && !target.contains(':')
        && !dry_run
        && !json
        && !ndjson
        && !yes
        && stdin_is_tty()
        && catalog::lookup(target).is_none()
    {
        let (candidates, _) = registry.search_all(target, &[], config).await;
        if candidates.len() > 1 && !candidates[0].exact_match {
            let top: Vec<_> = candidates.into_iter().take(5).collect();
            println!("Multiple matches found for '{target}':");
            for (idx, c) in top.iter().enumerate() {
                let ver = c.version.as_deref().unwrap_or("-");
                println!("  [{}] {}:{} ({})", idx + 1, c.provider, c.id, ver);
            }
            println!("  [0] Cancel");
            if let Some(pick) = prompt_choice("Select package [1]: ", top.len()) {
                if pick == 0 {
                    println!("Aborted.");
                    return ExitCode::SUCCESS;
                }
                let selected = &top[pick - 1];
                chosen_provider = Some(selected.provider);
                chosen_target = selected.id.clone();
            }
        }
    }

    let (plan, mut warnings) = match registry
        .resolve_and_plan(action, &chosen_target, chosen_provider, config)
        .await
    {
        Ok(res) => res,
        Err(err) => {
            if ndjson {
                print_ndjson_event("error", serde_json::json!({ "code": "RESOLUTION_FAILED", "message": err }));
            } else {
                emit_error(json, "RESOLUTION_FAILED", &err, suggest_remediation(&err));
            }
            return ExitCode::FAILURE;
        }
    };
    warnings.extend(config_warnings);

    if dry_run {
        if ndjson {
            print_ndjson_event("plan", &plan);
        } else if json {
            print_json_ok(plan, warnings);
        } else {
            print_plan_human(&plan, &warnings);
        }
        return ExitCode::SUCCESS;
    }

    if ndjson {
        print_ndjson_event("plan", &plan);
    } else if !json && !yes && stdin_is_tty() {
        print_plan_human(&plan, &warnings);
        if !confirm_prompt("\nProceed? [y/N]: ") {
            println!("Aborted.");
            return ExitCode::SUCCESS;
        }
    }

    let exec_res = if ndjson {
        registry
            .execute_plan_streaming(plan, config, allow_elevation, |stream, line| {
                print_ndjson_event(stream, serde_json::json!({ "line": line }));
            })
            .await
    } else if !json {
        registry
            .execute_plan_streaming(plan, config, allow_elevation, |stream, line| {
                if stream == "stderr" {
                    eprintln!("{line}");
                } else {
                    println!("{line}");
                }
            })
            .await
    } else {
        registry.execute_plan(plan, config, allow_elevation).await
    };

    match exec_res {
        Ok(result) => {
            let ok = result.success;
            if ndjson {
                print_ndjson_event("result", &result);
            } else if json {
                if ok {
                    print_json_ok(result, warnings);
                } else {
                    let msg = format!(
                        "{} {}:{} exited with {:?}",
                        result.plan.action, result.plan.provider, result.plan.target, result.exit_code
                    );
                    print_json_err(
                        "EXECUTION_FAILED",
                        &msg,
                        Some(format!("stderr: {}", result.stderr.trim())),
                    );
                }
            } else if ok {
                println!(
                    "\n[ok] {} {}:{} completed in {}ms",
                    result.plan.action, result.plan.provider, result.plan.target, result.duration_ms
                );
            } else {
                eprintln!(
                    "\n[failed] {} {}:{} exited with {:?} ({}ms)",
                    result.plan.action, result.plan.provider, result.plan.target, result.exit_code, result.duration_ms
                );
            }
            if ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(err) => {
            if ndjson {
                print_ndjson_event("error", serde_json::json!({ "code": "POLICY_OR_EXEC_ERROR", "message": err }));
            } else {
                emit_error(json, "POLICY_OR_EXEC_ERROR", &err, suggest_remediation(&err));
            }
            ExitCode::FAILURE
        }
    }
}

fn confirm_prompt(prompt: &str) -> bool {
    print!("{prompt}");
    let _ = io::stdout().flush();
    let mut input = String::new();
    if io::stdin().read_line(&mut input).is_err() {
        return false;
    }
    matches!(input.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

fn prompt_choice(prompt: &str, max: usize) -> Option<usize> {
    print!("{prompt}");
    let _ = io::stdout().flush();
    let mut input = String::new();
    if io::stdin().read_line(&mut input).is_err() {
        return None;
    }
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Some(1);
    }
    trimmed.parse::<usize>().ok().filter(|&n| n <= max)
}

fn print_doctor_summary() {
    let ((_, _), source) = BlazyConfig::load_with_source();
    println!();
    match source {
        Some(p) => println!("Config:  {}", p.display()),
        None => println!("Config:  built-in defaults (run `blazy config init` to customize)"),
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let ctx = runner::detect_project_context(&cwd);
    if !ctx.markers.is_empty() {
        println!("Project: {}", ctx.markers.join(", "));
    }
    let mut shadowed_cmds = Vec::new();
    for cmd in ["cargo", "python", "node", "git", "uv"] {
        let rep = diagnostics::inspect_which(cmd);
        if rep.has_shadowing {
            shadowed_cmds.push(cmd);
        }
    }
    if !shadowed_cmds.is_empty() {
        println!(
            "Shadowing detected on PATH for: {} (run `blazy which <cmd>` for details)",
            shadowed_cmds.join(", ")
        );
    }
}

fn emit_error(json: bool, code: &str, message: &str, remediation: Option<String>) {
    if json {
        print_json_err(code, message, remediation);
    } else {
        eprintln!("error [{code}]: {message}");
        if let Some(rem) = remediation {
            eprintln!("hint: {rem}");
        }
    }
}

fn suggest_remediation(err: &str) -> Option<String> {
    if err.contains("elevation") {
        Some("Re-run with `--allow-elevation` or use a user-space provider like `scoop`.".to_string())
    } else if err.contains("not installed") || err.contains("not found") {
        Some("Run `blazy doctor` to see which package managers are available.".to_string())
    } else {
        None
    }
}

fn handle_config_command(action: ConfigAction, json: bool) -> ExitCode {
    match action {
        ConfigAction::Show => {
            let ((cfg, warnings), source) = BlazyConfig::load_with_source();
            let global_path = BlazyConfig::global_config_path();
            if json {
                print_json_ok(
                    serde_json::json!({
                        "active_file": source.map(|p| p.display().to_string()),
                        "global_config_path": global_path.display().to_string(),
                        "config": cfg
                    }),
                    warnings,
                );
            } else {
                println!(
                    "Active config: {}",
                    source
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "built-in defaults".to_string())
                );
                println!("Global path:   {}", global_path.display());
                let order: Vec<&str> = cfg.provider_priority.iter().map(|p| p.as_str()).collect();
                println!("Priority:      {}", order.join(" > "));
                if !cfg.denied_providers.is_empty() {
                    let denied: Vec<&str> = cfg.denied_providers.iter().map(|p| p.as_str()).collect();
                    println!("Denied:        {}", denied.join(", "));
                }
                println!("Elevation:     {}", cfg.allow_elevation);
            }
            ExitCode::SUCCESS
        }
        ConfigAction::Init { force } => {
            let path = BlazyConfig::global_config_path();
            if path.exists() && !force {
                emit_error(
                    json,
                    "CONFIG_EXISTS",
                    &format!("config already exists at {} (pass --force to overwrite)", path.display()),
                    None,
                );
                return ExitCode::FAILURE;
            }
            let cfg = BlazyConfig::default();
            match cfg.save_to(&path) {
                Ok(()) => {
                    if json {
                        print_json_ok(serde_json::json!({ "file": path.display().to_string() }), Vec::new());
                    } else {
                        println!("Created preferences file at {}", path.display());
                    }
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    emit_error(json, "CONFIG_WRITE_FAILED", &err, None);
                    ExitCode::FAILURE
                }
            }
        }
        ConfigAction::Prefer { providers } => {
            let path = BlazyConfig::global_config_path();
            let ((mut cfg, warnings), _) = BlazyConfig::load_with_source();
            let mut new_order = Vec::new();
            for p in providers {
                if !new_order.contains(&p) {
                    new_order.push(p);
                }
            }
            for p in cfg.provider_priority {
                if !new_order.contains(&p) {
                    new_order.push(p);
                }
            }
            cfg.provider_priority = new_order;
            match cfg.save_to(&path) {
                Ok(()) => {
                    if json {
                        print_json_ok(
                            serde_json::json!({
                                "file": path.display().to_string(),
                                "provider_priority": cfg.provider_priority
                            }),
                            warnings,
                        );
                    } else {
                        let order: Vec<&str> = cfg.provider_priority.iter().map(|p| p.as_str()).collect();
                        println!("Saved preferred order to {}:\n  {}", path.display(), order.join(" > "));
                    }
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    emit_error(json, "CONFIG_WRITE_FAILED", &err, None);
                    ExitCode::FAILURE
                }
            }
        }
    }
}

fn agent_skill_markdown() -> &'static str {
    r#"---
name: blazy
description: Use `blazy` as a unified, AI-safe meta-package manager across scoop, winget, choco, brew, apt, pacman, dnf, npm, pnpm, yarn, bun, deno, uv, pip, cargo, go, dotnet, gem, composer, luarocks, and dart.
---

# Using `blazy`

1. **Discover available managers first:**
   ```bash
   blazy --json doctor
   ```
2. **Search before installing:**
   ```bash
   blazy --json search <query>
   ```
3. **Plan before mutating (zero side effects):**
   ```bash
   blazy --json plan add <provider:package>
   ```
4. **Apply non-interactively (or stream progress with `--ndjson`):**
   ```bash
   blazy --json --yes add <provider:package>
   blazy --ndjson --yes add <provider:package>
   ```
5. **Manifests & Rollback:**
   - Sync a `blazy.toml` manifest: `blazy --json sync --dry-run` then `blazy --json --yes sync`
   - Audit log & undo: `blazy --json history` / `blazy --json --yes undo`
6. **MCP Server Mode:**
   Start `blazy mcp` over stdio to expose `detect_providers`, `search_packages`, `list_installed`, `plan_action`, and `apply_plan`.
"#
}

#[allow(clippy::too_many_arguments)]
async fn run_sync(
    file: &str,
    dry_run: bool,
    json: bool,
    yes: bool,
    allow_elevation: bool,
    config: &BlazyConfig,
    config_warnings: Vec<String>,
    registry: &ProviderRegistry,
) -> ExitCode {
    let manifest = match Manifest::load(std::path::Path::new(file)) {
        Ok(m) => m,
        Err(err) => {
            emit_error(json, "MANIFEST_LOAD_FAILED", &err, Some("Run `blazy init` to create a starter blazy.toml.".to_string()));
            return ExitCode::FAILURE;
        }
    };

    let (installed, mut warnings) = registry.list_all(&[], config).await;
    warnings.extend(config_warnings);

    let entries = match manifest.diff_against_installed(&installed) {
        Ok(e) => e,
        Err(err) => {
            emit_error(json, "MANIFEST_INVALID", &err, None);
            return ExitCode::FAILURE;
        }
    };

    let missing: Vec<_> = entries.iter().filter(|e| !e.already_installed).cloned().collect();
    if missing.is_empty() {
        if json {
            print_json_ok(serde_json::json!({ "in_sync": true, "plans": [] }), warnings);
        } else {
            println!("All {} declared packages are already installed.", entries.len());
        }
        return ExitCode::SUCCESS;
    }

    let mut plans = Vec::new();
    for entry in &missing {
        match registry
            .resolve_and_plan(ActionKind::Add, &entry.target, entry.provider, config)
            .await
        {
            Ok((plan, mut w)) => {
                warnings.append(&mut w);
                plans.push(plan);
            }
            Err(err) => {
                emit_error(json, "SYNC_PLAN_FAILED", &err, suggest_remediation(&err));
                return ExitCode::FAILURE;
            }
        }
    }

    if dry_run {
        if json {
            print_json_ok(serde_json::json!({ "in_sync": false, "plans": plans }), warnings);
        } else {
            println!("Sync plan ({} packages to install):", plans.len());
            for plan in &plans {
                println!("  - {}:{} -> {}", plan.provider, plan.target, plan.command_line());
            }
        }
        return ExitCode::SUCCESS;
    }

    if !json && !yes && stdin_is_tty() {
        println!("Sync plan ({} packages to install):", plans.len());
        for plan in &plans {
            println!("  - {}:{} -> {}", plan.provider, plan.target, plan.command_line());
        }
        if !confirm_prompt("\nProceed with sync? [y/N]: ") {
            println!("Aborted.");
            return ExitCode::SUCCESS;
        }
    }

    let mut results = Vec::new();
    let mut all_ok = true;
    for plan in plans {
        match registry.execute_plan(plan, config, allow_elevation).await {
            Ok(res) => {
                if !res.success {
                    all_ok = false;
                }
                if !json {
                    print_result_human(&res);
                }
                results.push(res);
            }
            Err(err) => {
                emit_error(json, "SYNC_EXEC_FAILED", &err, suggest_remediation(&err));
                return ExitCode::FAILURE;
            }
        }
    }

    if json {
        print_json_ok(serde_json::json!({ "in_sync": all_ok, "results": results }), warnings);
    }
    if all_ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
