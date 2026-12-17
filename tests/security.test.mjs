import assert from "node:assert/strict";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, extname, join, relative } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const SKIP_DIRS = new Set([
  ".git",
  "node_modules",
  "target",
  "gen",
  "dist",
  "dist-apt",
]);
const TEXT_EXTENSIONS = new Set([
  ".ts",
  ".tsx",
  ".js",
  ".jsx",
  ".mjs",
  ".rs",
  ".json",
  ".toml",
  ".md",
  ".yml",
  ".yaml",
  ".html",
  ".css",
  ".sh",
  ".py",
]);
const SKIP_FILES = new Set(["package-lock.json", "Cargo.lock"]);

function collectFiles(dir, out = []) {
  for (const entry of readdirSync(dir)) {
    if (SKIP_DIRS.has(entry)) continue;
    const path = join(dir, entry);
    const info = statSync(path);
    if (info.isDirectory()) {
      collectFiles(path, out);
    } else if (
      !SKIP_FILES.has(entry) &&
      TEXT_EXTENSIONS.has(extname(entry))
    ) {
      out.push({
        path,
        relative: relative(ROOT, path).replaceAll("\\", "/"),
        text: readFileSync(path, "utf8"),
      });
    }
  }
  return out;
}

const files = collectFiles(ROOT);

test("Produktcode startet keine Shell und führt keinen dynamischen Code aus", () => {
  const forbidden = [
    /\bCommand::new\b/,
    /\bstd::process::Command\b/,
    /\bprocess::Command\b/,
    /\/bin\/(?:sh|bash)\b/,
    /\b(?:powershell|cmd\.exe)\b/i,
    /\bdangerouslySetInnerHTML\b/,
    /\binnerHTML\b/,
    /\beval\s*\(/,
    /\bnew Function\s*\(/,
  ];
  const hits = [];
  for (const file of files) {
    if (
      !file.relative.startsWith("src/") &&
      !file.relative.startsWith("src-tauri/src/") &&
      file.relative !== "index.html"
    ) {
      continue;
    }
    for (const pattern of forbidden) {
      if (pattern.test(file.text)) {
        hits.push(`${file.relative}: ${pattern}`);
      }
    }
  }
  assert.deepEqual(hits, []);
});

test("Quellbaum enthält keine privaten Schlüssel oder echten Client-Geheimnisse", () => {
  const forbidden = [
    /-----BEGIN [A-Z ]*PRIVATE KEY-----/,
    /\bGOCSPX-[A-Za-z0-9_-]{10,}\b/,
    /\bghp_[A-Za-z0-9]{20,}\b/,
    /\bgithub_pat_[A-Za-z0-9_]{20,}\b/,
    /\bAKIA[0-9A-Z]{16}\b/,
    /\bAIza[0-9A-Za-z_-]{25,}\b/,
    /\b\d{12}-[a-z0-9_-]{20,}\.apps\.googleusercontent\.com\b/,
  ];
  const hits = [];
  for (const file of files) {
    for (const pattern of forbidden) {
      if (pattern.test(file.text)) {
        hits.push(`${file.relative}: ${pattern}`);
      }
    }
  }
  assert.deepEqual(hits, []);
});

test("Gitignore schützt lokale Client-Dateien und Schlüssel", () => {
  const ignore = readFileSync(join(ROOT, ".gitignore"), "utf8");
  for (const pattern of [
    ".env",
    ".secrets/",
    "**/oauth-client.json",
    "**/product-client.json",
    "*.pem",
    "*.key",
  ]) {
    assert.ok(ignore.includes(pattern), `Muster fehlt: ${pattern}`);
  }
});
