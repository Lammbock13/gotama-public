import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import i18next from "i18next";
import { createServer } from "vite";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const LOCALES = join(ROOT, "src/i18n/locales");
const LANGUAGE_CODES = [
  "de",
  "en",
  "fr",
  "es",
  "it",
  "pt",
  "nl",
  "pl",
  "sv",
  "da",
  "no",
  "fi",
  "cs",
  "el",
  "tr",
];

function readLocale(code) {
  return JSON.parse(readFileSync(join(LOCALES, `${code}.json`), "utf8"));
}

function flatten(value, prefix = "", out = new Map()) {
  for (const [key, entry] of Object.entries(value)) {
    const path = prefix ? `${prefix}.${key}` : key;
    if (typeof entry === "string") {
      out.set(path, entry);
    } else if (entry && typeof entry === "object" && !Array.isArray(entry)) {
      flatten(entry, path, out);
    } else {
      out.set(path, entry);
    }
  }
  return out;
}

function placeholders(text) {
  return [
    ...new Set(Array.from(text.matchAll(/\{\{(\w+)\}\}/g), (match) => match[1])),
  ].sort();
}

const german = flatten(readLocale("de"));

const PRODUCT_NAMES = {
  de: ["Google Kalender", "Google Tasks", "Google Drive", "Google Docs", "Google Sheets", "Google Präsentationen"],
  en: ["Google Calendar", "Google Tasks", "Google Drive", "Google Docs", "Google Sheets", "Google Slides"],
  fr: ["Google Agenda", "Google Tasks", "Google Drive", "Google Docs", "Google Sheets", "Google Slides"],
  es: ["Google Calendar", "Google Tasks", "Google Drive", "Documentos de Google", "Hojas de cálculo de Google", "Presentaciones de Google"],
  it: ["Google Calendar", "Google Tasks", "Google Drive", "Documenti Google", "Fogli Google", "Presentazioni Google"],
  pt: ["Calendário Google", "Google Tasks", "Google Drive", "Google Docs", "Google Sheets", "Google Slides"],
  nl: ["Google Agenda", "Google Tasks", "Google Drive", "Google Documenten", "Google Spreadsheets", "Google Presentaties"],
  pl: ["Kalendarz Google", "Listy zadań Google", "Dysk Google", "Dokumenty Google", "Arkusze Google", "Prezentacje Google"],
  sv: ["Google Kalender", "Google Tasks", "Google Drive", "Google Dokument", "Google Kalkylark", "Google Presentationer"],
  da: ["Google Kalender", "Google Huskeliste", "Google Drev", "Google Docs", "Google Sheets", "Google Slides"],
  no: ["Google Kalender", "Google Huskeliste", "Google Disk", "Google Dokumenter", "Google Regneark", "Google Presentasjoner"],
  fi: ["Google Kalenteri", "Google Tasks", "Google Drive", "Google Docs", "Google Sheets", "Google Slides"],
  cs: ["Kalendář Google", "Úkoly Google", "Disk Google", "Dokumenty Google", "Tabulky Google", "Prezentace Google"],
  el: ["Ημερολόγιο Google", "Google Tasks", "Google Drive", "Έγγραφα Google", "Φύλλα Google", "Παρουσιάσεις Google"],
  tr: ["Google Takvim", "Google Görevler", "Google Drive", "Google Dokümanlar", "Google E-Tablolar", "Google Slaytlar"],
};

const PRODUCT_KEYS = {
  "calendar.eyebrow": 0,
  "calendar.title": 0,
  "nav.calendar.label": 0,
  "services.calendar": 0,
  "tasks.eyebrow": 1,
  "tasks.title": 1,
  "nav.tasks.label": 1,
  "services.tasks": 1,
  "drive.eyebrow": 2,
  "drive.title": 2,
  "nav.drive.label": 2,
  "services.drive": 2,
  "docs.eyebrow": 3,
  "docs.title": 3,
  "nav.docs.label": 3,
  "services.docs": 3,
  "search.fileKind.docs": 3,
  "search.fileKind.sheets": 4,
  "search.fileKind.slides": 5,
};

const GOOGLE_PRODUCT_WORDS = new Set([
  "Calendar",
  "Calendario",
  "Calendário",
  "Kalender",
  "Kalendář",
  "Kalendarz",
  "Kalenteri",
  "Ημερολόγιο",
  "Agenda",
  "Tasks",
  "Tareas",
  "Tâches",
  "Attività",
  "Úkoly",
  "Listy",
  "Drive",
  "Dysk",
  "Disk",
  "Drev",
  "Docs",
  "Documentos",
  "Documenti",
  "Documenten",
  "Dokumenter",
  "Dokumenty",
  "Dokument",
  "Έγγραφα",
  "Sheets",
  "Slides",
  "Fogli",
  "Arkusze",
  "Kalkylark",
  "Regneark",
  "Tabulky",
  "Φύλλα",
  "Präsentationen",
  "Presentasjoner",
  "Prezentace",
  "Spreadsheets",
  "Presentaties",
  "Presentationer",
  "Παρουσιάσεις",
  "Huskeliste",
  "Takvim",
  "Görevler",
  "Dokümanlar",
  "Slaytlar",
  "Gmail",
]);

