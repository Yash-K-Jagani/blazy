use crate::model::{
    ActionKind, ExecutionPlan, InstalledPackage, OutdatedPackage, PackageCandidate, PackageTarget,
    ProviderCapabilities, ProviderId, ProviderStatus,
};
use crate::providers::exec::{find_executable, first_non_empty_line, run_command};
use crate::providers::{score_match, Provider};
use async_trait::async_trait;

pub struct WingetProvider;

#[async_trait]
impl Provider for WingetProvider {
    fn id(&self) -> ProviderId {
        ProviderId::Winget
    }

    fn display_name(&self) -> &'static str {
        "Windows Package Manager (winget)"
    }

    fn bin_candidates(&self) -> &'static [&'static str] {
        &["winget"]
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

    async fn detect(&self) -> ProviderStatus {
        let exe = find_executable(&["winget"]);
        let mut notes = Vec::new();
        let version = if let Some(ref bin) = exe {
            match run_command(bin, &["--version".to_string()], 10).await {
                Ok(out) if out.success() => first_non_empty_line(&out.stdout),
                Ok(out) => {
                    notes.push(format!("winget --version exited with {:?}", out.exit_code));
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
        let bin = find_executable(&["winget"]).ok_or_else(|| "winget not found".to_string())?;
        let args = vec![
            "search".to_string(),
            query.to_string(),
            "--accept-source-agreements".to_string(),
        ];
        let out = run_command(&bin, &args, timeout_secs).await?;
        if !out.success() && out.stdout.trim().is_empty() {
            return Err(format!("winget search failed: {}", out.stderr.trim()));
        }
        Ok(parse_winget_table(&out.stdout, query))
    }

    async fn list(&self, timeout_secs: u64) -> Result<Vec<InstalledPackage>, String> {
        let bin = find_executable(&["winget"]).ok_or_else(|| "winget not found".to_string())?;
        let args = vec![
            "list".to_string(),
            "--accept-source-agreements".to_string(),
        ];
        let out = run_command(&bin, &args, timeout_secs).await?;
        if !out.success() {
            return Err(format!("winget list failed: {}", out.stderr.trim()));
        }
        Ok(parse_winget_installed(&out.stdout))
    }

    async fn outdated(&self, timeout_secs: u64) -> Result<Vec<OutdatedPackage>, String> {
        let bin = find_executable(&["winget"]).ok_or_else(|| "winget not found".to_string())?;
        let args = vec![
            "upgrade".to_string(),
            "--accept-source-agreements".to_string(),
        ];
        let out = run_command(&bin, &args, timeout_secs).await?;
        if !out.success() && out.stdout.trim().is_empty() {
            return Ok(Vec::new());
        }
        Ok(parse_winget_outdated(&out.stdout))
    }

    fn plan(&self, action: ActionKind, target: &PackageTarget) -> Result<ExecutionPlan, String> {
        let bin = find_executable(&["winget"]).unwrap_or_else(|| "winget".to_string());
        let mut args = match action {
            ActionKind::Add => vec![
                "install".to_string(),
                "--id".to_string(),
                target.name.clone(),
                "--accept-package-agreements".to_string(),
                "--accept-source-agreements".to_string(),
                "--silent".to_string(),
            ],
            ActionKind::Remove => vec![
                "uninstall".to_string(),
                "--id".to_string(),
                target.name.clone(),
                "--silent".to_string(),
            ],
            ActionKind::Update => {
                if target.name == "*" {
                    vec![
                        "upgrade".to_string(),
                        "--all".to_string(),
                        "--accept-package-agreements".to_string(),
                        "--accept-source-agreements".to_string(),
                        "--silent".to_string(),
                    ]
                } else {
                    vec![
                        "upgrade".to_string(),
                        "--id".to_string(),
                        target.name.clone(),
                        "--accept-package-agreements".to_string(),
                        "--accept-source-agreements".to_string(),
                        "--silent".to_string(),
                    ]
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
            reversible: true,
            notes: vec![
                "winget installers may trigger UAC elevation depending on package scope".to_string(),
            ],
        })
    }
}

fn parse_winget_table(stdout: &str, query: &str) -> Vec<PackageCandidate> {
    let mut results = Vec::new();
    let mut past_sep = false;

    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.chars().all(|c| c == '-') && trimmed.len() >= 10 {
            past_sep = true;
            continue;
        }
        if !past_sep {
            continue;
        }
        // Winget separates columns by 2+ spaces; split carefully.
        let cols: Vec<&str> = split_multi_space(trimmed);
        if cols.len() >= 2 {
            let name = cols[0].to_string();
            let id = cols[1].to_string();
            let version = cols.get(2).map(|v| (*v).to_string());
            let (exact_match, score) = score_match(&id, &name, query, 85);
            results.push(PackageCandidate {
                provider: ProviderId::Winget,
                id,
                name,
                version,
                description: None,
                exact_match,
                score,
            });
        }
    }
    results
}

fn parse_winget_installed(stdout: &str) -> Vec<InstalledPackage> {
    let mut results = Vec::new();
    let mut past_sep = false;

    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.chars().all(|c| c == '-') && trimmed.len() >= 10 {
            past_sep = true;
            continue;
        }
        if !past_sep {
            continue;
        }
        let cols: Vec<&str> = split_multi_space(trimmed);
        if cols.len() >= 2 {
            results.push(InstalledPackage {
                provider: ProviderId::Winget,
                id: cols[1].to_string(),
                name: cols[0].to_string(),
                version: cols.get(2).map(|v| (*v).to_string()),
            });
        }
    }
    results
}

fn parse_winget_outdated(stdout: &str) -> Vec<OutdatedPackage> {
    let mut results = Vec::new();
    let mut past_sep = false;

    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.chars().all(|c| c == '-') && trimmed.len() >= 10 {
            past_sep = true;
            continue;
        }
        if !past_sep || trimmed.contains("upgrades available") {
            continue;
        }
        let cols = split_multi_space(trimmed);
        if cols.len() >= 4 {
            results.push(OutdatedPackage {
                provider: ProviderId::Winget,
                id: cols[1].to_string(),
                name: cols[0].to_string(),
                current_version: Some(cols[2].to_string()),
                latest_version: Some(cols[3].to_string()),
            });
        }
    }
    results
}

fn split_multi_space(line: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b' ' && i + 1 < bytes.len() && bytes[i + 1] == b' ' {
            let slice = line[start..i].trim();
            if !slice.is_empty() {
                parts.push(slice);
            }
            while i < bytes.len() && bytes[i] == b' ' {
                i += 1;
            }
            start = i;
        } else {
            i += 1;
        }
    }
    if start < line.len() {
        let tail = line[start..].trim();
        if !tail.is_empty() {
            parts.push(tail);
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_winget_search_and_outdated() {
        let search_out = "\
Name       Id                        Version   Source
-----------------------------------------------------
ripgrep    BurntSushi.ripgrep.MSVC   14.1.1    winget
";
        let items = parse_winget_table(search_out, "ripgrep");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "BurntSushi.ripgrep.MSVC");
        assert_eq!(items[0].version.as_deref(), Some("14.1.1"));

        let up_out = "\
Name     Id            Version  Available  Source
-------------------------------------------------
Git      Git.Git       2.46.0   2.47.1     winget
1 upgrades available.
";
        let outdated = parse_winget_outdated(up_out);
        assert_eq!(outdated.len(), 1);
        assert_eq!(outdated[0].id, "Git.Git");
        assert_eq!(outdated[0].current_version.as_deref(), Some("2.46.0"));
        assert_eq!(outdated[0].latest_version.as_deref(), Some("2.47.1"));
    }
}
