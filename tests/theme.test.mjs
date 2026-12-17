import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import test, { after, before } from "node:test";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const MIN_CONTRAST = 4.5;

let server;
let theme;

before(async () => {
  server = await createServer({
    root: ROOT,
    logLevel: "silent",
    server: { middlewareMode: true },
    appType: "custom",
  });
  theme = await server.ssrLoadModule("/src/lib/theme.ts");
});

after(async () => {
  await server.close();
});

function fakeRoot() {
  const properties = new Map();
  return {
    dataset: {},
    properties,
    style: {
      setProperty: (name, value) => properties.set(name, value),
      removeProperty: (name) => properties.delete(name),
    },
  };
}

function cssBlock(source, selector) {
  const start = source.indexOf(selector);
  assert.notEqual(start, -1, `CSS-Block ${selector} fehlt in tokens.css`);
  const open = source.indexOf("{", start);
  const close = source.indexOf("}", open);
  assert.ok(open !== -1 && close !== -1, `CSS-Block ${selector} ist unvollständig`);
  return source.slice(open + 1, close);
}

function cssVariables(block) {
  const variables = {};
  for (const match of block.matchAll(/--([a-z0-9-]+):\s*([^;]+);/g)) {
    variables[match[1]] = match[2].trim();
  }
  return variables;
}

test("Darstellung: Standard bleibt voreingestellt, Themenwechsel setzt und entfernt Variablen", () => {
  assert.deepEqual([...theme.APPEARANCE_OPTIONS], [
    "standard",
    "dark",
    "light",
    "custom",
  ]);
  assert.equal(theme.DEFAULT_APPEARANCE, "standard");
  assert.equal(theme.DEFAULT_ACCENT, "#aec8aa");
  assert.equal(theme.isAppearanceId("standard"), true);
  assert.equal(theme.isAppearanceId("custom"), true);
  assert.equal(theme.isAppearanceId("neon"), false);

  const root = fakeRoot();

  theme.applyAppearance("light", "#aec8aa", root);
  assert.equal(root.dataset.appearance, "light");
  assert.equal(root.properties.size, 0);

  theme.applyAppearance("dark", "#aec8aa", root);
  assert.equal(root.dataset.appearance, "dark");
  assert.equal(root.properties.size, 0);

  theme.applyAppearance("standard", "#aec8aa", root);
  assert.equal(root.dataset.appearance, "standard");
  assert.equal(root.properties.size, 0);

  theme.applyAppearance("custom", "#1A2B3C", root);
  assert.equal(root.dataset.appearance, "custom");
  assert.equal(root.properties.get("--accent"), "#1a2b3c");
  assert.ok(root.properties.has("--accent-ink"));
  assert.ok(root.properties.has("--accent-text"));
  assert.ok(root.properties.has("--accent-soft"));
  assert.ok(root.properties.has("--ring"));

  // Zurück auf ein festes Thema: Inline-Werte der eigenen Farbe verschwinden.
  theme.applyAppearance("light", "#1a2b3c", root);
  assert.equal(root.dataset.appearance, "light");
  assert.equal(root.properties.size, 0);

  // Unbekannte Werte fallen auf Standard zurück; ungültige Akzente auf Salbei.
  theme.applyAppearance("neon", "#123456", root);
  assert.equal(root.dataset.appearance, "standard");
  assert.equal(root.properties.size, 0);

  theme.applyAppearance("custom", "kein-hex", root);
  assert.equal(root.dataset.appearance, "custom");
  assert.equal(root.properties.get("--accent"), "#aec8aa");

  // Ein Neustart mit gespeicherter Wahl stellt dieselben Variablen wieder her.
  const saved = fakeRoot();
  theme.applyAppearance("custom", "#1a2b3c", saved);
  const restarted = fakeRoot();
  theme.applyAppearance("custom", "#1a2b3c", restarted);
  assert.equal(restarted.dataset.appearance, "custom");
  assert.equal(
    restarted.properties.get("--accent"),
    saved.properties.get("--accent"),
  );
  assert.equal(
    restarted.properties.get("--accent-ink"),
    saved.properties.get("--accent-ink"),
  );
});