test("alle Sprachdateien haben dieselben Schlüssel wie de.json und keine leeren Texte", () => {
  for (const code of LANGUAGE_CODES) {
    const flat = flatten(readLocale(code));
    assert.deepEqual(
      [...flat.keys()].sort(),
      [...german.keys()].sort(),
      `${code}.json hat andere Schlüssel als de.json`,
    );
    for (const [key, value] of flat) {
      assert.equal(typeof value, "string", `${code}.json: ${key} ist kein Text`);
      assert.ok(value.trim().length > 0, `${code}.json: ${key} ist leer`);
      assert.deepEqual(
        placeholders(value),
        placeholders(german.get(key)),
        `${code}.json: Platzhalter in ${key} weichen von de.json ab`,
      );
    }
  }
});

test("keine Platzhaltertexte für noch nicht ausgebaute Ansichten", () => {
  for (const code of LANGUAGE_CODES) {
    const flat = flatten(readLocale(code));
    for (const [key, value] of flat) {
      assert.ok(
        !/noch nicht ausgebaut|not yet built|not built yet/i.test(value),
        `${code}.json: ${key} enthält noch einen Platzhaltertext`,
      );
    }
    assert.notEqual(flat.get("mail.empty.text"), "");
  }
  for (const key of [
    "mail.compose",
    "mail.actions.reply",
    "mail.actions.archive",
    "calendar.previous",
    "calendar.calendars",
    "drive.preview.title",
    "drive.download",
    "docs.edit",
    "docs.save",
    "errors.doc_complex",
  ]) {
    assert.ok(german.has(key), `de.json fehlt ${key}`);
  }
});

test("Google-Produktnamen sind in allen Sprachen offiziell geschrieben", () => {
  for (const code of LANGUAGE_CODES) {
    const flat = flatten(readLocale(code));
    const names = PRODUCT_NAMES[code];
    assert.ok(names, `Produktnamen für ${code} fehlen im Test`);

    for (const [key, index] of Object.entries(PRODUCT_KEYS)) {
      assert.equal(
        flat.get(key),
        names[index],
        `${code}.json: ${key} muss „${names[index]}“ heißen`,
      );
    }
    for (const key of ["nav.mail.label", "mail.eyebrow", "mail.title", "services.gmail"]) {
      assert.equal(flat.get(key), "Gmail", `${code}.json: ${key} muss „Gmail“ heißen`);
    }
    assert.ok(
      flat.get("scopes.gmailModify").startsWith("Gmail"),
      `${code}.json: scopes.gmailModify muss mit „Gmail“ beginnen`,
    );

    const allowedGoogleNames = new Set(
      names.filter((name) => name.startsWith("Google ")),
    );
    for (const [key, value] of flat) {
      for (const match of value.matchAll(/Google\s+(\p{L}+)/gu)) {
        const token = match[1];
        if (!GOOGLE_PRODUCT_WORDS.has(token)) continue;
        assert.ok(
          allowedGoogleNames.has(match[0]),
          `${code}.json: ${key} enthält die falsche Schreibweise „${match[0]}“`,
        );
      }
    }
  }
});

test("Prüfmeldungen nennen keine Google-Cloud-Schritte und keine API-Knöpfe", () => {
  for (const code of LANGUAGE_CODES) {
    const flat = flatten(readLocale(code));
    for (const key of [
      "errors.check_service_disabled",
      "errors.check_forbidden",
      "errors.check_api_error",
    ]) {
      assert.ok(
        !/Google[\s-]*Cloud|Cloud[\s-]*Console|Κονσόλα/i.test(flat.get(key)),
        `${code}.json: ${key} enthält noch einen Hinweis auf die Google Cloud Console`,
      );
    }
    assert.ok(!flat.has("setup.step2.enableApi"), `${code}.json: enableApi ist noch vorhanden`);
    assert.ok(!flat.has("setup.step2.missingApis"), `${code}.json: missingApis ist noch vorhanden`);
  }
});

test("die Quelldatei de.json enthält die erwarteten Schlüssel", () => {
  for (const key of [
    "search.title",
    "setup.checkingTitle",
    "settings.language.title",
    "settings.appearance.title",
    "errors.invalid_appearance",
    "errors.invalid_accent",
    "errors.check_service_disabled",
    "common.cancel",
  ]) {
    assert.ok(german.has(key), `de.json fehlt ${key}`);
  }
});

