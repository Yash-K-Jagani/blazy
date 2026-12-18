use super::{emit_error, run_sync};
use crate::catalog;
use crate::config::BlazyConfig;
use crate::manifest::Manifest;
use crate::model::ProviderId;
use crate::output::print_json_ok;
use crate::providers::ProviderRegistry;
use crate::runner;
use std::process::ExitCode;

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
    ndjson: bool,
    yes: bool,
    _allow_elevation: bool,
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
        CheckpointAction::Restore { name, dry_run } => {
            let direct = std::path::PathBuf::from(&name);
            let target_path = if direct.exists() {
                direct
            } else {
                let file_name = if name.ends_with(".toml") {
                    name.clone()
                } else {
                    format!("{name}.toml")
                };
                dir.join(file_name)
            };
            if !target_path.exists() {
                emit_error(
                    json_mode,
                    "CHECKPOINT_NOT_FOUND",
                    &format!("Checkpoint '{}' not found.", target_path.display()),
                    Some("Run `blazy checkpoint list` to see available checkpoints.".to_string()),
                );
                return ExitCode::FAILURE;
            }
            run_sync(
                &target_path.to_string_lossy(),
                dry_run,
                false,
                json_mode,
                ndjson,
                yes,
                config,
                warnings,
                registry,
            )
            .await
        }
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

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct StatusCache {
    pub updated_at_epoch_secs: u64,
    pub doctor: Vec<crate::model::ProviderStatus>,
    pub outdated: Vec<crate::model::OutdatedPackage>,
}

impl StatusCache {
    pub fn path() -> std::path::PathBuf {
        BlazyConfig::global_config_path()
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .join("status_cache.json")
    }

    pub fn load() -> Option<Self> {
        let p = Self::path();
        let raw = std::fs::read_to_string(p).ok()?;
        serde_json::from_str(&raw).ok()
    }

    pub fn save(&self) -> Result<(), String> {
        let p = Self::path();
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let raw = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&p, raw).map_err(|e| format!("failed to write {}: {e}", p.display()))
    }
}

pub async fn run_cache_command(
    action: crate::cli::CacheAction,
    json_mode: bool,
    config: &BlazyConfig,
    warnings: Vec<String>,
    registry: &ProviderRegistry,
) -> ExitCode {
    use crate::cli::CacheAction;
    let cache_path = StatusCache::path();

    match action {
        CacheAction::Warm => {
            let spinner = crate::output::Spinner::start(!json_mode, "Warming doctor & outdated cache");
            let (doctor, (outdated, _)) = tokio::join!(
                registry.detect_all(),
                registry.outdated_all(&[], config)
            );
            spinner.finish().await;
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let cache = StatusCache {
                updated_at_epoch_secs: now,
                doctor,
                outdated,
            };
            match cache.save() {
                Ok(()) => {
                    if json_mode {
                        print_json_ok(
                            serde_json::json!({
                                "file": cache_path.display().to_string(),
                                "providers": cache.doctor.len(),
                                "outdated": cache.outdated.len()
                            }),
                            warnings,
                        );
                    } else {
                        println!(
                            "Warmed cache ({} providers, {} outdated) at {}",
                            cache.doctor.len(),
                            cache.outdated.len(),
                            cache_path.display()
                        );
                    }
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    emit_error(json_mode, "CACHE_WRITE_FAILED", &err, None);
                    ExitCode::FAILURE
                }
            }
        }
        CacheAction::Status => {
            let loaded = StatusCache::load();
            if json_mode {
                print_json_ok(
                    serde_json::json!({
                        "file": cache_path.display().to_string(),
                        "exists": loaded.is_some(),
                        "updated_at_epoch_secs": loaded.as_ref().map(|c| c.updated_at_epoch_secs),
                        "providers": loaded.as_ref().map(|c| c.doctor.len()),
                        "outdated": loaded.as_ref().map(|c| c.outdated.len()),
                    }),
                    warnings,
                );
            } else if let Some(c) = loaded {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let age = now.saturating_sub(c.updated_at_epoch_secs);
                println!("Cache file: {}", cache_path.display());
                println!("Age:        {age}s");
                println!("Providers:  {}", c.doctor.len());
                println!("Outdated:   {}", c.outdated.len());
            } else {
                println!("Cache empty ({}). Run `blazy cache warm` to populate.", cache_path.display());
            }
            ExitCode::SUCCESS
        }
        CacheAction::Clear => {
            if cache_path.exists() {
                let _ = std::fs::remove_file(&cache_path);
            }
            if json_mode {
                print_json_ok(serde_json::json!({ "cleared": true }), warnings);
            } else {
                println!("Cleared cache at {}", cache_path.display());
            }
            ExitCode::SUCCESS
        }
    }
}

