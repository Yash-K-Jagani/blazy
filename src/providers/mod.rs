pub mod cargo_pm;
pub mod choco;
pub mod exec;
pub mod github;
pub mod lang;
pub mod node;
pub mod python;
pub mod scoop;
pub mod unix;
pub mod winget;

use crate::catalog;
use crate::config::BlazyConfig;
use crate::model::{
    ActionKind, ActionResult, ExecutionPlan, InstalledPackage, OutdatedPackage, PackageCandidate,
    PackageTarget, ProviderCapabilities, ProviderId, ProviderStatus,
};
use crate::providers::cargo_pm::CargoProvider;
use crate::providers::choco::ChocoProvider;
use crate::providers::exec::{
    find_executable, first_non_empty_line, run_command, run_command_streaming,
};
use crate::providers::github::GithubProvider;
use crate::providers::lang::{LangKind, LangProvider};
use crate::providers::node::{NodeKind, NodeProvider};
use crate::providers::python::{PythonKind, PythonProvider};
use crate::providers::scoop::ScoopProvider;
use crate::providers::unix::{UnixKind, UnixProvider};
use crate::providers::winget::WingetProvider;
use async_trait::async_trait;
use std::sync::Arc;
use tokio::task::JoinSet;

#[async_trait]
pub trait Provider: Send + Sync {
    fn id(&self) -> ProviderId;
    fn display_name(&self) -> &'static str;
    fn capabilities(&self) -> ProviderCapabilities;
    fn bin_candidates(&self) -> &'static [&'static str];
    fn version_arg(&self) -> &'static str {
        "--version"
    }
    fn parse_version(&self, stdout: &str) -> Option<String> {
        first_non_empty_line(stdout)
    }
    fn detect_fast(&self) -> ProviderStatus {
        let exe = if is_os_relevant(self.id()) {
            find_executable(self.bin_candidates())
        } else {
            None
        };
        ProviderStatus {
            id: self.id(),
            display_name: self.display_name().to_string(),
            category: self.id().category(),
            available: exe.is_some(),
            version: None,
            executable: exe,
            capabilities: self.capabilities(),
            notes: Vec::new(),
        }
    }
    async fn detect(&self) -> ProviderStatus {
        let exe = if is_os_relevant(self.id()) {
            find_executable(self.bin_candidates())
        } else {
            None
        };
        let mut notes = Vec::new();
        let version = if let Some(ref bin) = exe {
            let arg = self.version_arg();
            match run_command(bin, &[arg.to_string()], 10).await {
                Ok(out) if out.success() => self.parse_version(&out.stdout),
                Ok(out) => {
                    notes.push(format!("{arg} exited with {:?}", out.exit_code));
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
    async fn search(&self, query: &str, timeout_secs: u64) -> Result<Vec<PackageCandidate>, String>;
    async fn list(&self, timeout_secs: u64) -> Result<Vec<InstalledPackage>, String>;
    async fn outdated(&self, _timeout_secs: u64) -> Result<Vec<OutdatedPackage>, String> {
        Ok(Vec::new())
    }
    fn plan(&self, action: ActionKind, target: &PackageTarget) -> Result<ExecutionPlan, String>;
}

pub fn contains_ascii_ci(haystack: &str, needle: &str) -> bool {
    let n = needle.as_bytes();
    if n.is_empty() {
        return true;
    }
    let h = haystack.as_bytes();
    h.len() >= n.len() && h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n))
}

fn starts_with_ascii_ci(haystack: &str, prefix: &str) -> bool {
    let p = prefix.as_bytes();
    let h = haystack.as_bytes();
    h.len() >= p.len() && h[..p.len()].eq_ignore_ascii_case(p)
}

pub fn score_match(id: &str, name: &str, query: &str, base: u32) -> (bool, u32) {
    let q = query.trim();
    let exact = id.eq_ignore_ascii_case(q) || name.eq_ignore_ascii_case(q);
    let bonus = if exact {
        100
    } else if starts_with_ascii_ci(id, q) || starts_with_ascii_ci(name, q) {
        40
    } else if contains_ascii_ci(id, q) || contains_ascii_ci(name, q) {
        15
    } else {
        0
    };
    (exact, base + bonus)
}

pub fn filter_plausible_candidates(
    candidates: Vec<PackageCandidate>,
    query: &str,
) -> Vec<PackageCandidate> {
    let q = query.trim();
    if q.is_empty() {
        return candidates;
    }
    candidates
        .into_iter()
        .filter(|c| {
            c.exact_match || contains_ascii_ci(&c.id, q) || contains_ascii_ci(&c.name, q)
        })
        .collect()
}

fn is_os_relevant(id: ProviderId) -> bool {
    if cfg!(windows) {
        !matches!(
            id,
            ProviderId::Brew
                | ProviderId::Apt
                | ProviderId::Pacman
                | ProviderId::Dnf
                | ProviderId::Apk
                | ProviderId::Zypper
                | ProviderId::Snap
                | ProviderId::Flatpak
        )
    } else {
        !matches!(id, ProviderId::Scoop | ProviderId::Winget | ProviderId::Choco)
    }
}

fn cmp_ascii_ci(a: &str, b: &str) -> std::cmp::Ordering {
    for (ba, bb) in a.bytes().zip(b.bytes()) {
        let ord = ba.to_ascii_lowercase().cmp(&bb.to_ascii_lowercase());
        if ord != std::cmp::Ordering::Equal {
            return ord;
        }
    }
    a.len().cmp(&b.len())
}

#[derive(Clone)]
pub struct ProviderRegistry {
    providers: Arc<Vec<Arc<dyn Provider>>>,
}

impl ProviderRegistry {
    pub fn new() -> Self {
        Self {
            providers: Arc::new(vec![
                Arc::new(ScoopProvider),
                Arc::new(WingetProvider),
                Arc::new(ChocoProvider),
                Arc::new(UnixProvider { kind: UnixKind::Brew }),
                Arc::new(UnixProvider { kind: UnixKind::Apt }),
                Arc::new(UnixProvider { kind: UnixKind::Pacman }),
                Arc::new(UnixProvider { kind: UnixKind::Dnf }),
                Arc::new(UnixProvider { kind: UnixKind::Apk }),
                Arc::new(UnixProvider { kind: UnixKind::Zypper }),
                Arc::new(UnixProvider { kind: UnixKind::Nix }),
                Arc::new(UnixProvider { kind: UnixKind::Mise }),
                Arc::new(UnixProvider { kind: UnixKind::Flatpak }),
                Arc::new(UnixProvider { kind: UnixKind::Snap }),
                Arc::new(NodeProvider { kind: NodeKind::Pnpm }),
                Arc::new(NodeProvider { kind: NodeKind::Npm }),
                Arc::new(LangProvider { kind: LangKind::Yarn }),
                Arc::new(LangProvider { kind: LangKind::Bun }),
                Arc::new(LangProvider { kind: LangKind::Deno }),
                Arc::new(PythonProvider { kind: PythonKind::Uv }),
                Arc::new(PythonProvider { kind: PythonKind::Pip }),
                Arc::new(LangProvider { kind: LangKind::Pipx }),
                Arc::new(CargoProvider),
                Arc::new(LangProvider { kind: LangKind::Go }),
                Arc::new(LangProvider { kind: LangKind::Dotnet }),
                Arc::new(LangProvider { kind: LangKind::Gem }),
                Arc::new(LangProvider { kind: LangKind::Composer }),
                Arc::new(LangProvider { kind: LangKind::Luarocks }),
                Arc::new(LangProvider { kind: LangKind::Dart }),
                Arc::new(LangProvider { kind: LangKind::Cabal }),
                Arc::new(LangProvider { kind: LangKind::Opam }),
                Arc::new(LangProvider { kind: LangKind::Nimble }),
                Arc::new(LangProvider { kind: LangKind::Cpanm }),
                Arc::new(LangProvider { kind: LangKind::Vcpkg }),
                Arc::new(GithubProvider),
            ]),
        }
    }

    pub fn get(&self, id: ProviderId) -> Option<Arc<dyn Provider>> {
        self.providers.iter().find(|p| p.id() == id).cloned()
    }

    pub fn detect_fast_all(&self) -> Vec<ProviderStatus> {
        // `self.providers` is already registered in `ProviderId::ALL` order.
        self.providers.iter().map(|p| p.detect_fast()).collect()
    }

    fn eligible_providers(
        &self,
        filter: &[ProviderId],
        config: &BlazyConfig,
        require: impl Fn(&ProviderStatus) -> bool,
    ) -> (Vec<ProviderStatus>, Vec<(Arc<dyn Provider>, u64)>) {
        let statuses: Vec<ProviderStatus> = if filter.is_empty() {
            self.detect_fast_all()
        } else {
            self.providers
                .iter()
                .filter(|p| filter.contains(&p.id()))
                .map(|p| p.detect_fast())
                .collect()
        };
        let mut selected = Vec::new();
        for status in &statuses {
            if !status.available || config.is_denied(status.id) || !require(status) {
                continue;
            }
            if let Some(provider) = self.get(status.id) {
                selected.push((provider, config.timeout_for(status.id)));
            }
        }
        (statuses, selected)
    }

    pub async fn detect_all(&self) -> Vec<ProviderStatus> {
        let mut set = JoinSet::new();
        for p in self.providers.iter() {
            let p = Arc::clone(p);
            set.spawn(async move { p.detect().await });
        }
        let mut statuses = Vec::new();
        while let Some(res) = set.join_next().await {
            if let Ok(status) = res {
                statuses.push(status);
            }
        }
        // Keep deterministic order matching ProviderId::ALL
        statuses.sort_by_key(|s| {
            ProviderId::ALL
                .iter()
                .position(|id| *id == s.id)
                .unwrap_or(usize::MAX)
        });
        statuses
    }

    pub async fn search_all(
        &self,
        query: &str,
        filter: &[ProviderId],
        config: &BlazyConfig,
    ) -> (Vec<PackageCandidate>, Vec<String>) {
        let (statuses, selected) =
            self.eligible_providers(filter, config, |s| s.capabilities.supports_search);
        let mut set = JoinSet::new();
        let mut warnings = Vec::new();

        for (provider, timeout) in selected {
            let q = query.to_string();
            set.spawn(async move { (provider.id(), provider.search(&q, timeout).await) });
        }

        let mut candidates = Vec::new();
        let mut available_ids = Vec::new();
        for status in &statuses {
            if status.available && !config.is_denied(status.id) && (filter.is_empty() || filter.contains(&status.id)) {
                available_ids.push(status.id);
            }
        }
        if let Some(entry) = catalog::lookup_dynamic(query) {
            for (idx, m) in entry.mappings.iter().enumerate() {
                if available_ids.contains(&m.provider) {
                    candidates.push(PackageCandidate {
                        provider: m.provider,
                        id: m.package_id.clone(),
                        name: entry.canonical.clone(),
                        version: None,
                        description: Some(format!("[catalog] {}", entry.summary)),
                        exact_match: true,
                        score: 250u32.saturating_sub(idx as u32 * 5),
                    });
                }
            }
        }

        while let Some(res) = set.join_next().await {
            match res {
                Ok((_, Ok(mut list))) => candidates.append(&mut list),
                Ok((id, Err(err))) => warnings.push(format!("{id}: {err}")),
                Err(err) => warnings.push(format!("search task failed: {err}")),
            }
        }

        if filter.is_empty() && !config.custom_providers.is_empty() {
            for cp in &config.custom_providers {
                if let Some(tpl) = cp.search.as_deref() {
                    if let Ok(out) = run_custom_template(cp.executable.as_deref(), tpl, Some(query), config.query_timeout_secs).await {
                        if out.success() {
                            if cp.format.as_deref() == Some("json") {
                                if let Ok(arr) = serde_json::from_str::<Vec<serde_json::Value>>(&out.stdout) {
                                    for item in arr {
                                        let id = item.get("id").or_else(|| item.get("name")).and_then(|v| v.as_str()).unwrap_or_default();
                                        if id.is_empty() { continue; }
                                        let name = item.get("name").and_then(|v| v.as_str()).unwrap_or(id);
                                        let ver = item.get("version").and_then(|v| v.as_str()).map(ToString::to_string);
                                        let desc = item.get("description").and_then(|v| v.as_str()).map(|d| format!("[custom:{}] {d}", cp.name))
                                            .unwrap_or_else(|| format!("[custom:{}]", cp.name));
                                        let (exact_match, score) = score_match(id, name, query, 60);
                                        candidates.push(PackageCandidate {
                                            provider: ProviderId::Github,
                                            id: id.to_string(),
                                            name: name.to_string(),
                                            version: ver,
                                            description: Some(desc),
                                            exact_match,
                                            score,
                                        });
                                    }
                                    continue;
                                }
                            }
                            for line in out.stdout.lines().map(str::trim).filter(|l| !l.is_empty()) {
                                let mut cols = line.split_whitespace();
                                if let Some(id) = cols.next() {
                                    let ver = cols.next().map(ToString::to_string);
                                    let (exact_match, score) = score_match(id, id, query, 60);
                                    candidates.push(PackageCandidate {
                                        provider: ProviderId::Github,
                                        id: id.to_string(),
                                        name: id.to_string(),
                                        version: ver,
                                        description: Some(format!("[custom:{}]", cp.name)),
                                        exact_match,
                                        score,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }

        // Deduplicate (provider, id) keeping highest-scored entry
        candidates.sort_by(|a, b| {
            b.exact_match
                .cmp(&a.exact_match)
                .then_with(|| b.score.cmp(&a.score))
                .then_with(|| {
                    priority_rank(a.provider, config).cmp(&priority_rank(b.provider, config))
                })
        });
        let mut seen = std::collections::HashSet::new();
        candidates.retain(|c| seen.insert((c.provider, c.id.to_ascii_lowercase())));

        (candidates, warnings)
    }

    pub async fn list_all(
        &self,
        filter: &[ProviderId],
        config: &BlazyConfig,
    ) -> (Vec<InstalledPackage>, Vec<String>) {
        let (_, selected) =
            self.eligible_providers(filter, config, |s| s.capabilities.supports_list);
        let mut set = JoinSet::new();
        let mut warnings = Vec::new();

        for (provider, timeout) in selected {
            set.spawn(async move { (provider.id(), provider.list(timeout).await) });
        }

        let mut packages = Vec::new();
        while let Some(res) = set.join_next().await {
            match res {
                Ok((_, Ok(mut list))) => packages.append(&mut list),
                Ok((id, Err(err))) => warnings.push(format!("{id}: {err}")),
                Err(err) => warnings.push(format!("list task failed: {err}")),
            }
        }

        if filter.is_empty() && !config.custom_providers.is_empty() {
            for cp in &config.custom_providers {
                if let Some(tpl) = cp.list.as_deref() {
                    if let Ok(out) = run_custom_template(cp.executable.as_deref(), tpl, None, config.query_timeout_secs).await {
                        if out.success() {
                            if cp.format.as_deref() == Some("json") {
                                if let Ok(arr) = serde_json::from_str::<Vec<serde_json::Value>>(&out.stdout) {
                                    for item in arr {
                                        let id = item.get("id").or_else(|| item.get("name")).and_then(|v| v.as_str()).unwrap_or_default();
                                        if id.is_empty() { continue; }
                                        let name = item.get("name").and_then(|v| v.as_str()).unwrap_or(id);
                                        packages.push(InstalledPackage {
                                            provider: ProviderId::Github,
                                            id: format!("{}:{}", cp.name, id),
                                            name: name.to_string(),
                                            version: item.get("version").and_then(|v| v.as_str()).map(ToString::to_string),
                                        });
                                    }
                                    continue;
                                }
                            }
                            for line in out.stdout.lines().map(str::trim).filter(|l| !l.is_empty()) {
                                let mut cols = line.split_whitespace();
                                if let Some(id) = cols.next() {
                                    packages.push(InstalledPackage {
                                        provider: ProviderId::Github,
                                        id: format!("{}:{}", cp.name, id),
                                        name: id.to_string(),
                                        version: cols.next().map(ToString::to_string),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }

        packages.sort_by(|a, b| {
            a.provider
                .as_str()
                .cmp(b.provider.as_str())
                .then_with(|| cmp_ascii_ci(&a.name, &b.name))
        });

        (packages, warnings)
    }

    pub async fn outdated_all(
        &self,
        filter: &[ProviderId],
        config: &BlazyConfig,
    ) -> (Vec<OutdatedPackage>, Vec<String>) {
        let (_, selected) =
            self.eligible_providers(filter, config, |s| s.capabilities.supports_list);
        let mut set = JoinSet::new();
        let mut warnings = Vec::new();

        for (provider, timeout) in selected {
            set.spawn(async move { (provider.id(), provider.outdated(timeout).await) });
        }

        let mut outdated = Vec::new();
        while let Some(res) = set.join_next().await {
            match res {
                Ok((_, Ok(mut list))) => outdated.append(&mut list),
                Ok((id, Err(err))) => warnings.push(format!("{id}: {err}")),
                Err(err) => warnings.push(format!("outdated task failed: {err}")),
            }
        }

        if filter.is_empty() && !config.custom_providers.is_empty() {
            for cp in &config.custom_providers {
                if let Some(tpl) = cp.outdated.as_deref() {
                    if let Ok(out) = run_custom_template(cp.executable.as_deref(), tpl, None, config.query_timeout_secs).await {
                        if out.success() {
                            if cp.format.as_deref() == Some("json") {
                                if let Ok(arr) = serde_json::from_str::<Vec<serde_json::Value>>(&out.stdout) {
                                    for item in arr {
                                        let id = item.get("id").or_else(|| item.get("name")).and_then(|v| v.as_str()).unwrap_or_default();
                                        if id.is_empty() { continue; }
                                        let name = item.get("name").and_then(|v| v.as_str()).unwrap_or(id);
                                        outdated.push(OutdatedPackage {
                                            provider: ProviderId::Github,
                                            id: format!("{}:{}", cp.name, id),
                                            name: name.to_string(),
                                            current_version: item.get("current_version").or_else(|| item.get("version")).and_then(|v| v.as_str()).map(ToString::to_string),
                                            latest_version: item.get("latest_version").or_else(|| item.get("latest")).and_then(|v| v.as_str()).map(ToString::to_string),
                                        });
                                    }
                                    continue;
                                }
                            }
                            for line in out.stdout.lines().map(str::trim).filter(|l| !l.is_empty()) {
                                let mut cols = line.split_whitespace();
                                if let Some(id) = cols.next() {
                                    outdated.push(OutdatedPackage {
                                        provider: ProviderId::Github,
                                        id: format!("{}:{}", cp.name, id),
                                        name: id.to_string(),
                                        current_version: cols.next().map(ToString::to_string),
                                        latest_version: cols.next().map(ToString::to_string),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }

        outdated.sort_by(|a, b| {
            a.provider
                .as_str()
                .cmp(b.provider.as_str())
                .then_with(|| cmp_ascii_ci(&a.name, &b.name))
        });

        (outdated, warnings)
    }

    pub async fn plan_update_all(
        &self,
        forced_provider: Option<ProviderId>,
        allow_elevation: bool,
        config: &BlazyConfig,
    ) -> Result<(Vec<ExecutionPlan>, Vec<String>), String> {
        let target = PackageTarget {
            explicit_provider: forced_provider,
            name: "*".to_string(),
            version: None,
        };

        if let Some(id) = forced_provider {
            if config.is_denied(id) {
                return Err(format!("provider '{id}' is denied by policy"));
            }
            let provider = self.get(id).ok_or_else(|| format!("unknown provider '{id}'"))?;
            let status = provider.detect_fast();
            if !status.available {
                return Err(format!("provider '{id}' is not installed or not on PATH"));
            }
            return Ok((vec![provider.plan(ActionKind::Update, &target)?], Vec::new()));
        }

        let statuses = self.detect_fast_all();

        let mut plans = Vec::new();
        let mut warnings = Vec::new();
        let allow_elev = config.allow_elevation || allow_elevation;

        for status in statuses {
            if !status.available
                || config.is_denied(status.id)
                || !status.capabilities.supports_update_all
            {
                continue;
            }
            if let Some(provider) = self.get(status.id) {
                if let Ok(plan) = provider.plan(ActionKind::Update, &target) {
                    if plan.requires_elevation && !allow_elev {
                        warnings.push(format!(
                            "Skipping '{}' in `update *` because it may require elevation (pass --allow-elevation to include)",
                            status.id
                        ));
                        continue;
                    }
                    plans.push(plan);
                }
            }
        }

        if plans.is_empty() {
            return Err("no eligible package managers found for `update *`".to_string());
        }
        Ok((plans, warnings))
    }

    pub async fn resolve_and_plan(
        &self,
        action: ActionKind,
        raw_target: &str,
        forced_provider: Option<ProviderId>,
        config: &BlazyConfig,
    ) -> Result<(ExecutionPlan, Vec<String>), String> {
        if forced_provider.is_none() {
            if let Some((prefix, pkg)) = raw_target.trim().split_once(':') {
                if !prefix.is_empty() && !pkg.is_empty() {
                    if let Some(cp) = config
                        .custom_providers
                        .iter()
                        .find(|c| c.name.eq_ignore_ascii_case(prefix))
                    {
                        let tpl = match action {
                            ActionKind::Add => cp.install.as_deref(),
                            ActionKind::Remove => cp.uninstall.as_deref(),
                            ActionKind::Update => cp.update.as_deref(),
                        }
                        .ok_or_else(|| {
                            format!(
                                "custom provider '{}' has no '{}' command template in config.toml",
                                cp.name, action
                            )
                        })?;
                        let rendered = tpl.replace("{pkg}", pkg);
                        let mut parts = rendered.split_whitespace();
                        let cmd_raw = parts
                            .next()
                            .ok_or_else(|| format!("empty command template for '{}'", cp.name))?;
                        let exe = cp.executable.as_deref().unwrap_or(cmd_raw);
                        let cmd = find_executable(&[exe]).unwrap_or_else(|| cmd_raw.to_string());
                        let args: Vec<String> = parts.map(ToString::to_string).collect();
                        return Ok((
                            ExecutionPlan {
                                action,
                                target: pkg.to_string(),
                                provider: ProviderId::Github,
                                custom_provider: Some(cp.name.clone()),
                                command: cmd,
                                args,
                                requires_elevation: false,
                                reversible: cp.uninstall.is_some(),
                                notes: vec![format!("Custom provider '{}' from config.toml", cp.name)],
                            },
                            Vec::new(),
                        ));
                    }
                }
            }
        }
        let target = PackageTarget::parse(raw_target)?;
        let chosen_explicit = forced_provider.or(target.explicit_provider);

        if let Some(id) = chosen_explicit {
            if config.is_denied(id) {
                return Err(format!("provider '{id}' is denied by blazy policy"));
            }
            let provider = self
                .get(id)
                .ok_or_else(|| format!("unknown provider '{id}'"))?;
            let status = provider.detect_fast();
            if !status.available {
                return Err(format!(
                    "provider '{id}' is not installed or not on PATH"
                ));
            }
            return Ok((provider.plan(action, &target)?, Vec::new()));
        }

        // Smart resolution when no provider was explicitly specified
        let mut warnings = Vec::new();
        match action {
            ActionKind::Add => {
                // Fast-path: check curated + synced cross-ecosystem catalog first (zero-network)
                if let Some(entry) = catalog::lookup_dynamic(&target.name) {
                    let mut cat_matches: Vec<_> = entry
                        .mappings
                        .iter()
                        .filter(|m| !config.is_denied(m.provider))
                        .collect();
                    cat_matches.sort_by_key(|m| priority_rank(m.provider, config));

                    let mut avail_matches = Vec::new();
                    for m in cat_matches {
                        if let Some(provider) = self.get(m.provider) {
                            if provider.detect_fast().available {
                                avail_matches.push(m);
                                break;
                            }
                        }
                    }

                    if let Some(best) = avail_matches.first() {
                        let resolved_target = PackageTarget {
                            explicit_provider: Some(best.provider),
                            name: best.package_id.clone(),
                            version: target.version.clone(),
                        };
                        let provider = self
                            .get(best.provider)
                            .ok_or_else(|| "resolved provider missing".to_string())?;
                        let mut plan = provider.plan(action, &resolved_target)?;
                        let mut note = format!(
                            "Catalog-resolved '{}' -> {}:{} (instant, zero-network)",
                            target.name, best.provider, best.package_id
                        );
                        if avail_matches.len() > 1 {
                            let alts: Vec<String> = avail_matches
                                .iter()
                                .skip(1)
                                .take(3)
                                .map(|m| format!("{}:{}", m.provider, m.package_id))
                                .collect();
                            note.push_str(&format!("; alternatives: {}", alts.join(", ")));
                        }
                        plan.notes.push(note);
                        return Ok((plan, warnings));
                    }
                }

                let (candidates, search_warnings) = self.search_all(&target.name, &[], config).await;
                warnings.extend(search_warnings);

                let plausible = filter_plausible_candidates(candidates, &target.name);

                if let Some(best) = plausible.first() {
                    let resolved_target = PackageTarget {
                        explicit_provider: Some(best.provider),
                        name: best.id.clone(),
                        version: target.version.clone(),
                    };
                    let provider = self
                        .get(best.provider)
                        .ok_or_else(|| "resolved provider missing".to_string())?;
                    let mut plan = provider.plan(action, &resolved_target)?;
                    if plausible.len() > 1 {
                        let alts: Vec<String> = plausible
                            .iter()
                            .skip(1)
                            .take(3)
                            .map(|c| format!("{}:{}", c.provider, c.id))
                            .collect();
                        plan.notes.push(format!(
                            "Auto-resolved to {}:{}; alternatives: {}",
                            best.provider,
                            best.id,
                            alts.join(", ")
                        ));
                    }
                    return Ok((plan, warnings));
                }

                Err(format!(
                    "package '{}' was not found in any available provider",
                    target.name
                ))
            }
            ActionKind::Remove | ActionKind::Update => {
                if target.name == "*" {
                    let statuses = self.detect_fast_all();
                    if let Some(id) = first_available_priority(&statuses, config) {
                        let provider = self.get(id).unwrap();
                        return Ok((provider.plan(action, &target)?, warnings));
                    }
                    return Err("no available package managers found".to_string());
                }

                // Targeted lookup: check PATH owner + catalog mappings before scanning all providers
                let mut targeted: Vec<ProviderId> = Vec::new();
                if let Some(entry) = catalog::lookup(&target.name) {
                    for m in entry.mappings {
                        if !targeted.contains(&m.provider) {
                            targeted.push(m.provider);
                        }
                    }
                }
                let which = crate::diagnostics::inspect_which(&target.name);
                for m in &which.matches {
                    if let Some(ref lp) = m.likely_provider {
                        if let Ok(pid) = lp.parse::<ProviderId>() {
                            if !targeted.contains(&pid) {
                                targeted.push(pid);
                            }
                        }
                    }
                }

                let q = target.name.to_ascii_lowercase();
                let mut matches: Vec<InstalledPackage> = Vec::new();
                if !targeted.is_empty() {
                    let (fast_installed, fast_warnings) = self.list_all(&targeted, config).await;
                    warnings.extend(fast_warnings);
                    matches = fast_installed
                        .into_iter()
                        .filter(|p| {
                            p.name.to_ascii_lowercase() == q
                                || p.id.to_ascii_lowercase() == q
                                || catalog::lookup(&p.name)
                                    .map(|e| e.canonical == q || e.aliases.contains(&q.as_str()))
                                    .unwrap_or(false)
                        })
                        .collect();
                }

                if matches.is_empty() {
                    let (installed, list_warnings) = self.list_all(&[], config).await;
                    warnings.extend(list_warnings);
                    matches = installed
                        .into_iter()
                        .filter(|p| {
                            p.name.to_ascii_lowercase() == q || p.id.to_ascii_lowercase() == q
                        })
                        .collect();
                }
                matches.sort_by_key(|p| priority_rank(p.provider, config));

                if let Some(first) = matches.first() {
                    let provider = self.get(first.provider).unwrap();
                    let resolved_target = PackageTarget {
                        explicit_provider: Some(first.provider),
                        name: first.id.clone(),
                        version: target.version.clone(),
                    };
                    let mut plan = provider.plan(action, &resolved_target)?;
                    if matches.len() > 1 {
                        let others: Vec<String> = matches
                            .iter()
                            .skip(1)
                            .map(|m| format!("{}:{}", m.provider, m.id))
                            .collect();
                        plan.notes.push(format!(
                            "Also installed in: {}",
                            others.join(", ")
                        ));
                    }
                    return Ok((plan, warnings));
                }

                Err(format!(
                    "package '{}' was not found in any installed provider; specify a provider like `scoop:{}`",
                    target.name, target.name
                ))
            }
        }
    }

    pub async fn execute_plan(
        &self,
        plan: ExecutionPlan,
        config: &BlazyConfig,
        allow_elevation_override: bool,
    ) -> Result<ActionResult, String> {
        if plan.custom_provider.is_none() && config.is_denied(plan.provider) {
            return Err(format!("provider '{}' is denied by policy", plan.provider));
        }
        if plan.requires_elevation && !(config.allow_elevation || allow_elevation_override) {
            return Err(format!(
                "plan for '{}:{}' may require administrator elevation, which is disabled by policy (re-run with --allow-elevation or set allow_elevation = true)",
                plan.provider, plan.target
            ));
        }

        let output = run_command(&plan.command, &plan.args, config.action_timeout_secs).await?;
        Ok(finalize_action_result(plan, output))
    }

    pub async fn execute_plan_streaming<F>(
        &self,
        plan: ExecutionPlan,
        config: &BlazyConfig,
        allow_elevation_override: bool,
        on_line: F,
    ) -> Result<ActionResult, String>
    where
        F: FnMut(&'static str, &str),
    {
        if plan.custom_provider.is_none() && config.is_denied(plan.provider) {
            return Err(format!("provider '{}' is denied by policy", plan.provider));
        }
        if plan.requires_elevation && !(config.allow_elevation || allow_elevation_override) {
            return Err(format!(
                "plan for '{}:{}' may require administrator elevation, which is disabled by policy (re-run with --allow-elevation or set allow_elevation = true)",
                plan.provider, plan.target
            ));
        }

        let output =
            run_command_streaming(&plan.command, &plan.args, config.action_timeout_secs, on_line)
                .await?;
        Ok(finalize_action_result(plan, output))
    }
}

fn finalize_action_result(plan: ExecutionPlan, output: exec::CommandOutput) -> ActionResult {
    let bun_noop = plan.provider == ProviderId::Bun
        && plan.action == ActionKind::Update
        && !output.success()
        && (output.stdout.contains("No package.json") || output.stderr.contains("No package.json"));
    let success = output.success() || bun_noop;
    let verified_binary = if success && plan.action == ActionKind::Add {
        catalog::lookup(&plan.target).and_then(|e| find_executable(&[e.binary]))
    } else {
        None
    };
    let result = ActionResult {
        plan,
        success,
        exit_code: if bun_noop { Some(0) } else { output.exit_code },
        stdout: output.stdout,
        stderr: output.stderr,
        duration_ms: output.duration_ms,
        verified_binary,
    };
    let _ = crate::history::record_result(&result);
    crate::lockfile::maybe_update_local_lockfile(&result);
    result
}

fn priority_rank(id: ProviderId, config: &BlazyConfig) -> usize {
    config
        .provider_priority
        .iter()
        .position(|p| *p == id)
        .unwrap_or(usize::MAX)
}

async fn run_custom_template(
    executable: Option<&str>,
    template: &str,
    query: Option<&str>,
    timeout_secs: u64,
) -> Result<exec::CommandOutput, String> {
    let rendered = match query {
        Some(q) => template.replace("{query}", q).replace("{pkg}", q),
        None => template.to_string(),
    };
    let mut parts = rendered.split_whitespace();
    let cmd_raw = parts.next().ok_or_else(|| "empty custom template".to_string())?;
    let exe = executable.unwrap_or(cmd_raw);
    let bin = find_executable(&[exe]).ok_or_else(|| format!("{exe} not found"))?;
    let args: Vec<String> = parts.map(ToString::to_string).collect();
    run_command(&bin, &args, timeout_secs).await
}

fn first_available_priority(statuses: &[ProviderStatus], config: &BlazyConfig) -> Option<ProviderId> {
    for &id in &config.provider_priority {
        if config.is_denied(id) {
            continue;
        }
        if statuses.iter().any(|s| s.id == id && s.available) {
            return Some(id);
        }
    }
    None
}
