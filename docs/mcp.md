# `blazy mcp` Server Reference

Start `blazy mcp` over stdio to expose 8 tools over JSON-RPC 2.0 (`protocolVersion: "2024-11-05"`):

| Tool | Purpose | Safety Notes |
| :--- | :--- | :--- |
| `detect_providers` | List all providers, availability, versions, capabilities | Cached in-memory; pass `{"refresh": true}` to rescan |
| `search_packages` | Search packages across available providers | Read-only |
| `list_installed` | List installed packages across providers | Read-only |
| `plan_action` | Build a deterministic `ExecutionPlan` | Zero side effects |
| `apply_plan` | Execute `add` / `remove` / `update` | **Defaults to `dry_run: true`**; pass `dry_run: false` to execute |
| `which_command` | Inspect `PATH` shadowing and owning manager | Read-only |
| `audit_duplicates` | Find cross-provider duplicate installs | Read-only |
| `check_outdated` | Check available updates across providers | Read-only |

---

## JSON-RPC 2.0 Examples

### Initialize & List Tools
```json
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}
{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}
```

### Tool Calls
1. **`detect_providers`**
   ```json
   {"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"detect_providers","arguments":{"refresh":false}}}
   ```
2. **`search_packages`**
   ```json
   {"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"search_packages","arguments":{"query":"ripgrep","providers":["scoop","winget"]}}}
   ```
3. **`list_installed`**
   ```json
   {"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"list_installed","arguments":{"providers":["uv"]}}}
   ```
4. **`plan_action`**
   ```json
   {"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"plan_action","arguments":{"action":"add","target":"rg"}}}
   ```
5. **`apply_plan` (defaults to `dry_run: true`)**
   ```json
   {"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"apply_plan","arguments":{"action":"add","target":"scoop:ripgrep","dry_run":true}}}
   ```
6. **`which_command`**
   ```json
   {"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"which_command","arguments":{"command":"cargo"}}}
   ```
7. **`audit_duplicates`**
   ```json
   {"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"audit_duplicates","arguments":{}}}
   ```
8. **`check_outdated`**
   ```json
   {"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"check_outdated","arguments":{"providers":["scoop","pip"]}}}
   ```
   Each item in `outdated` uses fields: `provider`, `id`, `name`, `current_version`, `latest_version`.
