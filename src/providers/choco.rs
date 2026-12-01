use crate::model::{
    ActionKind, ExecutionPlan, InstalledPackage, OutdatedPackage, PackageCandidate, PackageTarget,
    ProviderCapabilities, ProviderId,
};
use crate::providers::exec::{find_executable, run_command};
use crate::providers::{score_match, Provider};
use async_trait::async_trait;

pub struct ChocoProvider;

#[async_trait]
impl Provider for ChocoProvider {
    fn id(&self) -> ProviderId {
        ProviderId::Choco
    }

    fn display_name(&self) -> &'static str {
        "Chocolatey"
    }

    fn bin_candidates(&self) -> &'static [&'static str] {
        &["choco"]
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            supports_search: true,
            supports_list: true,
            supports_update_all: true,
            supports_json: false,
            may_require_elevation: true,
        }
    }

    async fn search(&self, query: &str, timeout_secs: u64) -> Result<Vec<PackageCandidate>, String> {
        let bin = find_executable(&["choco"]).ok_or_else(|| "choco not found".to_string())?;
        let args = vec![
            "search".to_string(),
            query.to_string(),
            "--limit-output".to_string(),
        ];
        let out = run_command(&bin, &args, timeout_secs).await?;
        if !out.success() && out.stdout.trim().is_empty() {
            return Err(format!("choco search failed: {}", out.stderr.trim()));
        }
        Ok(parse_choco_pipe(&out.stdout, query))
    }

    async fn list(&self, timeout_secs: u64) -> Result<Vec<InstalledPackage>, String> {
        let bin = find_executable(&["choco"]).ok_or_else(|| "choco not found".to_string())?;
        let args = vec!["list".to_string(), "--limit-output".to_string()];
        let out = run_command(&bin, &args, timeout_secs).await?;
        if !out.success() {
            return Err(format!("choco list failed: {}", out.stderr.trim()));
        }
        Ok(out
            .stdout
            .lines()
            .filter_map(|line| {
                let (name, ver) = line.trim().split_once('|')?;
                Some(InstalledPackage {
                    provider: ProviderId::Choco,
                    id: name.to_string(),
                    name: name.to_string(),
                    version: Some(ver.to_string()),
                })
            })
            .collect())
    }

    async fn outdated(&self, timeout_secs: u64) -> Result<Vec<OutdatedPackage>, String> {
        let bin = find_executable(&["choco"]).ok_or_else(|| "choco not found".to_string())?;
        let args = vec!["outdated".to_string(), "-r".to_string()];
        let out = run_command(&bin, &args, timeout_secs).await?;
        if !out.success() && out.stdout.trim().is_empty() {
            return Ok(Vec::new());
        }
        Ok(out
            .stdout
            .lines()
            .filter_map(|line| {
                let cols: Vec<&str> = line.trim().split('|').collect();
                if cols.len() >= 3 {
                    Some(OutdatedPackage {
                        provider: ProviderId::Choco,
                        id: cols[0].to_string(),
                        name: cols[0].to_string(),
                        current_version: Some(cols[1].to_string()),
                        latest_version: Some(cols[2].to_string()),
                    })
                } else {
                    None
                }
            })
            .collect())
    }

    fn plan(&self, action: ActionKind, target: &PackageTarget) -> Result<ExecutionPlan, String> {
        let bin = find_executable(&["choco"]).unwrap_or_else(|| "choco".to_string());
        let mut args = match action {
            ActionKind::Add => vec!["install".to_string(), target.name.clone(), "-y".to_string()],
            ActionKind::Remove => {
                vec!["uninstall".to_string(), target.name.clone(), "-y".to_string()]
            }
            ActionKind::Update => {
                if target.name == "*" {
                    vec!["upgrade".to_string(), "all".to_string(), "-y".to_string()]
                } else {
                    vec!["upgrade".to_string(), target.name.clone(), "-y".to_string()]
                }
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
            requires_elevation: true,
            custom_provider: None,
            reversible: true,
            notes: vec!["Chocolatey typically requires an elevated administrator shell".to_string()],
        })
    }
}

fn parse_choco_pipe(stdout: &str, query: &str) -> Vec<PackageCandidate> {
    stdout
        .lines()
        .filter_map(|line| {
            let (name, ver) = line.trim().split_once('|')?;
            let (exact_match, score) = score_match(name, name, query, 80);
            Some(PackageCandidate {
                provider: ProviderId::Choco,
                id: name.to_string(),
                name: name.to_string(),
                version: Some(ver.to_string()),
                description: None,
                exact_match,
                score,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_choco_pipe_search() {
        let items = parse_choco_pipe("ripgrep|14.1.1\nfd|10.2.0\n", "ripgrep");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "ripgrep");
        assert!(items[0].exact_match);
    }
}
