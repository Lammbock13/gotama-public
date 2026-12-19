# Hinweise zu Drittanbieter-Software

Stand: 0.1.10.

Dieses Projekt nutzt fremde Software. Diese Datei nennt den aktuellen Stand. Sie
ersetzt keine vollständigen Lizenztexte.

## Laufzeit und Entwicklung

| Komponente | Verwendung | Lizenz |
|---|---|---|
| Tauri 2 | Desktop-Rahmen | MIT oder Apache-2.0 |
| tauri-plugin-opener | Öffnen der Google-Anmeldung im Systembrowser | MIT oder Apache-2.0 |
| reqwest | HTTPS-Aufrufe an Google (Token, Tasks) | MIT oder Apache-2.0 |
| keyring | Zugriff auf den Systemschlüsselspeicher | MIT oder Apache-2.0 |
| dbus-secret-service | Linux-Anbindung an den Secret Service (über keyring) | MIT |
| url | Prüfung und Aufbau von Adressen | MIT oder Apache-2.0 |
| sha2 | SHA-256 für PKCE S256 | MIT oder Apache-2.0 |
| base64 | base64url für Verifier, Challenge und State | MIT oder Apache-2.0 |
| getrandom | kryptografisch sichere Zufallswerte | MIT oder Apache-2.0 |
| tokio | Laufzeit und Sperren in der nativen Schicht | MIT |
| rusqlite, libsqlite3-sys | Lokaler Cache in SQLite, SQLite eingebettet | MIT; SQLite: Public Domain |
| futures | Begrenzt parallele Abrufe und Streams | MIT oder Apache-2.0 |
| aes-gcm | Verschlüsselung des lokalen Caches (AES-256-GCM) | MIT oder Apache-2.0 |
| flate2 | Entpacken von Office-Dateien für die Vorschau | MIT oder Apache-2.0 |
| @tauri-apps/api | Schnittstelle zwischen Oberfläche und nativer Schicht | MIT oder Apache-2.0 |
| React 19 | Oberfläche | MIT |
| React DOM | Oberfläche | MIT |
| Vite | Entwicklungs- und Build-Werkzeug | MIT |
| TypeScript | Typprüfung und Übersetzung | Apache-2.0 |
| @vitejs/plugin-react | Vite-Erweiterung für React | MIT |
| serde, serde_json | Datenaustausch in der nativen Schicht | MIT oder Apache-2.0 |
| Rust-Standardbibliothek | Laufzeit der nativen Schicht | MIT oder Apache-2.0 |

Die Angaben stammen aus den Projektangaben der jeweiligen Quellen.

## Systembibliotheken unter Linux

Tauri nutzt die WebView des Systems. Unter Linux ist das WebKitGTK über GTK.
WebKitGTK steht unter LGPL-2.1 oder später. Die Bibliothek wird dynamisch vom
System geladen und nicht mitgeliefert. Sie unterliegt den Bedingungen der
Distribution.

Für HTTPS nutzt `reqwest` das TLS des Systems (OpenSSL 3, Apache-2.0), ebenfalls
dynamisch geladen. Unter Linux kommt zusätzlich `libdbus` (AFL-2.1/GPL) für den
Secret Service hinzu; auch diese Bibliothek liefert das System.

## Schriften, Icons und Bilder

- Es werden **keine** Schriftdateien mitgeliefert. Die Oberfläche nutzt die
  Systemschriften des Betriebssystems.
- Die Icons der Oberfläche sind eigene SVG-Zeichnungen für dieses Projekt.
- Es sind keine Schriftdateien, Icon-Pakete oder Assets aus fremden Projekten
  enthalten.
- Die Anwendung enthält in `src/assets/google/` die offiziellen Markenzeichen
  von Gmail, Google Kalender, Google Tasks, Google Drive und Google Docs
  (`gmail.svg`, `calendar.svg`, `tasks.svg`, `drive.svg`, `docs.svg`). Sie
  stehen unter den Markenrechten von Google LLC und kennzeichnen ausschließlich
  den jeweiligen Google-Dienst; sie sind nicht das Logo von Gotama. Quelle der
  Zeichen: Wikimedia Commons (Stand 15.12.2026). Gotama bleibt als
  eigenständiges Produkt und nicht offizielles Google-Produkt gekennzeichnet.

### Landing-Page (Entwurf)

Die Landing-Page unter `landing/` nutzt Markenlogos als beschreibende
Verweise:

| Datei | Rechteinhaber | Quelle |
|---|---|---|
| `gmail.svg`, `calendar.svg`, `tasks.svg`, `drive.svg`, `docs.svg`, `google.svg`, `google-wordmark.svg` | Google LLC | Wikimedia Commons |
| `cloudflare.svg` | Cloudflare, Inc. | Simple Icons |
| `facebook.svg`, `instagram.svg` | Meta Platforms, Inc. | Simple Icons |
| `mcww.png` | MCWW | `mcww.devs.surf` |

Diese Logos stehen unter den Markenrechten der jeweiligen Inhaber, nicht unter
der Projektlizenz. Die Google-Logos kennzeichnen ausschließlich die jeweiligen
Google-Dienste; Gotama ist kein offizielles Google-Produkt.

Wer später Schriftdateien, Icon-Pakete oder Bilder hinzufügt, muss vorher die
Lizenz prüfen und hier eintragen.

## Herkunft des Codes

Der Code dieses Repositories wurde neu erstellt und entstand aus eigenen
Vorarbeiten. Es wurden keine Dateien aus fremden Projekten kopiert. Frühere
Vorarbeiten dienten als Vorlage für Umfang und Bedienideen.

## Noch zu erzeugen

Eine vollständige Liste aller Abhängigkeiten mit Lizenztexten wird vor der
ersten vollständigen Verteilung erzeugt, zum Beispiel mit `cargo-about` für Rust
und `license-checker` für npm. Diese Datei wird dann ersetzt.

## Meldung von Lizenzproblemen

Wenn eine Angabe falsch ist oder eine Lizenz fehlt, bitte ein Issue im
Repository öffnen. Die Angabe wird geprüft und korrigiert.
