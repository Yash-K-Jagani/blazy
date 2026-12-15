use crate::model::ProviderId;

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
    parse_osv_batch_response(&out.stdout, &meta)
}

pub fn parse_osv_batch_response(
    stdout: &str,
    meta: &[(&crate::model::InstalledPackage, &str, String)],
) -> Result<Vec<CveFinding>, String> {
    let resp: serde_json::Value =
        serde_json::from_str(stdout).map_err(|e| format!("invalid OSV.dev JSON: {e}"))?;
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

