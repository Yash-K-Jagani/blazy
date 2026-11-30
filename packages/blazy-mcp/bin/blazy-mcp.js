#!/usr/bin/env node
"use strict";

const { spawnSync, execFileSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");

const REPO = "Yash-K-Jagani/blazy";

function assetName() {
  const p = process.platform;
  const a = process.arch;
  if (p === "win32") return "blazy-windows-x86_64.zip";
  if (p === "linux") return "blazy-linux-x86_64.tar.gz";
  if (p === "darwin") {
    return a === "arm64" ? "blazy-macos-aarch64.tar.gz" : "blazy-macos-x86_64.tar.gz";
  }
  throw new Error(`Unsupported platform: ${p} ${a}`);
}

function findOnPath() {
  const cmd = process.platform === "win32" ? "where.exe" : "which";
  const res = spawnSync(cmd, ["blazy"], { encoding: "utf8" });
  if (res.status === 0 && res.stdout.trim()) {
    return res.stdout.trim().split(/\r?\n/)[0];
  }
  return null;
}

function ensureBinary() {
  const existing = findOnPath();
  if (existing) return existing;

  const cacheDir = path.join(os.homedir(), ".cache", "blazy-mcp");
  const binName = process.platform === "win32" ? "blazy.exe" : "blazy";
  const binPath = path.join(cacheDir, binName);
  if (fs.existsSync(binPath)) return binPath;

  fs.mkdirSync(cacheDir, { recursive: true });
  const asset = assetName();
  const url = `https://github.com/${REPO}/releases/latest/download/${asset}`;
  const archive = path.join(cacheDir, asset);

  if (process.platform === "win32") {
    execFileSync(
      "powershell.exe",
      [
        "-NoProfile",
        "-Command",
        `Invoke-WebRequest '${url}' -OutFile '${archive}'; Expand-Archive '${archive}' -DestinationPath '${cacheDir}' -Force`,
      ],
      { stdio: "inherit" }
    );
  } else {
    execFileSync("sh", ["-c", `curl -fsSL '${url}' -o '${archive}' && tar -xzf '${archive}' -C '${cacheDir}' && chmod +x '${binPath}'`], {
      stdio: "inherit",
    });
  }
  return binPath;
}

const bin = ensureBinary();
const res = spawnSync(bin, ["mcp", ...process.argv.slice(2)], { stdio: "inherit" });
process.exit(res.status ?? 1);
