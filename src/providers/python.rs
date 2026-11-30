use crate::model::{
    ActionKind, ExecutionPlan, InstalledPackage, OutdatedPackage, PackageCandidate, PackageTarget,
    ProviderCapabilities, ProviderId, ProviderStatus,
};
use crate::providers::exec::{find_executable, first_non_empty_line, run_command};
use crate::providers::Provider;
use async_trait::async_trait;
use serde::Deserialize;

pub struct PythonProvider {
    pub kind: PythonKind,
}

#[derive(Clone, Copy)]
pub enum PythonKind {
    Uv,
    Pip,
}

impl PythonKind {
    fn bin_candidates(self) -> &'static [&'static str] {
        match self {
            PythonKind::Uv => &["uv"],
            PythonKind::Pip => &["pip", "pip3"],
        }
    }
}

#[derive(Deserialize)]
struct PipListItem {
    name: String,
    version: Option<String>,
}

#[async_trait]
impl Provider for PythonProvider {
    fn id(&self) -> ProviderId {
        match self.kind {
            PythonKind::Uv => ProviderId::Uv,
            PythonKind::Pip => ProviderId::Pip,
        }
    }

    fn display_name(&self) -> &'static str {
        match self.kind {
            PythonKind::Uv => "uv (tools)",
            PythonKind::Pip => "pip",
        }
    }

    fn bin_candidates(&self) -> &'static [&'static str] {
        self.kind.bin_candidates()
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            supports_search: false,
            supports_list: true,
            supports_update_all: matches!(self.kind, PythonKind::Uv),
            supports_json: matches!(self.kind, PythonKind::Pip),
            may_require_elevation: false,
        }
    }

    async fn detect(&self) -> ProviderStatus {
        let exe = find_executable(self.kind.bin_candidates());
        let mut notes = Vec::new();
        let version = if let Some(ref bin) = exe {
            match run_command(bin, &["--version".to_string()], 10).await {
                Ok(out) if out.success() => first_non_empty_line(&out.stdout),
                Ok(out) => {
                    notes.push(format!("--version exited with {:?}", out.exit_code));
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

    async fn search(&self, _query: &str, _timeout_secs: u64) -> Result<Vec<PackageCandidate>, String> {
        // Neither uv nor pip has a built-in PyPI search CLI (`pip search` is disabled by PyPI).
        Ok(Vec::new())
    }

    async fn list(&self, timeout_secs: u64) -> Result<Vec<InstalledPackage>, String> {
        let bin = find_executable(self.kind.bin_candidates())
            .ok_or_else(|| format!("{} not found", self.id()))?;

        match self.kind {
            PythonKind::Uv => {
                let out = run_command(&bin, &["tool".to_string(), "list".to_string()], timeout_secs).await?;
                if !out.success() {
                    return Err(format!("uv tool list failed: {}", out.stderr.trim()));
                }
                Ok(out
                    .stdout
                    .lines()
                    .filter(|l| !l.starts_with('-') && !l.trim().is_empty())
                    .filter_map(|line| {
                        let cols: Vec<&str> = line.split_whitespace().collect();
                        if cols.is_empty() {
                            return None;
                        }
                        let name = cols[0].to_string();
                        let version = cols.get(1).map(|v| v.trim_start_matches('v').to_string());
                        Some(InstalledPackage {
                            provider: ProviderId::Uv,
                            id: name.clone(),
                            name,
                            version,
                        })
                    })
                    .collect())
            }
            PythonKind::Pip => {
                let args = vec![
                    "list".to_string(),
                    "--format=json".to_string(),
                ];
                let out = run_command(&bin, &args, timeout_secs).await?;
                if !out.success() {
                    return Err(format!("pip list failed: {}", out.stderr.trim()));
                }
                let items: Vec<PipListItem> = serde_json::from_str(&out.stdout)
                    .map_err(|e| format!("invalid pip list json: {e}"))?;
                Ok(items
                    .into_iter()
                    .map(|item| InstalledPackage {
                        provider: ProviderId::Pip,
                        id: item.name.clone(),
                        name: item.name,
                        version: item.version,
                    })
                    .collect())
            }
        }
    }

    async fn outdated(&self, timeout_secs: u64) -> Result<Vec<OutdatedPackage>, String> {
        if !matches!(self.kind, PythonKind::Pip) {
            return Ok(Vec::new());
        }
        let bin = find_executable(self.kind.bin_candidates())
            .ok_or_else(|| format!("{} not found", self.id()))?;
        let args = vec![
            "list".to_string(),
            "--outdated".to_string(),
            "--format=json".to_string(),
        ];
        let out = run_command(&bin, &args, timeout_secs).await?;
        if !out.success() || out.stdout.trim().is_empty() {
            return Ok(Vec::new());
        }
        let Ok(items) = serde_json::from_str::<Vec<serde_json::Value>>(&out.stdout) else {
            return Ok(Vec::new());
        };
        Ok(items
            .into_iter()
            .filter_map(|item| {
                let name = item.get("name")?.as_str()?.to_string();
                Some(OutdatedPackage {
                    provider: ProviderId::Pip,
                    id: name.clone(),
                    name,
                    current_version: item.get("version").and_then(|v| v.as_str()).map(ToString::to_string),
                    latest_version: item.get("latest_version").and_then(|v| v.as_str()).map(ToString::to_string),
                })
            })
            .collect())
    }

    fn plan(&self, action: ActionKind, target: &PackageTarget) -> Result<ExecutionPlan, String> {
        let bin = find_executable(self.kind.bin_candidates())
            .unwrap_or_else(|| self.id().as_str().to_string());

        let spec = match (&target.version, action) {
            (Some(ver), ActionKind::Add) => format!("{}=={ver}", target.name),
            _ => target.name.clone(),
        };

        let args = match (self.kind, action) {
            (PythonKind::Uv, ActionKind::Add) => {
                vec!["tool".to_string(), "install".to_string(), spec.clone()]
            }
            (PythonKind::Uv, ActionKind::Remove) => {
                vec!["tool".to_string(), "uninstall".to_string(), target.name.clone()]
            }
            (PythonKind::Uv, ActionKind::Update) => {
                if target.name == "*" {
                    vec!["tool".to_string(), "upgrade".to_string(), "--all".to_string()]
                } else {
                    vec!["tool".to_string(), "upgrade".to_string(), target.name.clone()]
                }
            }
            (PythonKind::Pip, ActionKind::Add) => {
                vec!["install".to_string(), spec.clone()]
            }
            (PythonKind::Pip, ActionKind::Remove) => {
                vec!["uninstall".to_string(), "-y".to_string(), target.name.clone()]
            }
            (PythonKind::Pip, ActionKind::Update) => {
                if target.name == "*" {
                    return Err("pip does not support updating all packages in one command; specify a package name".to_string());
                }
                vec!["install".to_string(), "--upgrade".to_string(), target.name.clone()]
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
            notes: vec![match self.kind {
                PythonKind::Uv => "Installs isolated Python CLI tool via `uv tool`".to_string(),
                PythonKind::Pip => "Installs into the active Python environment".to_string(),
            }],
        })
    }
}
