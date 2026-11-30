use crate::model::{
    ActionKind, ExecutionPlan, InstalledPackage, PackageCandidate, PackageTarget,
    ProviderCapabilities, ProviderId, ProviderStatus,
};
use crate::providers::exec::{find_executable, first_non_empty_line, run_command};
use crate::providers::{score_match, Provider};
use async_trait::async_trait;

#[derive(Clone, Copy)]
pub enum LangKind {
    Bun,
    Go,
    Dotnet,
}

pub struct LangProvider {
    pub kind: LangKind,
}

impl LangKind {
    fn bin(self) -> &'static str {
        match self {
            LangKind::Bun => "bun",
            LangKind::Go => "go",
            LangKind::Dotnet => "dotnet",
        }
    }
}

#[async_trait]
impl Provider for LangProvider {
    fn id(&self) -> ProviderId {
        match self.kind {
            LangKind::Bun => ProviderId::Bun,
            LangKind::Go => ProviderId::Go,
            LangKind::Dotnet => ProviderId::Dotnet,
        }
    }

    fn display_name(&self) -> &'static str {
        match self.kind {
            LangKind::Bun => "Bun (global)",
            LangKind::Go => "Go (go install)",
            LangKind::Dotnet => ".NET (dotnet tool)",
        }
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            supports_search: matches!(self.kind, LangKind::Dotnet),
            supports_list: true,
            supports_update_all: matches!(self.kind, LangKind::Bun),
            supports_json: false,
            may_require_elevation: false,
        }
    }

    async fn detect(&self) -> ProviderStatus {
        let bin_name = self.kind.bin();
        let exe = find_executable(&[bin_name]);
        let version_arg = match self.kind {
            LangKind::Go => "version",
            _ => "--version",
        };
        let mut notes = Vec::new();
        let version = if let Some(ref bin) = exe {
            match run_command(bin, &[version_arg.to_string()], 10).await {
                Ok(out) if out.success() => first_non_empty_line(&out.stdout),
                Ok(out) => {
                    notes.push(format!("{bin_name} {version_arg} exited with {:?}", out.exit_code));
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
        if !matches!(self.kind, LangKind::Dotnet) {
            return Ok(Vec::new());
        }
        let bin = find_executable(&["dotnet"]).ok_or_else(|| "dotnet not found".to_string())?;
        let out = run_command(
            &bin,
            &["tool".to_string(), "search".to_string(), query.to_string()],
            timeout_secs,
        )
        .await?;
        if !out.success() {
            return Ok(Vec::new());
        }
        let mut results = Vec::new();
        for line in out.stdout.lines().skip(2) {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() >= 2 {
                let id = cols[0].to_string();
                let ver = cols[1].to_string();
                let (exact_match, score) = score_match(&id, &id, query, 70);
                results.push(PackageCandidate {
                    provider: ProviderId::Dotnet,
                    id: id.clone(),
                    name: id,
                    version: Some(ver),
                    description: None,
                    exact_match,
                    score,
                });
            }
        }
        Ok(results)
    }

    async fn list(&self, timeout_secs: u64) -> Result<Vec<InstalledPackage>, String> {
        let bin = find_executable(&[self.kind.bin()])
            .ok_or_else(|| format!("{} not found", self.kind.bin()))?;
        match self.kind {
            LangKind::Bun => {
                let out = run_command(
                    &bin,
                    &["pm".to_string(), "ls".to_string(), "-g".to_string()],
                    timeout_secs,
                )
                .await?;
                if !out.success() {
                    return Ok(Vec::new());
                }
                Ok(out
                    .stdout
                    .lines()
                    .filter_map(|line| {
                        let cleaned = line.trim().trim_start_matches("├── ").trim_start_matches("└── ");
                        let (name, ver) = cleaned.rsplit_once('@')?;
                        if name.is_empty() {
                            return None;
                        }
                        Some(InstalledPackage {
                            provider: ProviderId::Bun,
                            id: name.to_string(),
                            name: name.to_string(),
                            version: Some(ver.to_string()),
                        })
                    })
                    .collect())
            }
            LangKind::Go => Ok(Vec::new()),
            LangKind::Dotnet => {
                let out = run_command(
                    &bin,
                    &["tool".to_string(), "list".to_string(), "-g".to_string()],
                    timeout_secs,
                )
                .await?;
                if !out.success() {
                    return Ok(Vec::new());
                }
                Ok(out
                    .stdout
                    .lines()
                    .skip(2)
                    .filter_map(|line| {
                        let cols: Vec<&str> = line.split_whitespace().collect();
                        if cols.len() >= 2 {
                            Some(InstalledPackage {
                                provider: ProviderId::Dotnet,
                                id: cols[0].to_string(),
                                name: cols[0].to_string(),
                                version: Some(cols[1].to_string()),
                            })
                        } else {
                            None
                        }
                    })
                    .collect())
            }
        }
    }

    fn plan(&self, action: ActionKind, target: &PackageTarget) -> Result<ExecutionPlan, String> {
        let bin_name = self.kind.bin();
        let bin = find_executable(&[bin_name]).unwrap_or_else(|| bin_name.to_string());
        let spec = match (&target.version, action) {
            (Some(ver), ActionKind::Add) => format!("{}@{ver}", target.name),
            _ => target.name.clone(),
        };

        let args = match (self.kind, action) {
            (LangKind::Bun, ActionKind::Add) => {
                vec!["add".into(), "-g".into(), spec.clone()]
            }
            (LangKind::Bun, ActionKind::Remove) => {
                vec!["remove".into(), "-g".into(), target.name.clone()]
            }
            (LangKind::Bun, ActionKind::Update) => {
                if target.name == "*" {
                    vec!["update".into(), "-g".into()]
                } else {
                    vec!["update".into(), "-g".into(), target.name.clone()]
                }
            }
            (LangKind::Go, ActionKind::Add) | (LangKind::Go, ActionKind::Update) => {
                if target.name == "*" {
                    return Err("go does not support updating all binaries at once; specify a module path".to_string());
                }
                let pkg = if target.name.contains('@') {
                    target.name.clone()
                } else if let Some(ver) = &target.version {
                    format!("{}@{ver}", target.name)
                } else {
                    format!("{}@latest", target.name)
                };
                vec!["install".into(), pkg]
            }
            (LangKind::Go, ActionKind::Remove) => {
                return Err("go does not have a built-in `go uninstall` command".to_string());
            }
            (LangKind::Dotnet, ActionKind::Add) => {
                vec!["tool".into(), "install".into(), "-g".into(), target.name.clone()]
            }
            (LangKind::Dotnet, ActionKind::Remove) => {
                vec!["tool".into(), "uninstall".into(), "-g".into(), target.name.clone()]
            }
            (LangKind::Dotnet, ActionKind::Update) => {
                if target.name == "*" {
                    return Err("dotnet tool does not support updating all tools in one command".to_string());
                }
                vec!["tool".into(), "update".into(), "-g".into(), target.name.clone()]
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
            notes: vec![format!("Language toolchain provider ({bin_name})")],
        })
    }
}
