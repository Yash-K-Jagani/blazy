use crate::model::{
    ActionKind, ExecutionPlan, InstalledPackage, PackageCandidate, PackageTarget,
    ProviderCapabilities, ProviderId, ProviderStatus,
};
use crate::providers::exec::{find_executable, first_non_empty_line, run_command};
use crate::providers::{score_match, Provider};
use async_trait::async_trait;

pub struct CargoProvider;

#[async_trait]
impl Provider for CargoProvider {
    fn id(&self) -> ProviderId {
        ProviderId::Cargo
    }

    fn display_name(&self) -> &'static str {
        "Cargo (crates.io)"
    }

    fn bin_candidates(&self) -> &'static [&'static str] {
        &["cargo"]
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            supports_search: true,
            supports_list: true,
            supports_update_all: false,
            supports_json: false,
            may_require_elevation: false,
        }
    }

    async fn detect(&self) -> ProviderStatus {
        let exe = find_executable(&["cargo"]);
        let mut notes = Vec::new();
        let version = if let Some(ref bin) = exe {
            match run_command(bin, &["--version".to_string()], 10).await {
                Ok(out) if out.success() => first_non_empty_line(&out.stdout),
                Ok(out) => {
                    notes.push(format!("cargo --version exited with {:?}", out.exit_code));
                    None
                }
                Err(err) => {
                    notes.push(err);
                    None
                }
            }
        } else {
            None
        };

        ProviderStatus {
            id: self.id(),
            display_name: self.display_name().to_string(),
            category: self.id().category(),
            available: exe.is_some(),
            version,
            executable: exe,
            capabilities: self.capabilities(),
            notes,
        }
    }

    async fn search(&self, query: &str, timeout_secs: u64) -> Result<Vec<PackageCandidate>, String> {
        let bin = find_executable(&["cargo"]).ok_or_else(|| "cargo not found".to_string())?;
        let args = vec![
            "search".to_string(),
            query.to_string(),
            "--limit".to_string(),
            "10".to_string(),
        ];
        let out = run_command(&bin, &args, timeout_secs).await?;
        if !out.success() {
            return Err(format!("cargo search failed: {}", out.stderr.trim()));
        }

        let mut results = Vec::new();
        for line in out.stdout.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with("...") {
                continue;
            }
            // Format: `ripgrep = "14.1.1"    # line-oriented search tool`
            if let Some((left, rest)) = trimmed.split_once('=') {
                let name = left.trim().to_string();
                let (ver_part, desc_part) = rest.split_once('#').unwrap_or((rest, ""));
                let version = ver_part.trim().trim_matches('"').to_string();
                let desc = desc_part.trim();
                let description = if desc.is_empty() {
                    None
                } else {
                    Some(desc.to_string())
                };
                let (exact_match, score) = score_match(&name, &name, query, 72);
                results.push(PackageCandidate {
                    provider: ProviderId::Cargo,
                    id: name.clone(),
                    name,
                    version: Some(version),
                    description,
                    exact_match,
                    score,
                });
            }
        }
        Ok(results)
    }

    async fn list(&self, timeout_secs: u64) -> Result<Vec<InstalledPackage>, String> {
        let bin = find_executable(&["cargo"]).ok_or_else(|| "cargo not found".to_string())?;
        let args = vec!["install".to_string(), "--list".to_string()];
        let out = run_command(&bin, &args, timeout_secs).await?;
        if !out.success() {
            return Err(format!("cargo install --list failed: {}", out.stderr.trim()));
        }

        let mut results = Vec::new();
        for line in out.stdout.lines() {
            // Top-level crate lines are not indented and look like: `ripgrep v14.1.1:`
            if !line.starts_with(' ') && line.contains(" v") {
                let trimmed = line.trim().trim_end_matches(':');
                let mut parts = trimmed.split_whitespace();
                if let (Some(name), Some(ver)) = (parts.next(), parts.next()) {
                    results.push(InstalledPackage {
                        provider: ProviderId::Cargo,
                        id: name.to_string(),
                        name: name.to_string(),
                        version: Some(ver.trim_start_matches('v').trim_end_matches(':').to_string()),
                    });
                }
            }
        }
        Ok(results)
    }

    fn plan(&self, action: ActionKind, target: &PackageTarget) -> Result<ExecutionPlan, String> {
        let bin = find_executable(&["cargo"]).unwrap_or_else(|| "cargo".to_string());
        let mut args = match action {
            ActionKind::Add => vec!["install".to_string(), target.name.clone()],
            ActionKind::Remove => vec!["uninstall".to_string(), target.name.clone()],
            ActionKind::Update => {
                if target.name == "*" {
                    return Err("cargo does not support updating all installed binaries natively; specify a crate name".to_string());
                }
                vec![
                    "install".to_string(),
                    target.name.clone(),
                    "--force".to_string(),
                ]
            }
        };

        if let (Some(ver), ActionKind::Add) = (&target.version, action) {
            args.push("--version".to_string());
            args.push(ver.clone());
        }

        Ok(ExecutionPlan {
            action,
            target: target.name.clone(),
            provider: self.id(),
            command: bin,
            args,
            requires_elevation: false,
            reversible: true,
            notes: vec!["Compiles and installs Rust binary into ~/.cargo/bin".to_string()],
        })
    }
}
