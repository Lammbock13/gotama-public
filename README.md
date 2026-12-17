# Gotama

[Deutsch](#deutsch) | [English](#english)

## Deutsch

Gotama führt Gmail, Google Kalender, Google Tasks, Google Drive und Google Docs
in einer Oberfläche zusammen. Die App läuft vollständig lokal auf deinem Gerät:
Es gibt kein Hersteller-Backend und keine zentrale Kontoverwaltung. Die Anmeldung
läuft direkt bei Google im Systembrowser über OAuth 2.0 mit PKCE; die
Zugangsdaten liegen im sicheren Speicher des Systems.

Gotama eignet sich für private Google-Konten und Google Workspace. Bei Google
Workspace legt der Administrator fest, ob die App freigegeben ist.

**Plattformen:** Windows, macOS, Linux (Ubuntu/Debian mit `.deb` und
Paketquelle) und Android (APK). Die iPhone-App ist in Entwicklung.

**Download und Website:** https://gotama.pages.dev

**Entwickler:** MCWW – https://mcww.devs.surf

**Hinweis:** Eigenständiges Produkt, kein offizielles Google-Produkt. Gmail,
Google Kalender, Google Tasks, Google Drive und Google Docs sind Marken von
Google LLC.

### Entwicklung

```bash
npm ci
npm run build
npm run check
cd src-tauri && cargo test
npm run tauri build
```

Der Google-OAuth-Client für Release-Builds liegt nicht im Repository. Der Build
liest ihn aus der Umgebung oder aus einer Datei außerhalb des Repositories
(`src-tauri/build.rs`). Eine Projektlizenz ist noch nicht festgelegt; Hinweise zu
Drittanbieter-Software stehen in `THIRD_PARTY_NOTICES.md`. Sicherheitsmeldungen
stehen in `SECURITY.md`.

## English

Gotama brings Gmail, Google Calendar, Google Tasks, Google Drive and Google Docs
together in one app. It runs fully on your device: there is no vendor backend
and no central account. Sign-in happens directly at Google in the system browser
via OAuth 2.0 with PKCE; credentials are stored in the system's secure storage.

Gotama works with personal Google accounts and Google Workspace. With Google
Workspace, your administrator decides whether the app is allowed.

**Platforms:** Windows, macOS, Linux (Ubuntu/Debian with `.deb` and package
repository) and Android (APK). The iPhone app is in development.

**Download and website:** https://gotama.pages.dev

**Developer:** MCWW – https://mcww.devs.surf

**Notice:** Independent product, not an official Google product. Gmail, Google
Calendar, Google Tasks, Google Drive and Google Docs are trademarks of Google
LLC.

### Development

```bash
npm ci
npm run build
npm run check
cd src-tauri && cargo test
npm run tauri build
```

The Google OAuth client for release builds is not stored in the repository. The
build reads it from the environment or from a file outside the repository
(`src-tauri/build.rs`). A project license has not been chosen yet; third-party
notices are in `THIRD_PARTY_NOTICES.md`. For security reports, see `SECURITY.md`.
