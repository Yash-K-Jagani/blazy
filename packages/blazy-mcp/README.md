# blazy-mcp

Zero-install MCP stdio launcher for [`blazy`](https://github.com/Yash-K-Jagani/blazy).

Use directly in Claude Code, Codex, OpenCode, or Cursor without pre-installing `blazy`:

```json
{
  "mcpServers": {
    "blazy": {
      "command": "npx",
      "args": ["-y", "blazy-mcp"]
    }
  }
}
```
