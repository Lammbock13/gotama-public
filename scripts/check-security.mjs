#!/usr/bin/env node
// Grundprüfung: Tokens, Browser-Speicher und externe Ziele.
// Prüft Quelltext und, falls vorhanden, den Frontend-Build.
// Exit 0 = keine Befunde, Exit 1 = Befund oder Lesefehler.

import { readFile, readdir, stat } from "node:fs/promises";
import { join, relative } from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

// fileURLToPath statt `.pathname`: unter Windows wäre `/D:/...` sonst ein
// doppelter Laufwerksbuchstabe und kein gültiger Pfad.
const ROOT = fileURLToPath(new URL("..", import.meta.url));
const TARGETS = ["src", "src-tauri/src", "index.html", "dist"];
const EXTENSIONS = new Set([".ts", ".tsx", ".js", ".jsx", ".css", ".html", ".rs", ".json"]);
const NATIVE_PREFIX = "src-tauri/src";

// Adressen, die in der Oberfläche höchstens als Text vorkommen dürfen.
// `react.dev/errors/` ist der Fehler-Link von React; `react.i18next.com` ist
// ein Hinweis-Link in einer Warnung der Bibliothek. Beide werden nur als Text
// erzeugt, nicht geladen.
const BASE_ALLOWED_HOSTS = [
  "127\\.0\\.0\\.1",
  "ipc\\.localhost",
  "www\\.w3\\.org",
  "schema\\.tauri\\.app",
  "react\\.dev\\/errors\\/",
  "react\\.i18next\\.com",
];

// Google-Endpunkte sind ausschließlich in der nativen Schicht erlaubt.
// Die Oberfläche spricht nie direkt mit Google.
const NATIVE_ALLOWED_HOSTS = [
  // Website des Anbieters im Impressum (wird über den Opener geöffnet).
  "mcww\\.devs\\.surf",
  "accounts\\.google\\.com",
  "oauth2\\.googleapis\\.com",
  "tasks\\.googleapis\\.com",
  "gmail\\.googleapis\\.com",
  "docs\\.googleapis\\.com",
  "www\\.googleapis\\.com",
  // Update-Kanal: Manifest, Signatur und Installer. Nur in der nativen
  // Schicht, nur GET ohne Kennungen.
  "gotama-updates\\.pages\\.dev",
  // Beispieladresse in den Rust-Tests (RFC 2606), kein Produktcode.
  "example\\.com",
];

function externalAddressRule(hosts) {
  return {
    id: "external-http",
    // Ein Hostname beginnt und endet mit einem Buchstaben oder einer Zahl.
    // So ist z. B. das Satzzeichen in „http://.“ kein Treffer.
    pattern: new RegExp(
      `https?:\\/\\/(?!(?:${hosts.join("|")}))[a-z0-9](?:[a-z0-9.-]*[a-z0-9])?`,
      "gi",
    ),
    message: "Externe Adresse im Quelltext.",
  };
}

const BROWSER_STORAGE = {
  id: "browser-storage",
  pattern: /\b(localStorage|sessionStorage)\b/g,
  message: "Browser-Speicher ist für Anmeldedaten gesperrt.",
};

const COOKIES = {
  id: "cookies",
  pattern: /\bdocument\.cookie\b/g,
  message: "Cookies werden nicht verwendet.",
};

