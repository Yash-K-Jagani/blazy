use crate::model::{
    ActionResult, ApiEnvelope, ExecutionPlan, InstalledPackage, OutdatedPackage, PackageCandidate,
    ProviderStatus,
};
use serde::Serialize;
use std::io::IsTerminal;
use std::sync::atomic::{AtomicBool, Ordering};

static FORCE_NO_COLOR: AtomicBool = AtomicBool::new(false);
static QUIET_MODE: AtomicBool = AtomicBool::new(false);

pub fn set_no_color(no_color: bool) {
    FORCE_NO_COLOR.store(no_color, Ordering::Relaxed);
}

pub fn set_quiet(quiet: bool) {
    QUIET_MODE.store(quiet, Ordering::Relaxed);
}

pub fn is_quiet() -> bool {
    QUIET_MODE.load(Ordering::Relaxed)
}

pub fn stdout_is_tty() -> bool {
    !FORCE_NO_COLOR.load(Ordering::Relaxed) && std::io::stdout().is_terminal()
}

pub fn stdin_is_tty() -> bool {
    std::io::stdin().is_terminal()
}

pub struct Spinner {
    done: std::sync::Arc<AtomicBool>,
    handle: Option<tokio::task::JoinHandle<()>>,
}

impl Spinner {
    pub fn start(enabled: bool, message: &'static str) -> Self {
        let done = std::sync::Arc::new(AtomicBool::new(false));
        if !enabled || is_quiet() || !std::io::stderr().is_terminal() {
            return Self { done, handle: None };
        }
        let flag = std::sync::Arc::clone(&done);
        let handle = tokio::spawn(async move {
            use std::io::Write;
            const FRAMES: [&str; 4] = ["-", "\\", "|", "/"];
            let mut idx = 0usize;
            while !flag.load(Ordering::Relaxed) {
                let frame = FRAMES[idx % FRAMES.len()];
                eprint!("\r{frame} {message}...");
                let _ = std::io::stderr().flush();
                idx += 1;
                tokio::time::sleep(std::time::Duration::from_millis(80)).await;
            }
            eprint!("\r{}\r", " ".repeat(message.len() + 8));
            let _ = std::io::stderr().flush();
        });
        Self {
            done,
            handle: Some(handle),
        }
    }

    pub async fn finish(mut self) {
        self.done.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.await;
        }
    }
}

impl Drop for Spinner {
    fn drop(&mut self) {
        self.done.store(true, Ordering::Relaxed);
    }
}

pub struct ProgressBar {
    enabled: bool,
    total: usize,
    label: &'static str,
}

impl ProgressBar {
    pub fn new(enabled: bool, total: usize, label: &'static str) -> Self {
        Self {
            enabled: enabled && total > 0 && !is_quiet() && std::io::stderr().is_terminal(),
            total,
            label,
        }
    }

    pub fn render(&self, current: usize, detail: &str) {
        if !self.enabled {
            return;
        }
        use std::io::Write;
        const WIDTH: usize = 20;
        let clamped = current.min(self.total);
        let filled = (clamped * WIDTH) / self.total.max(1);
        let empty = WIDTH - filled;
        let pct = (clamped * 100) / self.total.max(1);
        eprint!(
            "\r{} [{}{}] {}/{} ({}%) {}",
            self.label,
            "#".repeat(filled),
            "-".repeat(empty),
            clamped,
            self.total,
            pct,
            truncate(detail, 24)
        );
        let _ = std::io::stderr().flush();
    }

    pub fn clear(&self) {
        if !self.enabled {
            return;
        }
        use std::io::Write;
        eprint!("\r{}\r", " ".repeat(76));
        let _ = std::io::stderr().flush();
    }
}

pub fn print_json_ok<T: Serialize>(data: T, warnings: Vec<String>) {
    let env = ApiEnvelope::success(data, warnings);
    println!(
        "{}",
        serde_json::to_string_pretty(&env).expect("JSON serialization should not fail")
    );
}

pub fn print_json_err(code: &str, message: &str, remediation: Option<String>) {
    let env = ApiEnvelope::<serde_json::Value>::failure(code, message, remediation);
    println!(
        "{}",
        serde_json::to_string_pretty(&env).expect("JSON serialization should not fail")
    );
}

pub fn print_ndjson_event<T: Serialize>(event: &str, payload: T) {
    let line = serde_json::json!({
        "schema_version": crate::model::SCHEMA_VERSION,
        "event": event,
        "data": payload
    });
    println!(
        "{}",
        serde_json::to_string(&line).expect("NDJSON serialization should not fail")
    );
}

pub fn print_doctor_human(statuses: &[ProviderStatus], warnings: &[String]) {
    let color = stdout_is_tty();
    println!("blazy doctor — package manager environment\n");
    println!(
        "{:<10} {:<10} {:<24} {}",
        "PROVIDER", "STATUS", "VERSION", "EXECUTABLE"
    );
    println!("{}", "-".repeat(78));

    for s in statuses {
        let badge = if s.available {
            if color { "\x1b[32mavailable\x1b[0m" } else { "available" }
        } else if color {
            "\x1b[90mmissing\x1b[0m  "
        } else {
            "missing"
        };
        let ver = s
            .version
            .as_deref()
            .map(|v| truncate(v, 22))
            .unwrap_or_else(|| "-".to_string());
        let exe = s.executable.as_deref().unwrap_or("-");
        // Pad status manually when ANSI codes are present
        if color {
            println!("{:<10} {}  {:<24} {}", s.id.as_str(), badge, ver, exe);
        } else {
            println!("{:<10} {:<10} {:<24} {}", s.id.as_str(), badge, ver, exe);
        }
    }

    print_warnings(warnings);
}

