use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};

fn blazy_bin() -> &'static str {
    env!("CARGO_BIN_EXE_blazy")
}

#[test]
fn cli_json_catalog_and_config_smoke() {
    let out = Command::new(blazy_bin())
        .args(["--json", "catalog", "list"])
        .output()
        .expect("failed to run blazy");
    assert!(out.status.success());
    let json: Value = serde_json::from_slice(&out.stdout).expect("valid json");
    assert_eq!(json["schema_version"], "1.0");
    assert_eq!(json["ok"], true);
    let data = json["data"].as_array().unwrap();
    assert!(data.iter().any(|e| e["canonical"] == "ripgrep"));
    assert!(data.iter().any(|e| e["canonical"] == "python"));

    let cfg_out = Command::new(blazy_bin())
        .args(["--json", "config", "show"])
        .output()
        .expect("failed to run blazy config show");
    assert!(cfg_out.status.success());
    let cfg_json: Value = serde_json::from_slice(&cfg_out.stdout).unwrap();
    assert_eq!(cfg_json["ok"], true);
    assert!(cfg_json["data"]["config"]["provider_priority"].is_array());
}

#[test]
fn cli_json_plan_github_release() {
    let out = Command::new(blazy_bin())
        .args(["--json", "plan", "install", "github:sharkdp/fd"])
        .output()
        .expect("failed to run blazy plan");
    assert!(out.status.success());
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["ok"], true);
    assert_eq!(json["data"]["provider"], "github");
    assert_eq!(json["data"]["target"], "sharkdp/fd");
    assert_eq!(json["data"]["requires_elevation"], false);
}

#[test]
fn cli_sync_locked_fails_on_drift() {
    let tmp = std::env::temp_dir().join("blazy_it_locked_manifest.toml");
    std::fs::write(&tmp, "tools = [\"definitely_missing_pkg_xyz_999\"]\n").unwrap();

    let out = Command::new(blazy_bin())
        .args([
            "--json",
            "sync",
            "--file",
            tmp.to_str().unwrap(),
            "--locked",
        ])
        .output()
        .expect("failed to run blazy sync --locked");
    let _ = std::fs::remove_file(&tmp);

    assert!(!out.status.success());
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["ok"], false);
    assert_eq!(json["error"]["code"], "SYNC_LOCKED_DRIFT");
}

#[test]
fn mcp_stdio_initialize_tools_and_safe_apply_dry_run() {
    let mut child = Command::new(blazy_bin())
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("failed to spawn blazy mcp");

    {
        let stdin = child.stdin.as_mut().unwrap();
        writeln!(
            stdin,
            "{}",
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            "{}",
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            "{}",
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"apply_plan","arguments":{"action":"add","target":"github:sharkdp/fd"}}}"#
        )
        .unwrap();
    }

    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = stdout.lines().filter(|l| !l.trim().is_empty()).collect();
    assert_eq!(lines.len(), 3);

    let r1: Value = serde_json::from_str(lines[0]).unwrap();
    assert_eq!(r1["result"]["serverInfo"]["name"], "blazy");

    let r2: Value = serde_json::from_str(lines[1]).unwrap();
    assert_eq!(r2["result"]["tools"].as_array().unwrap().len(), 13);

    let r3: Value = serde_json::from_str(lines[2]).unwrap();
    let text = r3["result"]["content"][0]["text"].as_str().unwrap();
    let payload: Value = serde_json::from_str(text).unwrap();
    assert_eq!(payload["dry_run"], true);
    assert_eq!(payload["plan"]["provider"], "github");
}

#[test]
fn cli_json_doctor_schema_contract() {
    let out = Command::new(blazy_bin())
        .args(["--json", "doctor"])
        .output()
        .expect("failed to run blazy --json doctor");
    assert!(out.status.success());
    let json: Value = serde_json::from_slice(&out.stdout).expect("valid doctor json");
    assert_eq!(json["schema_version"], "1.0");
    assert_eq!(json["ok"], true);
    let providers = json["data"].as_array().expect("providers array");
    assert_eq!(providers.len(), 34);
    for p in providers {
        assert!(p["id"].is_string());
        assert!(p["display_name"].is_string());
        assert!(p["available"].is_boolean());
        assert!(p["capabilities"].is_object());
    }
}

#[test]
fn cli_inspect_and_env_json_smoke() {
    let inspect = Command::new(blazy_bin())
        .args(["--json", "inspect", "rg"])
        .output()
        .expect("failed to run blazy inspect");
    assert!(inspect.status.success());
    let j: Value = serde_json::from_slice(&inspect.stdout).unwrap();
    assert_eq!(j["ok"], true);
    assert_eq!(j["data"]["catalog"]["canonical"], "ripgrep");

    let env_out = Command::new(blazy_bin())
        .args(["--json", "env"])
        .output()
        .expect("failed to run blazy env");
    assert!(env_out.status.success());
    let ej: Value = serde_json::from_slice(&env_out.stdout).unwrap();
    assert_eq!(ej["ok"], true);
    assert!(ej["data"]["project"]["markers"].is_array());
}