const TOKEN_IN_URL = {
  id: "token-in-url",
  pattern: /[?&#](access_token|refresh_token|client_secret|id_token)=/g,
  message: "Anmeldedaten dürfen nicht in URLs stehen.",
};

const DYNAMIC_CODE = {
  id: "dynamic-code",
  pattern: /\b(eval\s*\(|new Function\s*\()/g,
  message: "Dynamischer Code ist gesperrt (CSP und Prüfbarkeit).",
};

const FRONTEND_RULES = [
  BROWSER_STORAGE,
  COOKIES,
  TOKEN_IN_URL,
  DYNAMIC_CODE,
  externalAddressRule(BASE_ALLOWED_HOSTS),
];

const NATIVE_RULES = [
  BROWSER_STORAGE,
  TOKEN_IN_URL,
  externalAddressRule([...BASE_ALLOWED_HOSTS, ...NATIVE_ALLOWED_HOSTS]),
];

// Diese Zeichenketten dürfen im ausgelieferten Frontend-Bundle nicht stehen
// (ADR 0007). Tokens bleiben in der nativen Schicht.
const BUNDLE_FORBIDDEN_STRINGS = ["client_secret", "refresh_token", "access_token"];

// `assets` darf nicht übersprungen werden: `dist/assets` enthält das gebaute
// JavaScript und CSS, also den Code, der wirklich ausgeliefert wird.
const IGNORED_DIRS = new Set(["node_modules", "target", "gen"]);

async function* walk(path) {
  let info;
  try {
    info = await stat(path);
  } catch {
    return; // Ziel existiert nicht (z. B. dist vor dem ersten Build).
  }

  if (info.isDirectory()) {
    for (const entry of await readdir(path)) {
      if (IGNORED_DIRS.has(entry)) continue;
      yield* walk(join(path, entry));
    }
    return;
  }

  const dot = path.lastIndexOf(".");
  if (dot === -1 || !EXTENSIONS.has(path.slice(dot))) return;
  yield path;
}

function rulesFor(relativePath) {
  return relativePath === NATIVE_PREFIX || relativePath.startsWith(`${NATIVE_PREFIX}/`)
    ? NATIVE_RULES
    : FRONTEND_RULES;
}

const findings = [];
let files = 0;

for (const target of TARGETS) {
  for await (const file of walk(join(ROOT, target))) {
    files += 1;
    // Immer mit `/`, damit die Regeln auch unter Windows greifen: `relative`
    // liefert dort Backslashes, und die Pfadprüfungen unten vergleichen mit `/`.
    const relativePath = relative(ROOT, file).replaceAll("\\", "/");
    const text = await readFile(file, "utf8");
    const lines = text.split("\n");

    for (const rule of rulesFor(relativePath)) {
      for (const match of text.matchAll(rule.pattern)) {
        const line = text.slice(0, match.index).split("\n").length;
        findings.push({
          file: relativePath,
          line,
          rule: rule.id,
          message: rule.message,
          text: lines[line - 1].trim().slice(0, 120),
        });
      }
    }

    if (relativePath.startsWith("dist/")) {
      for (const needle of BUNDLE_FORBIDDEN_STRINGS) {
        // Nur eigenständige Token-Namen zählen. Ein i18n-Schlüssel wie
        // `no_refresh_token` ist kein Tokenname und kein Zugangsdatum.
        const pattern = new RegExp(
          `(?<![A-Za-z0-9_])${needle}(?![A-Za-z0-9_])`
        );
        if (pattern.test(text)) {
          findings.push({
            file: relativePath,
            line: 0,
            rule: "bundle-secret",
            message: `Das Frontend-Bundle enthält „${needle}“; Tokens gehören nicht in die Oberfläche.`,
            text: "",
          });
        }
      }
    }
  }
}

// Die CSP muss Fremdinhalte ausschließen.
const config = JSON.parse(await readFile(join(ROOT, "src-tauri/tauri.conf.json"), "utf8"));
const csp = config?.app?.security?.csp ?? "";
const cspChecks = [
  ["default-src 'self'", csp.includes("default-src 'self'")],
  ["frame-src 'none'", csp.includes("frame-src 'none'")],
  ["object-src 'none'", csp.includes("object-src 'none'")],
  ["kein Wildcard-Host", !/(^|[\s;])(\*|https?:)\s/.test(csp) && !csp.includes("*")],
];

for (const [label, ok] of cspChecks) {
  if (!ok) {
    findings.push({ file: "src-tauri/tauri.conf.json", line: 0, rule: "csp", message: `CSP-Prüfung fehlgeschlagen: ${label}`, text: csp });
  }
}

const unique = new Map(findings.map((f) => [`${f.file}:${f.line}:${f.rule}`, f]));

if (unique.size === 0) {
  console.log(`OK: ${files} Dateien geprüft, keine Befunde.`);
  console.log("Geprüft: kein Browser-Speicher, keine Cookies, keine Tokens in URLs, kein dynamischer Code.");
  console.log("Geprüft: keine externen Adressen in der Oberfläche, Google-Endpunkte nur in der nativen Schicht.");
  console.log("Geprüft: kein Tokenname im Frontend-Bundle, CSP eng.");
  process.exit(0);
}

console.error(`FEHLER: ${unique.size} Befund(e) in ${files} geprüften Dateien.`);
for (const f of unique.values()) {
  console.error(`- ${f.file}:${f.line} [${f.rule}] ${f.message}`);
  if (f.text) console.error(`  ${f.text}`);
}
process.exit(1);
