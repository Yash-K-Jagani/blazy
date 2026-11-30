# `blazy mcp` Server Reference

Start `blazy mcp` over stdio to expose 8 tools over JSON-RPC 2.0 (`protocolVersion: "2024-11-05"`):

| Tool | Purpose | Safety Notes |
| :--- | :--- | :--- |
| `detect_providers` | List all 22 providers, availability, versions, capabilities | Cached in-memory; pass `{"refresh": true}` to rescan |
| `search_packages` | Search packages across available providers | Read-only |
| `list_installed` | List installed packages across providers | Read-only |
| `plan_action` | Build a deterministic `ExecutionPlan` | Zero side effects |
| `apply_plan` | Execute `add` / `remove` / `update` | **Defaults to `dry_run: true`**; pass `dry_run: false` to execute |
| `which_command` | Inspect `PATH` shadowing and owning manager | Read-only |
| `audit_duplicates` | Find cross-provider duplicate installs | Read-only |
| `check_outdated` | Check available updates across providers | Read-only |
