use crate::catalog;
use crate::cli::ConfigAction;
use crate::config::BlazyConfig;
use crate::diagnostics;
use crate::manifest::Manifest;
use crate::model::{ActionKind, ProviderId};
use crate::output::{
    print_json_err, print_json_ok, print_ndjson_event, print_plan_human, print_result_human,
    stdin_is_tty,
};
use crate::providers::ProviderRegistry;
use crate::runner;
use std::io::{self, Write};
use std::process::ExitCode;

#[allow(clippy::too_many_arguments)]
pub async fn run_update_all(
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
    if ndjson {
        for plan in plans {
            print_ndjson_event("plan", &plan);
            match registry
                .execute_plan_streaming(plan, config, allow_elevation, |stream, line| {
                    print_ndjson_event(stream, serde_json::json!({ "line": line }));
                })
                .await
            {
                Ok(res) => {
                    if !res.success {
                        all_ok = false;
                    }
                    print_ndjson_event("result", &res);
                    results.push(res);
                }
                Err(err) => {
                    all_ok = false;
                    print_ndjson_event("error", serde_json::json!({ "message": err }));
                }
            }
        }
    } else {
        // Execute independent provider updates concurrently for speed
        let mut spinner = Some(crate::output::Spinner::start(!json && !ndjson, "Updating providers concurrently"));
        let mut set = tokio::task::JoinSet::new();
        for plan in plans {
            let cfg = config.clone();
            let reg = registry.clone();
            set.spawn(async move { reg.execute_plan(plan, &cfg, allow_elevation).await });
        }
        while let Some(joined) = set.join_next().await {
            if let Some(s) = spinner.take() {
                s.finish().await;
            }
            match joined {
                Ok(Ok(res)) => {
                    if !res.success {
                        all_ok = false;
                    }
                    if !json {
                        print_result_human(&res);
                    }
                    results.push(res);
                }
                Ok(Err(err)) => {
                    all_ok = false;
                    if !json {
                        eprintln!("error: {err}");
                    }
                }
                Err(err) => {
                    all_ok = false;
                    if !json {
                        eprintln!("error: update task failed: {err}");
                    }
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
pub async fn run_mutating_action(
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
            let code = if err.contains("was not found") {
                "PACKAGE_NOT_FOUND"
            } else {
                "RESOLUTION_FAILED"
            };
            if ndjson {
                print_ndjson_event("error", serde_json::json!({ "code": code, "message": err }));
            } else {
                emit_error(json, code, &err, suggest_remediation(&err));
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

pub fn confirm_prompt(prompt: &str) -> bool {
    print!("{prompt}");
    let _ = io::stdout().flush();
    let mut input = String::new();
    if io::stdin().read_line(&mut input).is_err() {
        return false;
    }
    matches!(input.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

pub fn prompt_choice(prompt: &str, max: usize) -> Option<usize> {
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

pub fn print_doctor_summary() -> bool {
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
            "Shadowing detected on PATH for: {} (run `blazy which <cmd>` and move your preferred bin directory earlier in PATH)",
            shadowed_cmds.join(", ")
        );
        return true;
    }
    false
}

pub fn emit_error(json: bool, code: &str, message: &str, remediation: Option<String>) {
    if json {
        print_json_err(code, message, remediation);
    } else {
        eprintln!("error [{code}]: {message}");
        if let Some(rem) = remediation {
            eprintln!("fix:   {rem}");
        }
    }
}

pub fn suggest_remediation(err: &str) -> Option<String> {
    let lower = err.to_ascii_lowercase();
    if lower.contains("elevation") {
        Some("Re-run with `--allow-elevation` or use a user-space provider like `scoop`.".to_string())
    } else if lower.contains("timed out") {
        Some("Retry with `--timeout 60` (or narrow with `--in <provider>`).".to_string())
    } else if lower.contains("denied by") {
        Some("Remove the provider from `denied_providers` in `~/.config/blazy/config.toml`.".to_string())
    } else if lower.contains("unknown provider") {
        Some("Run `blazy doctor` to list all 34 supported providers, or configure `[[custom_providers]]` in `config.toml`.".to_string())
    } else if lower.contains("not installed") || lower.contains("not found") {
        Some("Run `blazy doctor` to check available managers, `blazy bootstrap <manager>` to install one, or `blazy search <pkg>`.".to_string())
    } else if lower.contains("already exists") {
        Some("Pass `--force` to overwrite or specify a different `--file <path>`.".to_string())
    } else {
        None
    }
}

pub fn handle_config_command(action: ConfigAction, json: bool) -> ExitCode {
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

pub fn agent_skill_markdown() -> &'static str {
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
pub async fn run_sync(
    file: &str,
    dry_run: bool,
    locked: bool,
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

    let sync_filter: Vec<ProviderId> = if manifest.tools.is_empty() && !manifest.packages.is_empty() {
        manifest
            .packages
            .keys()
            .filter_map(|k| k.parse::<ProviderId>().ok())
            .collect()
    } else {
        Vec::new()
    };

    let (installed, mut warnings) = registry.list_all(&sync_filter, config).await;
    warnings.extend(config_warnings);

    let entries = match manifest.diff_against_installed(&installed) {
        Ok(e) => e,
        Err(err) => {
            emit_error(json, "MANIFEST_INVALID", &err, None);
            return ExitCode::FAILURE;
        }
    };

    let missing: Vec<_> = entries.iter().filter(|e| !e.already_installed).cloned().collect();
    if locked && !missing.is_empty() {
        let names: Vec<String> = missing
            .iter()
            .map(|m| match m.provider {
                Some(p) => format!("{p}:{}", m.target),
                None => m.target.clone(),
            })
            .collect();
        emit_error(
            json,
            "SYNC_LOCKED_DRIFT",
            &format!("manifest and installed packages drifted; missing: {}", names.join(", ")),
            Some("Run `blazy sync` without `--locked` to install missing packages.".to_string()),
        );
        return ExitCode::FAILURE;
    }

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

    // Group sync plans by provider so different providers run in parallel while same-provider installs stay serialized
    let mut by_provider: std::collections::BTreeMap<ProviderId, Vec<crate::model::ExecutionPlan>> =
        std::collections::BTreeMap::new();
    for plan in plans {
        by_provider.entry(plan.provider).or_default().push(plan);
    }

    let mut set = tokio::task::JoinSet::new();
    for (_pid, provider_plans) in by_provider {
        let cfg = config.clone();
        let reg = registry.clone();
        set.spawn(async move {
            let mut batch = Vec::new();
            for plan in provider_plans {
                batch.push(reg.execute_plan(plan, &cfg, allow_elevation).await);
            }
            batch
        });
    }

    let mut results = Vec::new();
    let mut all_ok = true;
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok(batch) => {
                for item in batch {
                    match item {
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
            }
            Err(err) => {
                emit_error(json, "SYNC_EXEC_FAILED", &err.to_string(), None);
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

#[derive(Debug, Clone, serde::Serialize)]
pub struct CveFinding {
    pub provider: ProviderId,
    pub package: String,
    pub version: String,
    pub ecosystem: String,
    pub vuln_ids: Vec<String>,
    pub fix_command: String,
}

fn osv_ecosystem(id: ProviderId) -> Option<&'static str> {
    match id {
        ProviderId::Cargo => Some("crates.io"),
        ProviderId::Npm | ProviderId::Pnpm | ProviderId::Yarn | ProviderId::Bun => Some("npm"),
        ProviderId::Pip | ProviderId::Uv | ProviderId::Pipx => Some("PyPI"),
        ProviderId::Go => Some("Go"),
        ProviderId::Gem => Some("RubyGems"),
        ProviderId::Composer => Some("Packagist"),
        ProviderId::Dotnet => Some("NuGet"),
        ProviderId::Dart => Some("Pub"),
        _ => None,
    }
}

pub async fn run_cve_audit(
    installed: &[crate::model::InstalledPackage],
    timeout_secs: u64,
) -> Result<Vec<CveFinding>, String> {
    let mut queries = Vec::new();
    let mut meta: Vec<(&crate::model::InstalledPackage, &'static str, String)> = Vec::new();

    for pkg in installed {
        let Some(eco) = osv_ecosystem(pkg.provider) else {
            continue;
        };
        let Some(ver) = pkg.version.as_deref().map(str::trim).filter(|v| !v.is_empty()) else {
            continue;
        };
        queries.push(serde_json::json!({
            "version": ver,
            "package": { "name": pkg.name, "ecosystem": eco }
        }));
        meta.push((pkg, eco, ver.to_string()));
        if queries.len() >= 200 {
            break;
        }
    }

    if queries.is_empty() {
        return Ok(Vec::new());
    }

    let tmp_path = std::env::temp_dir().join(format!("blazy_osv_{}.json", std::process::id()));
    let body = serde_json::json!({ "queries": queries });
    std::fs::write(&tmp_path, body.to_string())
        .map_err(|e| format!("failed to write OSV query payload: {e}"))?;

    let out = crate::providers::exec::run_command(
        "curl",
        &[
            "-fsSL".into(),
            "-X".into(),
            "POST".into(),
            "-H".into(),
            "Content-Type: application/json".into(),
            "-d".into(),
            format!("@{}", tmp_path.display()),
            "https://api.osv.dev/v1/querybatch".into(),
        ],
        timeout_secs.max(30),
    )
    .await;
    let _ = std::fs::remove_file(&tmp_path);

    let out = out?;
    if !out.success() {
        return Err(format!("OSV.dev query failed: {}", out.stderr.trim()));
    }
    let resp: serde_json::Value =
        serde_json::from_str(&out.stdout).map_err(|e| format!("invalid OSV.dev JSON: {e}"))?;
    let Some(results) = resp.get("results").and_then(|r| r.as_array()) else {
        return Ok(Vec::new());
    };

    let mut findings = Vec::new();
    for (idx, item) in results.iter().enumerate() {
        let Some((pkg, eco, ver)) = meta.get(idx) else {
            continue;
        };
        let Some(vulns) = item.get("vulns").and_then(|v| v.as_array()) else {
            continue;
        };
        if vulns.is_empty() {
            continue;
        }
        let vuln_ids: Vec<String> = vulns
            .iter()
            .filter_map(|v| v.get("id").and_then(|s| s.as_str()).map(ToString::to_string))
            .collect();
        if !vuln_ids.is_empty() {
            findings.push(CveFinding {
                provider: pkg.provider,
                package: pkg.name.clone(),
                version: ver.clone(),
                ecosystem: (*eco).to_string(),
                vuln_ids,
                fix_command: format!("blazy update {}:{}", pkg.provider.as_str(), pkg.id),
            });
        }
    }
    Ok(findings)
}

pub async fn run_migrate(
    to: crate::cli::MigrateOs,
    file: &str,
    json_mode: bool,
    config: &BlazyConfig,
    warnings: Vec<String>,
    registry: &ProviderRegistry,
) -> ExitCode {
    use crate::cli::MigrateOs;
    let target_providers: &[ProviderId] = match to {
        MigrateOs::Windows => &[
            ProviderId::Scoop,
            ProviderId::Winget,
            ProviderId::Choco,
            ProviderId::Cargo,
            ProviderId::Uv,
            ProviderId::Pip,
            ProviderId::Npm,
            ProviderId::Go,
        ],
        MigrateOs::Macos => &[
            ProviderId::Brew,
            ProviderId::Cargo,
            ProviderId::Uv,
            ProviderId::Pip,
            ProviderId::Npm,
            ProviderId::Go,
        ],
        MigrateOs::Linux => &[
            ProviderId::Apt,
            ProviderId::Pacman,
            ProviderId::Dnf,
            ProviderId::Brew,
            ProviderId::Cargo,
            ProviderId::Uv,
            ProviderId::Pip,
            ProviderId::Npm,
            ProviderId::Go,
        ],
    };

    let source_names: Vec<String> = if std::path::Path::new(file).exists() {
        match Manifest::load(std::path::Path::new(file)) {
            Ok(m) => m
                .tools
                .into_iter()
                .chain(m.packages.into_values().flatten())
                .collect(),
            Err(err) => {
                emit_error(json_mode, "MANIFEST_READ_FAILED", &err, None);
                return ExitCode::FAILURE;
            }
        }
    } else {
        let spinner = crate::output::Spinner::start(!json_mode, "Scanning installed packages for migration");
        let (installed, _) = registry.list_all(&[], config).await;
        spinner.finish().await;
        installed.into_iter().map(|p| p.name).collect()
    };

    let mut mapped = Vec::new();
    let mut unmapped = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for raw in source_names {
        let base = raw.split('@').next().unwrap_or(&raw).trim();
        if base.is_empty() || !seen.insert(base.to_ascii_lowercase()) {
            continue;
        }
        if let Some(entry) = catalog::lookup_dynamic(base) {
            if let Some(m) = target_providers
                .iter()
                .find_map(|tp| entry.mappings.iter().find(|em| em.provider == *tp))
            {
                mapped.push(serde_json::json!({
                    "canonical": entry.canonical,
                    "provider": m.provider,
                    "package_id": m.package_id
                }));
                continue;
            }
        }
        unmapped.push(base.to_string());
    }

    if json_mode {
        print_json_ok(
            serde_json::json!({
                "target_os": format!("{to:?}").to_ascii_lowercase(),
                "mapped_count": mapped.len(),
                "mapped": mapped,
                "unmapped": unmapped,
            }),
            warnings,
        );
    } else {
        println!(
            "Migration plan to {:?} ({} mapped, {} unmapped):",
            to,
            mapped.len(),
            unmapped.len()
        );
        for item in &mapped {
            println!(
                "  - {} -> {}:{}",
                item["canonical"].as_str().unwrap_or("-"),
                item["provider"].as_str().unwrap_or("-"),
                item["package_id"].as_str().unwrap_or("-")
            );
        }
        if !unmapped.is_empty() {
            println!("\nUnmapped (no catalog entry for target OS): {}", unmapped.join(", "));
        }
    }
    ExitCode::SUCCESS
}

pub async fn run_cloud_command(
    action: crate::cli::CloudAction,
    json_mode: bool,
    config: &BlazyConfig,
    warnings: Vec<String>,
) -> ExitCode {
    use crate::cli::CloudAction;
    let Some(gh) = crate::providers::exec::find_executable(&["gh"]) else {
        emit_error(
            json_mode,
            "GH_NOT_FOUND",
            "GitHub CLI (`gh`) is required for `blazy cloud`.",
            Some("Install it with `blazy install gh` and run `gh auth login`.".to_string()),
        );
        return ExitCode::FAILURE;
    };

    match action {
        CloudAction::Push { file } => {
            if !std::path::Path::new(&file).exists() {
                emit_error(
                    json_mode,
                    "MANIFEST_NOT_FOUND",
                    &format!("Manifest '{file}' does not exist."),
                    Some("Run `blazy init` or `blazy export --portable` first.".to_string()),
                );
                return ExitCode::FAILURE;
            }
            match crate::providers::exec::run_command(
                &gh,
                &[
                    "gist".into(),
                    "create".into(),
                    file.clone(),
                    "--desc".into(),
                    "blazy environment profile".into(),
                ],
                config.query_timeout_secs.max(30),
            )
            .await
            {
                Ok(out) if out.success() => {
                    let url = out.stdout.trim().to_string();
                    if json_mode {
                        print_json_ok(serde_json::json!({ "gist_url": url, "file": file }), warnings);
                    } else {
                        println!("Pushed {file} to private GitHub Gist: {url}");
                    }
                    ExitCode::SUCCESS
                }
                Ok(out) => {
                    emit_error(json_mode, "CLOUD_PUSH_FAILED", out.stderr.trim(), None);
                    ExitCode::FAILURE
                }
                Err(err) => {
                    emit_error(json_mode, "CLOUD_PUSH_FAILED", &err, None);
                    ExitCode::FAILURE
                }
            }
        }
        CloudAction::Pull { id, file } => {
            let gist_id = id.rsplit('/').next().unwrap_or(&id).to_string();
            match crate::providers::exec::run_command(
                &gh,
                &["gist".into(), "view".into(), gist_id.clone(), "--raw".into()],
                config.query_timeout_secs.max(30),
            )
            .await
            {
                Ok(out) if out.success() => {
                    if let Err(e) = std::fs::write(&file, &out.stdout) {
                        emit_error(json_mode, "MANIFEST_WRITE_FAILED", &e.to_string(), None);
                        return ExitCode::FAILURE;
                    }
                    if json_mode {
                        print_json_ok(serde_json::json!({ "gist_id": gist_id, "file": file }), warnings);
                    } else {
                        println!("Pulled profile from gist {gist_id} -> {file}");
                    }
                    ExitCode::SUCCESS
                }
                Ok(out) => {
                    emit_error(json_mode, "CLOUD_PULL_FAILED", out.stderr.trim(), None);
                    ExitCode::FAILURE
                }
                Err(err) => {
                    emit_error(json_mode, "CLOUD_PULL_FAILED", &err, None);
                    ExitCode::FAILURE
                }
            }
        }
    }
}

pub async fn run_checkpoint_command(
    action: crate::cli::CheckpointAction,
    json_mode: bool,
    config: &BlazyConfig,
    warnings: Vec<String>,
    registry: &ProviderRegistry,
) -> ExitCode {
    use crate::cli::CheckpointAction;
    let dir = BlazyConfig::global_config_path()
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join("checkpoints");

    match action {
        CheckpointAction::Save { name } => {
            let _ = std::fs::create_dir_all(&dir);
            let stamp = name.unwrap_or_else(|| {
                let secs = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                format!("checkpoint-{secs}")
            });
            let path = dir.join(format!("{stamp}.toml"));
            let spinner = crate::output::Spinner::start(!json_mode, "Saving environment checkpoint");
            let (installed, _) = registry.list_all(&[], config).await;
            spinner.finish().await;
            let manifest = Manifest::from_installed_opts(&installed, true, false);
            match manifest.save(&path) {
                Ok(()) => {
                    if json_mode {
                        print_json_ok(
                            serde_json::json!({
                                "name": stamp,
                                "file": path.display().to_string(),
                                "package_count": installed.len()
                            }),
                            warnings,
                        );
                    } else {
                        println!("Saved checkpoint '{}' ({} packages) at {}", stamp, installed.len(), path.display());
                    }
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    emit_error(json_mode, "CHECKPOINT_FAILED", &err, None);
                    ExitCode::FAILURE
                }
            }
        }
        CheckpointAction::List => {
            let mut files = Vec::new();
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.extension().and_then(|s| s.to_str()) == Some("toml") {
                        files.push(p.display().to_string());
                    }
                }
            }
            files.sort();
            if json_mode {
                print_json_ok(files, warnings);
            } else if files.is_empty() {
                println!("No checkpoints saved yet. Run `blazy checkpoint save` to create one.");
            } else {
                println!("Saved checkpoints:");
                for f in &files {
                    println!("  - {f}");
                }
            }
            ExitCode::SUCCESS
        }
    }
}

pub async fn run_interactive_ui(config: &BlazyConfig, registry: &ProviderRegistry) -> ExitCode {
    loop {
        println!("\n=== blazy interactive dashboard ===");
        println!("  [1] Doctor (environment & providers)");
        println!("  [2] Check Outdated packages");
        println!("  [3] Audit Cross-Provider Duplicates");
        println!("  [4] Search & Plan Install");
        println!("  [5] Sync blazy.toml (dry-run)");
        println!("  [q] Quit");
        print!("\nChoose an option: ");
        let _ = io::stdout().flush();

        let mut choice = String::new();
        if io::stdin().read_line(&mut choice).is_err() {
            break;
        }
        match choice.trim().to_ascii_lowercase().as_str() {
            "1" => {
                let statuses = registry.detect_all().await;
                crate::output::print_doctor_human(&statuses, &[]);
                print_doctor_summary();
            }
            "2" => {
                let (outdated, warnings) = registry.outdated_all(&[], config).await;
                crate::output::print_outdated_human(&outdated, &warnings);
            }
            "3" => {
                let (installed, _) = registry.list_all(&[], config).await;
                let dups = diagnostics::find_duplicates(&installed);
                if dups.is_empty() {
                    println!("Audit clean: 0 duplicates across {} packages.", installed.len());
                } else {
                    for d in dups {
                        println!("  - {}: {}", d.canonical, d.recommendation);
                    }
                }
            }
            "4" => {
                print!("Enter package name to search: ");
                let _ = io::stdout().flush();
                let mut q = String::new();
                if io::stdin().read_line(&mut q).is_ok() {
                    let q = q.trim();
                    if !q.is_empty() {
                        let (raw, warnings) = registry.search_all(q, &[], config).await;
                        let mut cands = crate::providers::filter_plausible_candidates(raw, q);
                        cands.truncate(10);
                        crate::output::print_search_human(&cands, &warnings);
                    }
                }
            }
            "5" => {
                let _ = run_sync("blazy.toml", true, false, false, false, false, config, vec![], registry).await;
            }
            "q" | "quit" | "exit" => break,
            _ => println!("Unknown option."),
        }
    }
    ExitCode::SUCCESS
}

/// Detected installation channel and command for `blazy self-update`.
#[derive(Debug, Clone, serde::Serialize)]
pub struct SelfUpdatePlan {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: Option<bool>,
    pub install_method: String,
    pub program: String,
    pub args: Vec<String>,
    pub command_line: String,
}

fn detect_self_update_command(exe_path: Option<&std::path::Path>) -> (&'static str, String, Vec<String>) {
    let path_str = exe_path
        .map(|p| p.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();

    if path_str.contains("scoop") {
        (
            "scoop",
            "scoop".into(),
            vec!["update".into(), "blazy".into()],
        )
    } else if path_str.contains(".cargo\\bin") || path_str.contains(".cargo/bin") {
        (
            "cargo",
            "cargo".into(),
            vec![
                "install".into(),
                "blazy".into(),
                "--locked".into(),
                "--force".into(),
            ],
        )
    } else if path_str.contains("homebrew") || path_str.contains("/cellar/") {
        (
            "homebrew",
            "brew".into(),
            vec!["upgrade".into(), "blazy".into()],
        )
    } else if cfg!(windows) {
        (
            "install.ps1",
            "powershell.exe".into(),
            vec![
                "-NoProfile".into(),
                "-ExecutionPolicy".into(),
                "Bypass".into(),
                "-Command".into(),
                "irm https://raw.githubusercontent.com/Yash-K-Jagani/blazy/main/install.ps1 | iex".into(),
            ],
        )
    } else {
        (
            "install.sh",
            "sh".into(),
            vec![
                "-c".into(),
                "curl -fsSL https://raw.githubusercontent.com/Yash-K-Jagani/blazy/main/install.sh | sh".into(),
            ],
        )
    }
}

fn parse_semver_tuple(v: &str) -> Option<(u64, u64, u64)> {
    let trimmed = v.trim().trim_start_matches('v');
    let core = trimmed.split('-').next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

async fn fetch_latest_blazy_version(timeout_secs: u64) -> Result<String, String> {
    let url = "https://api.github.com/repos/Yash-K-Jagani/blazy/releases/latest";
    let curl_out = crate::providers::exec::run_command(
        "curl",
        &[
            "-fsSL".into(),
            "-H".into(),
            "User-Agent: blazy".into(),
            url.into(),
        ],
        timeout_secs,
    )
    .await;

    if let Ok(out) = curl_out {
        if out.success() {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&out.stdout) {
                if let Some(tag) = json.get("tag_name").and_then(|t| t.as_str()) {
                    return Ok(tag.trim_start_matches('v').to_string());
                }
            }
        }
    }

    #[cfg(windows)]
    {
        let ps_out = crate::providers::exec::run_command(
            "powershell.exe",
            &[
                "-NoProfile".into(),
                "-Command".into(),
                format!("(Invoke-RestMethod -Uri '{url}' -Headers @{{'User-Agent'='blazy'}}).tag_name"),
            ],
            timeout_secs,
        )
        .await;
        if let Ok(out) = ps_out {
            if out.success() {
                let tag = out.stdout.trim().trim_start_matches('v').to_string();
                if !tag.is_empty() {
                    return Ok(tag);
                }
            }
        }
    }

    Err("Could not fetch latest release metadata from GitHub.".to_string())
}

pub async fn run_self_update(
    check_only: bool,
    dry_run: bool,
    json_mode: bool,
    config: &BlazyConfig,
    mut warnings: Vec<String>,
) -> ExitCode {
    let current_version = env!("CARGO_PKG_VERSION").to_string();
    let exe_path = std::env::current_exe().ok();
    let (method, program, args) = detect_self_update_command(exe_path.as_deref());
    let command_line = if args.is_empty() {
        program.clone()
    } else {
        format!("{program} {}", args.join(" "))
    };

    let latest_version = match fetch_latest_blazy_version(config.query_timeout_secs).await {
        Ok(v) => Some(v),
        Err(err) => {
            warnings.push(err);
            None
        }
    };

    let update_available = latest_version.as_deref().and_then(|lat| {
        let cur_t = parse_semver_tuple(&current_version)?;
        let lat_t = parse_semver_tuple(lat)?;
        Some(lat_t > cur_t)
    });

    let plan = SelfUpdatePlan {
        current_version: current_version.clone(),
        latest_version: latest_version.clone(),
        update_available,
        install_method: method.to_string(),
        program: program.clone(),
        args: args.clone(),
        command_line: command_line.clone(),
    };

    if check_only || dry_run {
        if json_mode {
            print_json_ok(plan, warnings);
        } else {
            println!("blazy current version: v{current_version}");
            match &latest_version {
                Some(lat) => println!("blazy latest version:  v{lat}"),
                None => println!("blazy latest version:  unknown (offline or rate-limited)"),
            }
            println!("Install channel:       {method}");
            println!("Update command:        {command_line}");
            if update_available == Some(false) {
                println!("Status:                up to date");
            } else if update_available == Some(true) {
                println!("Status:                update available");
            }
            crate::output::print_warnings(&warnings);
        }
        return ExitCode::SUCCESS;
    }

    if update_available == Some(false) {
        if json_mode {
            print_json_ok(plan, warnings);
        } else {
            println!("blazy v{current_version} is already up to date.");
        }
        return ExitCode::SUCCESS;
    }

    let exec_res = crate::providers::exec::run_command(
        &program,
        &args,
        config.query_timeout_secs.max(120),
    )
    .await;
    match exec_res {
        Ok(out) if out.success() => {
            if json_mode {
                print_json_ok(
                    serde_json::json!({
                        "updated": true,
                        "plan": plan,
                        "stdout": out.stdout.trim(),
                    }),
                    warnings,
                );
            } else {
                println!("Successfully ran: {command_line}");
                if !out.stdout.trim().is_empty() {
                    println!("{}", out.stdout.trim());
                }
            }
            ExitCode::SUCCESS
        }
        Ok(out) => {
            let msg = if out.stderr.trim().is_empty() {
                out.stdout.trim().to_string()
            } else {
                out.stderr.trim().to_string()
            };
            emit_error(
                json_mode,
                "SELF_UPDATE_FAILED",
                &format!("Self-update failed: {msg}"),
                Some(format!("Try closing blazy and running manually: {command_line}")),
            );
            ExitCode::FAILURE
        }
        Err(err) => {
            emit_error(
                json_mode,
                "SELF_UPDATE_FAILED",
                &err,
                Some(format!("Run manually: {command_line}")),
            );
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn detects_install_channel_from_exe_path() {
        let (m, p, _) = detect_self_update_command(Some(Path::new(r"C:\Users\me\scoop\shims\blazy.exe")));
        assert_eq!(m, "scoop");
        assert_eq!(p, "scoop");

        let (m2, p2, _) = detect_self_update_command(Some(Path::new(r"C:\Users\me\.cargo\bin\blazy.exe")));
        assert_eq!(m2, "cargo");
        assert_eq!(p2, "cargo");

        let (m3, p3, _) = detect_self_update_command(Some(Path::new("/opt/homebrew/bin/blazy")));
        assert_eq!(m3, "homebrew");
        assert_eq!(p3, "brew");
    }

    #[test]
    fn parses_semver_and_compares() {
        assert_eq!(parse_semver_tuple("v0.3.2"), Some((0, 3, 2)));
        assert_eq!(parse_semver_tuple("0.3.1"), Some((0, 3, 1)));
        assert!(parse_semver_tuple("0.3.2") > parse_semver_tuple("0.3.1"));
        assert_eq!(parse_semver_tuple("invalid"), None);
    }
}

pub async fn run_lang_command(
    action: Option<crate::cli::LangAction>,
    json_mode: bool,
    config: &BlazyConfig,
    warnings: Vec<String>,
    registry: &ProviderRegistry,
) -> ExitCode {
    use crate::cli::LangAction;
    let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let act = action.unwrap_or(LangAction::Status);

    match act {
        LangAction::Status => {
            let spinner = crate::output::Spinner::start(!json_mode, "Inspecting language toolchains");
            let all = registry.detect_all().await;
            spinner.finish().await;
            let lang_providers: Vec<_> = all
                .into_iter()
                .filter(|s| s.category != crate::model::ProviderCategory::System || s.id == ProviderId::Vcpkg)
                .collect();
            let steps = runner::plan_project_setup(&cwd);
            if json_mode {
                print_json_ok(
                    serde_json::json!({
                        "project_dir": cwd.display().to_string(),
                        "language_managers": lang_providers,
                        "project_setup_steps": steps,
                    }),
                    warnings,
                );
            } else {
                println!("Language Package Managers:");
                println!("{:<10} {:<10} {:<16} {}", "ID", "STATUS", "VERSION", "PATH");
                println!("{}", "-".repeat(72));
                for p in &lang_providers {
                    let st = if p.available { "ready" } else { "-" };
                    let ver = p.version.as_deref().unwrap_or("-");
                    let exe = p.executable.as_deref().unwrap_or("-");
                    println!("{:<10} {:<10} {:<16} {}", p.id.as_str(), st, ver, exe);
                }
                println!("\nProject Manifests ({}):", cwd.display());
                if steps.is_empty() {
                    println!("  No language project manifests detected.");
                } else {
                    for s in &steps {
                        let ready = if s.available { "ready" } else { "missing" };
                        println!(
                            "  - {} ({}) -> {} {} [{}]",
                            s.marker,
                            s.provider,
                            s.command,
                            s.args.join(" "),
                            ready
                        );
                    }
                }
                crate::output::print_warnings(&warnings);
            }
            ExitCode::SUCCESS
        }
        LangAction::Setup { dry_run } => {
            let steps = runner::plan_project_setup(&cwd);
            if steps.is_empty() {
                emit_error(
                    json_mode,
                    "NO_PROJECT_MANIFESTS",
                    &format!("No language project manifests found in {}", cwd.display()),
                    Some("Run inside a directory containing Cargo.toml, package.json, pyproject.toml, go.mod, Gemfile, composer.json, etc.".to_string()),
                );
                return ExitCode::FAILURE;
            }
            if dry_run {
                if json_mode {
                    print_json_ok(steps, warnings);
                } else {
                    println!("Language Project Setup Plan ({}):", cwd.display());
                    for s in &steps {
                        println!("  - [{}] {} {}", s.marker, s.command, s.args.join(" "));
                    }
                }
                return ExitCode::SUCCESS;
            }

            let mut all_ok = true;
            let mut results = Vec::new();
            for s in &steps {
                if !s.available {
                    all_ok = false;
                    let msg = format!("required toolchain '{}' for {} is not on PATH", s.command, s.marker);
                    if !json_mode {
                        eprintln!("error: {msg}");
                        eprintln!("fix:   Run `blazy bootstrap {}` or install it first.", s.provider);
                    }
                    results.push(serde_json::json!({
                        "provider": s.provider,
                        "marker": s.marker,
                        "success": false,
                        "error": msg
                    }));
                    continue;
                }
                match crate::providers::exec::run_command(&s.command, &s.args, config.action_timeout_secs).await {
                    Ok(out) => {
                        let ok = out.success();
                        if !ok {
                            all_ok = false;
                        }
                        if !json_mode {
                            if !out.stdout.trim().is_empty() {
                                println!("{}", out.stdout.trim_end());
                            }
                            if !out.stderr.trim().is_empty() {
                                eprintln!("{}", out.stderr.trim_end());
                            }
                            println!(
                                "[{}] {} ({}) in {}ms",
                                if ok { "ok" } else { "failed" },
                                s.provider,
                                s.marker,
                                out.duration_ms
                            );
                        }
                        results.push(serde_json::json!({
                            "provider": s.provider,
                            "marker": s.marker,
                            "success": ok,
                            "duration_ms": out.duration_ms
                        }));
                    }
                    Err(err) => {
                        all_ok = false;
                        if !json_mode {
                            eprintln!("error: {err}");
                        }
                        results.push(serde_json::json!({
                            "provider": s.provider,
                            "marker": s.marker,
                            "success": false,
                            "error": err
                        }));
                    }
                }
            }
            if json_mode {
                print_json_ok(serde_json::json!({ "ok": all_ok, "steps": results }), warnings);
            }
            if all_ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
    }
}
