import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import test, { after, before } from "node:test";
import { fileURLToPath } from "node:url";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import i18next from "i18next";
import { initReactI18next } from "react-i18next";
import { createServer } from "vite";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const de = JSON.parse(readFileSync(join(ROOT, "src/i18n/locales/de.json"), "utf8"));

let server;
let Dock;

before(async () => {
  await i18next.use(initReactI18next).init({
    resources: { de: { translation: de } },
    lng: "de",
    interpolation: { escapeValue: false },
  });
  server = await createServer({
    root: ROOT,
    logLevel: "silent",
    server: { middlewareMode: true },
    appType: "custom",
  });
  ({ Dock } = await server.ssrLoadModule("/src/components/Dock.tsx"));
});

after(async () => {
  await server.close();
});

function cssBlock(source, startMarker) {
  const start = source.indexOf(startMarker);
  assert.notEqual(start, -1, `CSS-Block ${startMarker} fehlt`);
  let depth = 0;
  let open = -1;
  for (let index = start; index < source.length; index += 1) {
    if (source[index] === "{") {
      if (depth === 0) open = index;
      depth += 1;
    } else if (source[index] === "}") {
      depth -= 1;
      if (depth === 0) return source.slice(open + 1, index);
    }
  }
  assert.fail(`CSS-Block ${startMarker} ist unvollständig`);
}

test("Mobile: Dockbar zeigt nur Symbole für Dashboard und die fünf Google-Dienste", () => {
  const html = renderToStaticMarkup(React.createElement(Dock, { active: "mail" }));
  const links = [...html.matchAll(/<a\b[^>]*href="([^"]+)"[^>]*>/g)];
  assert.deepEqual(
    links.map((match) => match[1]),
    ["#/search", "#/mail", "#/calendar", "#/tasks", "#/drive", "#/docs"],
  );

  // Einstellungen stehen nicht in der Dockbar.
  assert.ok(!html.includes("#/settings"));

  // Jedes Symbol hat einen Namen für Vorlesen und Tooltip, aber keinen sichtbaren Text.
  for (const [tag] of links.map((match) => [match[0]])) {
    assert.match(tag, /aria-label="[^"]+"/);
    assert.match(tag, /title="[^"]+"/);
  }
  const visibleText = html
    .replace(/<svg[\s\S]*?<\/svg>/g, "")
    .replace(/<[^>]+>/g, "")
    .trim();
  assert.equal(visibleText, "");

  // Genau der aktive Punkt ist hervorgehoben.
  assert.equal((html.match(/aria-current="page"/g) ?? []).length, 1);
  const activeLink = links.find((match) => match[0].includes('aria-current="page"'));
  assert.ok(activeLink);
  assert.equal(activeLink[1], "#/mail");

  const labels = links.map((match) => /aria-label="([^"]+)"/.exec(match[0])?.[1]);
  assert.deepEqual(labels, [
    "Suche",
    "Gmail",
    "Google Kalender",
    "Google Tasks",
    "Google Drive",
    "Google Docs",
  ]);
});

test("Mobile: AppShell enthält Dockbar, Desktop behält Seitenleiste", () => {
  const shell = readFileSync(join(ROOT, "src/components/AppShell.tsx"), "utf8");
  assert.ok(shell.includes("<Sidebar active={active} />"));
  assert.ok(shell.includes("<Dock active={active} />"));
});

test("Mobile: CSS schaltet über die Breite um und blendet die Desktop-Navigation aus", () => {
  const css = readFileSync(join(ROOT, "src/styles/app.css"), "utf8");
  const mobile = cssBlock(css, "@media (max-width: 720px) {");

  // Dockbar nur mobil sichtbar, unten fixiert, volle Breite, sicherer Abstand.
  const baseDock = cssBlock(css, ".dock {");
  assert.match(baseDock, /display:\s*none/);
  assert.match(mobile, /\.dock\s*\{[^}]*position:\s*fixed/);
  assert.match(mobile, /\.dock\s*\{[^}]*left:\s*0/);
  assert.match(mobile, /\.dock\s*\{[^}]*right:\s*0/);
  assert.match(mobile, /\.dock\s*\{[^}]*bottom:\s*0/);
  assert.match(mobile, /env\(safe-area-inset-bottom/);

  // Oben hält die Titelzeile den Platz der Statusleiste frei.
  assert.match(mobile, /\.titlebar\s*\{[^}]*env\(safe-area-inset-top/);
  assert.match(mobile, /\.titlebar\s*\{[^}]*padding-top:\s*env\(safe-area-inset-top/);
  const html = readFileSync(join(ROOT, "index.html"), "utf8");
  assert.match(html, /viewport-fit=cover/);

  // Keine seitliche Navigation, einspaltige Inhalte.
  assert.match(mobile, /\.sidebar\s*\{[^}]*display:\s*none/);
  assert.match(mobile, /\.workspace\s*\{[^}]*display:\s*block/);

  // Mobile Ansichten richten sich an die Google-Apps aus.
  assert.match(mobile, /\.mail-folders\s*\{[^}]*display:\s*flex/);
  assert.match(mobile, /\.mail-layout--detail \.mail-folders\s*\{[^}]*display:\s*none/);
  assert.match(mobile, /\.mail-reader\s*\{[^}]*display:\s*none/);
  assert.match(mobile, /\.mail-layout--detail \.mail-reader\s*\{[^}]*display:\s*flex/);
  assert.match(mobile, /\.calendar-panel\s*\{[^}]*display:\s*flex/);
  assert.match(mobile, /\.calendar-layout\s*\{[^}]*flex-direction:\s*column/);
  assert.match(mobile, /\.agenda-day\s*\{[^}]*display:\s*block/);
  assert.match(mobile, /\.drive-rail\s*\{[^}]*display:\s*none/);
  assert.match(mobile, /\.file-head\s*\{[^}]*display:\s*none/);
  assert.match(mobile, /\.docs-row\s*\{/);
  assert.match(mobile, /\.tasks-layout\s*\{/);
});

test("Mobile: Umschaltung hängt an der Breite, nicht am Betriebssystem", () => {
  const hook = readFileSync(join(ROOT, "src/lib/useMobile.ts"), "utf8");
  assert.ok(hook.includes('(max-width: 720px)'));
  assert.ok(hook.includes("matchMedia"));
  assert.ok(!hook.includes("userAgent"));
  assert.ok(!hook.includes("platform"));

  const mail = readFileSync(join(ROOT, "src/pages/MailPage.tsx"), "utf8");
  assert.ok(mail.includes("useMobileLayout"));
  assert.ok(mail.includes("mail-layout--detail"));
  assert.ok(mail.includes("mail.back"));

  const calendar = readFileSync(join(ROOT, "src/pages/CalendarPage.tsx"), "utf8");
  assert.ok(calendar.includes("listCalendarRange"));
  assert.ok(calendar.includes("listCalendars"));

  const drive = readFileSync(join(ROOT, "src/pages/DrivePage.tsx"), "utf8");
  assert.ok(drive.includes("listDrive"));
  assert.ok(drive.includes("previewDriveFile"));
  assert.ok(drive.includes("downloadDriveFile"));
  assert.ok(drive.includes("drive-lightbox"));
  assert.ok(drive.includes("drive-viewer-controls"));
  assert.ok(drive.includes("drive.preview.page"));

  const docs = readFileSync(join(ROOT, "src/pages/DocsPage.tsx"), "utf8");
  assert.ok(docs.includes("listDocs"));
  assert.ok(docs.includes("getDoc"));
  assert.ok(docs.includes("updateDoc"));
});
