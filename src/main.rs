mod cli;
mod config;
mod mcp;
mod model;
mod output;
mod providers;

use crate::cli::{Cli, Commands};
use crate::config::BlazyConfig;
use crate::model::{ActionKind, ProviderId};
use crate::output::{
    print_doctor_human, print_json_err, print_json_ok, print_list_human, print_plan_human,
    print_result_human, print_search_human, stdin_is_tty,
};
use crate::providers::ProviderRegistry;
use clap::Parser;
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
        Commands::Add {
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
                cli.yes,
                cli.allow_elevation,
                &config,
                config_warnings,
                &registry,
            )
            .await
        }
        Commands::Remove {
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
            run_mutating_action(
                ActionKind::Update,
                &effective_target,
                provider,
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
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_mutating_action(
    action: ActionKind,
    target: &str,
    provider: Option<ProviderId>,
    dry_run: bool,
    json: bool,
    yes: bool,
    allow_elevation: bool,
    config: &BlazyConfig,
    config_warnings: Vec<String>,
    registry: &ProviderRegistry,
) -> ExitCode {
    let (plan, mut warnings) = match registry
        .resolve_and_plan(action, target, provider, config)
        .await
    {
        Ok(res) => res,
        Err(err) => {
            emit_error(json, "RESOLUTION_FAILED", &err, suggest_remediation(&err));
            return ExitCode::FAILURE;
        }
    };
    warnings.extend(config_warnings);

    if dry_run {
        if json {
            print_json_ok(plan, warnings);
        } else {
            print_plan_human(&plan, &warnings);
        }
        return ExitCode::SUCCESS;
    }

    if !json && !yes && stdin_is_tty() {
        print_plan_human(&plan, &warnings);
        if !confirm_prompt("\nProceed? [y/N]: ") {
            println!("Aborted.");
            return ExitCode::SUCCESS;
        }
    }

    match registry.execute_plan(plan, config, allow_elevation).await {
        Ok(result) => {
            let ok = result.success;
            if json {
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
            } else {
                print_result_human(&result);
            }
            if ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(err) => {
            emit_error(json, "POLICY_OR_EXEC_ERROR", &err, suggest_remediation(&err));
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
