use crate::model::{
    ActionKind, ExecutionPlan, InstalledPackage, OutdatedPackage, PackageCandidate, PackageTarget,
    ProviderCapabilities, ProviderId, ProviderStatus,
};
use crate::providers::exec::{find_executable, first_non_empty_line, run_command};
use crate::providers::{score_match, Provider};
use async_trait::async_trait;
use serde::Deserialize;
use std::collections::HashMap;

pub struct NodeProvider {
    pub kind: NodeKind,
}

#[derive(Clone, Copy)]
pub enum NodeKind {
    Npm,
    Pnpm,
}

impl NodeKind {
    fn bin_name(self) -> &'static str {
        match self {
            NodeKind::Npm => "npm",
            NodeKind::Pnpm => "pnpm",
        }
    }
}

#[derive(Deserialize)]
struct NpmSearchItem {
    name: String,
    version: Option<String>,
    description: Option<String>,
}

#[derive(Deserialize)]
struct NpmListRoot {
    dependencies: Option<HashMap<String, NpmListDep>>,
}

#[derive(Deserialize)]
struct NpmListDep {
    version: Option<String>,
}

#[derive(Deserialize)]
struct PnpmListEntry {
    dependencies: Option<HashMap<String, NpmListDep>>,
}

#[async_trait]
impl Provider for NodeProvider {
    fn id(&self) -> ProviderId {
        match self.kind {
            NodeKind::Npm => ProviderId::Npm,
            NodeKind::Pnpm => ProviderId::Pnpm,
        }
    }