test("Akzentfarben: Hex-Prüfung, gespeicherter Wert und Kontrast", () => {
  assert.equal(theme.normalizeAccent("#AABBCC"), "#aabbcc");
  assert.equal(theme.normalizeAccent("112233"), "#112233");
  assert.equal(theme.normalizeAccent("  #aBcDeF "), "#abcdef");
  assert.equal(theme.normalizeAccent(""), null);
  assert.equal(theme.normalizeAccent("rot"), null);
  assert.equal(theme.normalizeAccent("#12345"), null);
  assert.equal(theme.normalizeAccent("#1234567"), null);
  assert.equal(theme.normalizeAccent("#gggggg"), null);
  assert.equal(theme.normalizeAccent(null), null);

  assert.equal(theme.readableInk("#ffffff"), "#000000");
  assert.equal(theme.readableInk("#000000"), "#ffffff");
  assert.equal(theme.readableInk("#777777"), "#000000");

  const surfaces = [
    "#0a080e",
    "#0f0c13",
    "#17131d",
    "#1d1825",
    "#251f2e",
    "#1b1622",
  ];
  const samples = [
    "#000000",
    "#ffffff",
    "#777777",
    "#808080",
    "#aec8aa",
    "#ff0000",
    "#00ff00",
    "#0000ff",
    "#ffff00",
    "#123456",
    "#fefefe",
    "#010101",
    "#7f7f7f",
  ];
  for (let red = 0; red <= 255; red += 51) {
    for (let green = 0; green <= 255; green += 51) {
      for (let blue = 0; blue <= 255; blue += 51) {
        samples.push(theme.rgbToHex(red, green, blue));
      }
    }
  }

  for (const raw of samples) {
    const palette = theme.buildAccentPalette(raw);
    const normalized = theme.normalizeAccent(raw);

    assert.equal(palette.accent, normalized, `${raw}: Akzent muss erhalten bleiben`);
    assert.ok(
      theme.contrastRatio(palette.accentInk, palette.accent) >= MIN_CONTRAST,
      `${raw}: Text auf Akzentfläche muss mindestens 4,5:1 erreichen`,
    );
    assert.ok(
      theme.contrastRatio(palette.accentInk, palette.accentStrong) >= MIN_CONTRAST,
      `${raw}: Text auf Hover-Akzentfläche muss mindestens 4,5:1 erreichen`,
    );
    assert.notEqual(
      palette.accentStrong,
      palette.accent,
      `${raw}: Hover-Akzent muss sich sichtbar unterscheiden`,
    );
    for (const surface of surfaces) {
      assert.ok(
        theme.contrastRatio(palette.accentText, surface) >= MIN_CONTRAST,
        `${raw}: Akzenttext auf ${surface} muss mindestens 4,5:1 erreichen`,
      );
    }
  }

  // Sehr dunkle Wünsche werden für Text aufgehellt, die Fläche bleibt exakt.
  const dark = theme.buildAccentPalette("#000000");
  assert.equal(dark.accent, "#000000");
  assert.equal(dark.accentInk, "#ffffff");
  assert.notEqual(dark.accentText, "#000000");
  assert.ok(theme.contrastRatio(dark.accentText, "#0f0c13") >= MIN_CONTRAST);

  const light = theme.buildAccentPalette("#ffffff");
  assert.equal(light.accent, "#ffffff");
  assert.equal(light.accentInk, "#000000");
  assert.ok(theme.contrastRatio(light.accentInk, light.accent) >= MIN_CONTRAST);
});

test("Tokens: Standard unverändert, Dunkel und Hell kontrastreich", () => {
  const css = readFileSync(join(ROOT, "src/styles/tokens.css"), "utf8");
  const themes = {
    standard: cssVariables(cssBlock(css, ":root {")),
    dark: cssVariables(cssBlock(css, ':root[data-appearance="dark"] {')),
    light: cssVariables(cssBlock(css, ':root[data-appearance="light"] {')),
  };

  // Standardwerte bleiben die bisherigen Pflaume/Eierschale-Farben.
  assert.equal(themes.standard.bg, "#0f0c13");
  assert.equal(themes.standard.surface, "#17131d");
  assert.equal(themes.standard.text, "#f3eee6");
  assert.equal(themes.standard.accent, "#aec8aa");
  assert.equal(themes.standard["accent-text"], "#aec8aa");
  assert.equal(themes.standard["accent-ink"], "#131a12");

  const pairs = [
    ["text", "bg"],
    ["text", "surface"],
    ["text", "surface-2"],
    ["text", "surface-3"],
    ["muted", "surface"],
    ["muted", "surface-2"],
    ["muted", "surface-3"],
    ["accent-text", "surface"],
    ["accent-text", "surface-2"],
    ["accent-text", "surface-3"],
    ["accent-ink", "accent"],
    ["accent-ink", "accent-strong"],
  ];
  for (const [name, variables] of Object.entries(themes)) {
    for (const [foreground, background] of pairs) {
      assert.ok(variables[foreground], `${name}: --${foreground} fehlt`);
      assert.ok(variables[background], `${name}: --${background} fehlt`);
      assert.ok(
        theme.contrastRatio(variables[foreground], variables[background]) >=
          MIN_CONTRAST,
        `${name}: --${foreground} auf --${background} muss mindestens 4,5:1 erreichen`,
      );
    }
    assert.ok(
      theme.contrastRatio(variables.dim, variables.surface) >= MIN_CONTRAST,
      `${name}: --dim auf --surface muss mindestens 4,5:1 erreichen`,
    );
  }

  // In den neuen festen Themen ist auch der leiseste Text überall lesbar.
  for (const name of ["dark", "light"]) {
    for (const background of ["surface", "surface-2", "surface-3"]) {
      assert.ok(
        theme.contrastRatio(themes[name].dim, themes[name][background]) >=
          MIN_CONTRAST,
        `${name}: --dim auf --${background} muss mindestens 4,5:1 erreichen`,
      );
    }
  }
});