pub fn match_catalog_from_prompt(prompt: &str) -> Vec<String> {
    let lower = prompt.to_ascii_lowercase();
    let tokens: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_')
        .filter(|t| t.len() >= 2)
        .collect();

    let stop = ["install", "setup", "set", "want", "need", "with", "and", "for", "the", "tool", "tools", "fast", "best", "please", "without", "admin"];
    let mut scored: Vec<(usize, String)> = Vec::new();

    for entry in catalog::all_entries() {
        let mut score = 0usize;
        let can_l = entry.canonical.to_ascii_lowercase();
        let sum_l = entry.summary.to_ascii_lowercase();

        for tok in &tokens {
            if stop.contains(tok) {
                continue;
            }
            if can_l == *tok || entry.aliases.iter().any(|a| a.eq_ignore_ascii_case(tok)) {
                score += 100;
            } else if can_l.contains(tok) {
                score += 25;
            } else if sum_l.split_whitespace().any(|w| w.trim_matches(|c: char| !c.is_ascii_alphanumeric()) == *tok) {
                score += 15;
            }
        }
        if score >= 15 {
            scored.push((score, entry.canonical.clone()));
        }
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    scored.into_iter().take(6).map(|(_, name)| name).collect()
}

pub async fn run_ask_command(
    prompt: &str,
    dry_run: bool,
    json_mode: bool,
    yes: bool,
    config: &BlazyConfig,
    warnings: Vec<String>,
    registry: &ProviderRegistry,
) -> ExitCode {
    let matched = match_catalog_from_prompt(prompt);
    if matched.is_empty() {
        emit_error(
            json_mode,
            "NO_TOOLS_MATCHED",
            &format!("Could not match any catalog tools for '{prompt}'."),
            Some("Try mentioning tool names or keywords like 'grep', 'python', 'linter', 'docker', 'rust', or 'json'.".to_string()),
        );
        return ExitCode::FAILURE;
    }

    let mut plans = Vec::new();
    for tool in &matched {
        if let Ok((plan, _)) = registry
            .resolve_and_plan(crate::model::ActionKind::Add, tool, None, config)
            .await
        {
            plans.push(plan);
        }
    }

    if dry_run || (!yes && !json_mode && !crate::output::stdin_is_tty()) {
        if json_mode {
            print_json_ok(
                serde_json::json!({ "prompt": prompt, "matched_tools": matched, "plans": plans }),
                warnings,
            );
        } else {
            println!("Matched tools for \"{prompt}\": {}", matched.join(", "));
            for p in &plans {
                println!("  - {}:{} -> {}", p.provider_label(), p.target, p.command_line());
            }
        }
        return ExitCode::SUCCESS;
    }

    if !json_mode && !yes {
        println!("Matched tools for \"{prompt}\": {}", matched.join(", "));
        for p in &plans {
            println!("  - {}:{} -> {}", p.provider_label(), p.target, p.command_line());
        }
        if !super::confirm_prompt("\nInstall these tools? [y/N]: ") {
            println!("Aborted.");
            return ExitCode::SUCCESS;
        }
    }

    let mut results = Vec::new();
    let mut all_ok = true;
    for plan in plans {
        match registry.execute_plan(plan, config, config.allow_elevation).await {
            Ok(res) => {
                if !res.success {
                    all_ok = false;
                }
                if !json_mode {
                    crate::output::print_result_human(&res);
                }
                results.push(res);
            }
            Err(err) => {
                all_ok = false;
                if !json_mode {
                    eprintln!("error: {err}");
                }
            }
        }
    }
    if json_mode {
        print_json_ok(serde_json::json!({ "ok": all_ok, "results": results }), warnings);
    }
    if all_ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

pub async fn run_setup_command(
    source: &str,
    dry_run: bool,
    json_mode: bool,
    ndjson: bool,
    yes: bool,
    config: &BlazyConfig,
    warnings: Vec<String>,
    registry: &ProviderRegistry,
) -> ExitCode {
    let manifest_path = if std::path::Path::new(source).exists() {
        source.to_string()
    } else {
        let dest = std::env::temp_dir().join(format!("blazy_setup_{}.toml", std::process::id()));
        let dest_str = dest.to_string_lossy().to_string();
        let rc = run_cloud_command(
            crate::cli::CloudAction::Pull {
                id: source.to_string(),
                file: dest_str.clone(),
            },
            json_mode,
            config,
            vec![],
        )
        .await;
        if rc != ExitCode::SUCCESS {
            return rc;
        }
        dest_str
    };

    run_sync(
        &manifest_path,
        dry_run,
        false,
        json_mode,
        ndjson,
        yes,
        config,
        warnings,
        registry,
    )
    .await
}