pub fn print_search_human(candidates: &[PackageCandidate], warnings: &[String]) {
    if candidates.is_empty() {
        println!("No matching packages found.");
        print_warnings(warnings);
        return;
    }

    println!(
        "{:<9} {:<28} {:<16} {}",
        "PROVIDER", "ID / NAME", "VERSION", "DESCRIPTION"
    );
    println!("{}", "-".repeat(86));
    for c in candidates {
        let ver = c.version.as_deref().unwrap_or("-");
        let desc = c
            .description
            .as_deref()
            .map(|d| truncate(d, 32))
            .unwrap_or_else(|| "-".to_string());
        let label = if c.id != c.name {
            format!("{} ({})", truncate(&c.id, 18), truncate(&c.name, 10))
        } else {
            truncate(&c.name, 27)
        };
        println!(
            "{:<9} {:<28} {:<16} {}",
            c.provider,
            label,
            truncate(ver, 15),
            desc
        );
    }
    print_warnings(warnings);
}

fn format_provider_breakdown(counts: std::collections::BTreeMap<&'static str, usize>) -> String {
    counts
        .into_iter()
        .map(|(prov, count)| format!("{prov}: {count}"))
        .collect::<Vec<_>>()
        .join(" | ")
}

pub fn print_list_human(packages: &[InstalledPackage], warnings: &[String]) {
    if packages.is_empty() {
        println!("No installed packages found.");
        print_warnings(warnings);
        return;
    }

    println!("{:<9} {:<32} {}", "PROVIDER", "PACKAGE", "VERSION");
    println!("{}", "-".repeat(60));
    let mut counts: std::collections::BTreeMap<&'static str, usize> =
        std::collections::BTreeMap::new();
    for p in packages {
        *counts.entry(p.provider.as_str()).or_insert(0) += 1;
        let ver = p.version.as_deref().unwrap_or("-");
        println!("{:<9} {:<32} {}", p.provider.as_str(), truncate(&p.name, 31), ver);
    }
    println!(
        "\nTotal: {} packages ({})",
        packages.len(),
        format_provider_breakdown(counts)
    );
    print_warnings(warnings);
}

pub fn print_outdated_human(packages: &[OutdatedPackage], warnings: &[String]) {
    if packages.is_empty() {
        println!("All checked packages are up to date.");
        print_warnings(warnings);
        return;
    }

    println!(
        "{:<9} {:<28} {:<16} {}",
        "PROVIDER", "PACKAGE", "CURRENT", "LATEST"
    );
    println!("{}", "-".repeat(70));
    let mut counts: std::collections::BTreeMap<&'static str, usize> =
        std::collections::BTreeMap::new();
    for p in packages {
        *counts.entry(p.provider.as_str()).or_insert(0) += 1;
        let cur = p.current_version.as_deref().unwrap_or("-");
        let lat = p.latest_version.as_deref().unwrap_or("-");
        println!(
            "{:<9} {:<28} {:<16} {}",
            p.provider.as_str(),
            truncate(&p.name, 27),
            truncate(cur, 15),
            lat
        );
    }
    println!(
        "\nTotal outdated: {} packages ({})",
        packages.len(),
        format_provider_breakdown(counts)
    );
    print_warnings(warnings);
}

pub fn print_plan_human(plan: &ExecutionPlan, warnings: &[String]) {
    println!("Execution Plan:");
    println!("  Action:    {}", plan.action);
    println!("  Provider:  {}", plan.provider_label());
    println!("  Target:    {}", plan.target);
    println!("  Command:   {}", plan.command_line());
    println!(
        "  Elevation: {}",
        if plan.requires_elevation {
            "may require administrator"
        } else {
            "user-space"
        }
    );
    for note in &plan.notes {
        println!("  Note:      {note}");
    }
    print_warnings(warnings);
}

pub fn print_result_human(res: &ActionResult) {
    if !res.stdout.trim().is_empty() {
        println!("{}", res.stdout.trim_end());
    }
    if !res.stderr.trim().is_empty() {
        eprintln!("{}", res.stderr.trim_end());
    }
    if res.success {
        println!(
            "\n[ok] {} {}:{} completed in {}ms",
            res.plan.action, res.plan.provider_label(), res.plan.target, res.duration_ms
        );
    } else {
        eprintln!(
            "\n[failed] {} {}:{} exited with {:?} ({}ms)",
            res.plan.action, res.plan.provider, res.plan.target, res.exit_code, res.duration_ms
        );
    }
}

pub fn print_warnings(warnings: &[String]) {
    if !is_quiet() && !warnings.is_empty() {
        eprintln!();
        for w in warnings {
            eprintln!("warning: {w}");
        }
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