#[test]
fn cli_quiet_flag_accepted_globally() {
    let out = Command::new(blazy_bin())
        .args(["--quiet", "catalog", "list"])
        .output()
        .expect("failed to run blazy --quiet catalog list");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("ripgrep"));
}

#[test]
fn cli_plan_nonexistent_returns_package_not_found() {
    let out = Command::new(blazy_bin())
        .args(["--json", "plan", "install", "zzzqqq-no-such-pkg-12345"])
        .output()
        .expect("failed to run blazy --json plan install nonexistent");
    assert!(!out.status.success());
    let json: Value = serde_json::from_slice(&out.stdout).expect("valid error json");
    assert_eq!(json["ok"], false);
    assert_eq!(json["error"]["code"], "PACKAGE_NOT_FOUND");
}

#[test]
fn docs_do_not_contain_stale_provider_count() {
    for path in ["README.md", "llms.txt", "docs/commands.md"] {
        let content = std::fs::read_to_string(path).expect("doc file should exist");
        assert!(
            !content.contains("22 providers")
                && !content.contains("22 OS")
                && !content.contains("22 Managers")
                && !content.contains("22 managers"),
            "stale provider count '22' found in {path}"
        );
    }
}

#[test]
fn mcp_error_returns_structured_code() {
    let mut child = Command::new(blazy_bin())
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("failed to spawn blazy mcp");

    {
        let stdin = child.stdin.as_mut().unwrap();
        writeln!(
            stdin,
            "{}",
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"plan_action","arguments":{"action":"add","target":"scoop:missing_pkg"}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            "{}",
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"plan_action","arguments":{"action":"add"}}}"#
        )
        .unwrap();
    }

    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = stdout.lines().filter(|l| !l.trim().is_empty()).collect();
    assert_eq!(lines.len(), 2);

    let r2: Value = serde_json::from_str(lines[1]).unwrap();
    assert_eq!(r2["result"]["isError"], true);
    let text = r2["result"]["content"][0]["text"].as_str().unwrap();
    let payload: Value = serde_json::from_str(text).unwrap();
    assert_eq!(payload["ok"], false);
    assert_eq!(payload["error"]["code"], "INVALID_PARAMS");
}

#[test]
fn cli_provider_first_shorthand_works() {
    let out = Command::new(blazy_bin())
        .args(["--json", "github", "install", "sharkdp/fd", "--dry-run"])
        .output()
        .expect("failed to run provider shorthand");
    assert!(out.status.success());
    let json: Value = serde_json::from_slice(&out.stdout).expect("valid json");
    assert_eq!(json["ok"], true);
    assert_eq!(json["data"]["provider"], "github");
    assert_eq!(json["data"]["target"], "sharkdp/fd");
}

#[test]
fn cli_self_update_dry_run_json() {
    let out = Command::new(blazy_bin())
        .args(["--json", "self-update", "--dry-run"])
        .output()
        .expect("failed to run self-update dry-run");
    assert!(out.status.success());
    let json: Value = serde_json::from_slice(&out.stdout).expect("valid json");
    assert_eq!(json["ok"], true);
    assert_eq!(json["data"]["current_version"], env!("CARGO_PKG_VERSION"));
    assert!(json["data"]["command_line"].as_str().is_some());
}

#[test]
fn cli_lang_setup_dry_run_and_migrate_json() {
    let out = Command::new(blazy_bin())
        .args(["--json", "lang", "setup", "--dry-run"])
        .output()
        .expect("failed to run lang setup dry-run");
    assert!(out.status.success());
    let json: Value = serde_json::from_slice(&out.stdout).expect("valid json");
    assert_eq!(json["ok"], true);
    let steps = json["data"].as_array().unwrap();
    assert!(steps.iter().any(|s| s["provider"] == "cargo"));

    let tmp = std::env::temp_dir().join("blazy_it_migrate.toml");
    std::fs::write(&tmp, "tools = [\"ripgrep\", \"fd\"]\n").unwrap();
    let mig = Command::new(blazy_bin())
        .args(["--json", "migrate", "--to", "linux", "--file", tmp.to_str().unwrap()])
        .output()
        .expect("failed to run migrate");
    let _ = std::fs::remove_file(&tmp);
    assert!(mig.status.success());
    let mig_json: Value = serde_json::from_slice(&mig.stdout).unwrap();
    assert_eq!(mig_json["ok"], true);
    assert_eq!(mig_json["data"]["mapped_count"], 2);
}

#[test]
fn cli_ask_dry_run_and_shell_hook_work() {
    let ask = Command::new(blazy_bin())
        .args(["--json", "ask", "install ripgrep and fd", "--dry-run"])
        .output()
        .expect("failed to run blazy ask");
    assert!(ask.status.success());
    let json: Value = serde_json::from_slice(&ask.stdout).expect("valid json");
    assert_eq!(json["ok"], true);
    let matched = json["data"]["matched_tools"].as_array().unwrap();
    assert!(matched.iter().any(|v| v == "ripgrep"));

    let hook = Command::new(blazy_bin())
        .args(["shell-hook", "pwsh"])
        .output()
        .expect("failed to run shell-hook");
    assert!(hook.status.success());
    let stdout = String::from_utf8_lossy(&hook.stdout);
    assert!(stdout.contains("blazy env --shell pwsh"));
}