    fn display_name(&self) -> &'static str {
        match self.kind {
            NodeKind::Npm => "npm (global)",
            NodeKind::Pnpm => "pnpm (global)",
        }
    }

    fn bin_candidates(&self) -> &'static [&'static str] {
        match self.kind {
            NodeKind::Npm => &["npm"],
            NodeKind::Pnpm => &["pnpm"],
        }
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            supports_search: true,
            supports_list: true,
            supports_update_all: true,
            supports_json: true,
            may_require_elevation: false,
        }
    }

    async fn detect(&self) -> ProviderStatus {
        let bin_name = self.kind.bin_name();
        let exe = find_executable(&[bin_name]);
        let mut notes = Vec::new();
        let version = if let Some(ref bin) = exe {
            match run_command(bin, &["--version".to_string()], 10).await {
                Ok(out) if out.success() => first_non_empty_line(&out.stdout),
                Ok(out) => {
                    notes.push(format!("{bin_name} --version exited with {:?}", out.exit_code));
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
        // pnpm does not have a built-in `pnpm search`; use `npm search --json` if npm is available.
        let search_bin = match self.kind {
            NodeKind::Npm => find_executable(&["npm"]),
            NodeKind::Pnpm => find_executable(&["npm"]),
        }
        .ok_or_else(|| "npm not found for registry search".to_string())?;

        let args = vec![
            "search".to_string(),
            query.to_string(),
            "--json".to_string(),
            "--searchlimit=15".to_string(),
        ];
        let out = run_command(&search_bin, &args, timeout_secs).await?;
        if !out.success() {
            return Err(format!("npm search failed: {}", out.stderr.trim()));
        }

        let items: Vec<NpmSearchItem> =
            serde_json::from_str(&out.stdout).map_err(|e| format!("invalid npm search json: {e}"))?;
        let base = match self.kind {
            NodeKind::Pnpm => 75,
            NodeKind::Npm => 70,
        };
        Ok(items
            .into_iter()
            .map(|item| {
                let (exact_match, score) = score_match(&item.name, &item.name, query, base);
                PackageCandidate {
                    provider: self.id(),
                    id: item.name.clone(),
                    name: item.name,
                    version: item.version,
                    description: item.description,
                    exact_match,
                    score,
                }
            })
            .collect())
    }

    async fn list(&self, timeout_secs: u64) -> Result<Vec<InstalledPackage>, String> {
        let bin = find_executable(&[self.kind.bin_name()])
            .ok_or_else(|| format!("{} not found", self.kind.bin_name()))?;
        let args = vec![
            "list".to_string(),
            "-g".to_string(),
            "--depth=0".to_string(),
            "--json".to_string(),
        ];
        let out = run_command(&bin, &args, timeout_secs).await?;
        if !out.success() && out.stdout.trim().is_empty() {
            return Err(format!("{} list failed: {}", self.kind.bin_name(), out.stderr.trim()));
        }

        let mut packages = Vec::new();
        match self.kind {
            NodeKind::Npm => {
                if let Ok(root) = serde_json::from_str::<NpmListRoot>(&out.stdout) {
                    if let Some(deps) = root.dependencies {
                        for (name, dep) in deps {
                            packages.push(InstalledPackage {
                                provider: ProviderId::Npm,
                                id: name.clone(),
                                name,
                                version: dep.version,
                            });
                        }
                    }
                }
            }
            NodeKind::Pnpm => {
                if let Ok(entries) = serde_json::from_str::<Vec<PnpmListEntry>>(&out.stdout) {
                    for entry in entries {
                        if let Some(deps) = entry.dependencies {
                            for (name, dep) in deps {
                                packages.push(InstalledPackage {
                                    provider: ProviderId::Pnpm,
                                    id: name.clone(),
                                    name,
                                    version: dep.version,
                                });
                            }
                        }
                    }
                }
            }
        }
        Ok(packages)
    }

    async fn outdated(&self, timeout_secs: u64) -> Result<Vec<OutdatedPackage>, String> {
        let bin = find_executable(&[self.kind.bin_name()])
            .ok_or_else(|| format!("{} not found", self.kind.bin_name()))?;
        let args = match self.kind {
            NodeKind::Npm => vec!["outdated".into(), "-g".into(), "--json".into()],
            NodeKind::Pnpm => vec!["outdated".into(), "-g".into(), "--format".into(), "json".into()],
        };
        // npm/pnpm outdated exits with 1 when updates exist
        let out = run_command(&bin, &args, timeout_secs).await?;
        if out.stdout.trim().is_empty() {
            return Ok(Vec::new());
        }
        let Ok(map) = serde_json::from_str::<HashMap<String, serde_json::Value>>(&out.stdout) else {
            return Ok(Vec::new());
        };
        Ok(map
            .into_iter()
            .map(|(name, val)| OutdatedPackage {
                provider: self.id(),
                id: name.clone(),
                name,
                current_version: val.get("current").and_then(|v| v.as_str()).map(ToString::to_string),
                latest_version: val.get("latest").and_then(|v| v.as_str()).map(ToString::to_string),
            })
            .collect())
    }

    fn plan(&self, action: ActionKind, target: &PackageTarget) -> Result<ExecutionPlan, String> {
        let bin_name = self.kind.bin_name();
        let bin = find_executable(&[bin_name]).unwrap_or_else(|| bin_name.to_string());
        let spec = match (&target.version, action) {
            (Some(ver), ActionKind::Add) => format!("{}@{ver}", target.name),
            _ => target.name.clone(),
        };

        let args = match (self.kind, action) {
            (NodeKind::Npm, ActionKind::Add) => {
                vec!["install".to_string(), "-g".to_string(), spec.clone()]
            }
            (NodeKind::Npm, ActionKind::Remove) => {
                vec!["uninstall".to_string(), "-g".to_string(), spec.clone()]
            }
            (NodeKind::Npm, ActionKind::Update) => {
                if spec == "*" {
                    vec!["update".to_string(), "-g".to_string()]
                } else {
                    vec!["update".to_string(), "-g".to_string(), spec.clone()]
                }
            }
            (NodeKind::Pnpm, ActionKind::Add) => {
                vec!["add".to_string(), "-g".to_string(), spec.clone()]
            }
            (NodeKind::Pnpm, ActionKind::Remove) => {
                vec!["remove".to_string(), "-g".to_string(), spec.clone()]
            }
            (NodeKind::Pnpm, ActionKind::Update) => {
                if spec == "*" {
                    vec!["update".to_string(), "-g".to_string()]
                } else {
                    vec!["update".to_string(), "-g".to_string(), spec.clone()]
                }
            }
        };

        Ok(ExecutionPlan {
            action,
            target: spec,
            provider: self.id(),
            command: bin,
            args,
            requires_elevation: false,
            reversible: true,
            notes: vec![format!("Targets global {bin_name} packages")],
        })
    }
}