test("Sprachwechsel schaltet Texte sofort um und Pluralformen passen", async () => {
  const resources = Object.fromEntries(
    LANGUAGE_CODES.map((code) => [code, { translation: readLocale(code) }]),
  );
  const instance = i18next.createInstance();
  await instance.init({
    resources,
    lng: "de",
    fallbackLng: "en",
    supportedLngs: LANGUAGE_CODES,
    interpolation: { escapeValue: false },
    returnNull: false,
  });

  assert.equal(instance.t("app.booting"), "Gotama wird gestartet …");
  assert.equal(instance.t("setup.step1.start"), "Los geht's");
  assert.equal(instance.t("settings.language.title"), "Sprache");
  assert.equal(
    instance.t("tasks.openCount", { count: 1, formattedCount: "1" }),
    "1 offene Aufgabe",
  );
  assert.equal(
    instance.t("tasks.openCount", { count: 3, formattedCount: "3" }),
    "3 offene Aufgaben",
  );

  await instance.changeLanguage("fr");
  assert.equal(instance.t("settings.language.title"), resources.fr.translation.settings.language.title);
  assert.notEqual(instance.t("settings.language.title"), "Sprache");
  assert.equal(instance.t("setup.step1.start"), resources.fr.translation.setup.step1.start);

  await instance.changeLanguage("pl");
  const one = instance.t("tasks.openCount", { count: 1, formattedCount: "1" });
  const few = instance.t("tasks.openCount", { count: 2, formattedCount: "2" });
  const many = instance.t("tasks.openCount", { count: 5, formattedCount: "5" });
  assert.ok(one.includes("1"), "polnische Einzahl fehlt");
  assert.ok(few.includes("2"), "polnische Few-Form fehlt");
  assert.ok(many.includes("5"), "polnische Many-Form fehlt");
  assert.notEqual(one.replace("1", ""), few.replace("2", ""));
  assert.notEqual(few.replace("2", ""), many.replace("5", ""));

  await instance.changeLanguage("tr");
  assert.equal(instance.t("settings.language.title"), "Dil");
  assert.equal(instance.t("settings.appearance.title"), "Görünüm");
  assert.equal(instance.t("settings.appearance.custom"), "Özel renk");
  assert.equal(instance.t("calendar.title"), "Google Takvim");
  assert.equal(instance.t("services.tasks"), "Google Görevler");
  assert.equal(
    instance.t("tasks.openCount", { count: 3, formattedCount: "3" }),
    "3 açık görev",
  );

  await instance.changeLanguage("de");
  assert.equal(instance.t("search.title"), "Suche");
});

test("Sprachwahl: gespeicherte Sprache vor Systemsprache, sonst Englisch", async () => {
  const server = await createServer({
    root: ROOT,
    logLevel: "silent",
    server: { middlewareMode: true },
    appType: "custom",
  });
  try {
    const { resolveLanguage, isLanguageCode, SUPPORTED_LANGUAGES } =
      await server.ssrLoadModule("/src/i18n/languages.ts");

    assert.deepEqual(
      SUPPORTED_LANGUAGES.map((entry) => entry.code),
      LANGUAGE_CODES,
    );
    assert.equal(SUPPORTED_LANGUAGES.length, 15);
    assert.equal(SUPPORTED_LANGUAGES[0].label, "Deutsch");
    assert.equal(SUPPORTED_LANGUAGES[1].label, "English");
    assert.equal(SUPPORTED_LANGUAGES[2].label, "Français");
    assert.equal(SUPPORTED_LANGUAGES[14].code, "tr");
    assert.equal(SUPPORTED_LANGUAGES[14].label, "Türkçe");

    assert.equal(resolveLanguage("fr", ["en-US"]), "fr");
    assert.equal(resolveLanguage(null, ["en-GB"]), "en");
    assert.equal(resolveLanguage(undefined, ["pl-PL"]), "pl");
    assert.equal(resolveLanguage(null, ["nb-NO"]), "no");
    assert.equal(resolveLanguage(null, ["nn-NO"]), "no");
    assert.equal(resolveLanguage(null, ["tr-TR"]), "tr");
    assert.equal(resolveLanguage(null, ["ja-JP"]), "en");
    assert.equal(resolveLanguage("xx", ["ja-JP"]), "en");
    assert.equal(resolveLanguage("xx", ["es-ES"]), "es");
    assert.equal(resolveLanguage("cs"), "cs");
    assert.equal(resolveLanguage("tr", ["de-DE"]), "tr");
    assert.equal(isLanguageCode("tr"), true);
    assert.equal(isLanguageCode("el"), true);
    assert.equal(isLanguageCode("xx"), false);
  } finally {
    await server.close();
  }
});
