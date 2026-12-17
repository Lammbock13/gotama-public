# Sicherheitsrichtlinie

## Status

Gotama wird als Desktop-Anwendung für Linux, Windows und macOS entwickelt. Eine
veröffentlichte Version mit langfristiger Unterstützung gibt es noch nicht.

## Unterstützte Versionen

| Version | Unterstützt |
|---|---|
| 0.1.x (Entwicklung) | Ja, nur während der Entwicklung |
| Frühere Versionen | Nein |

Die Tabelle wird mit der ersten veröffentlichten Version aktualisiert.

## Sicherheitslücke melden

Bitte öffne für eine Sicherheitslücke **kein öffentliches Issue**.

Meldungen gehen per E-Mail an **mcww13@gmail.com**. Bitte den Betreff mit
`Sicherheit` beginnen und die Meldung nicht öffentlich posten.

Wir bestätigen den Eingang innerhalb von fünf Werktagen und nennen danach
einen Zeitplan für die Behebung.

Zugangsdaten, Tokens und Mail-Inhalte gehören nicht in die Meldung.

## Was eine Meldung enthalten sollte

- Betroffene Version und Plattform.
- Kurze Beschreibung der Lücke und ihrer Auswirkung.
- Schritte zum Nachvollziehen.
- Ob Nutzerdaten, Tokens oder Konten betroffen sein könnten.
- Ob die Meldung öffentlich gemacht werden soll.

Keine echten Zugangsdaten, Tokens oder Mail-Inhalte mitsenden. Beispieldaten
genügen.

## Geltungsbereich

Im Geltungsbereich:

- Die Desktop-Anwendung und ihre native Schicht.
- Die OAuth-Verarbeitung.
- Die lokale Speicherung von Tokens und Konfiguration.
- Die Darstellung von Mail- und Dokumentinhalten.

Nicht im Geltungsbereich:

- Google-Dienste selbst.
- Das Betriebssystem und der Systembrowser.
- Fremde Bibliotheken ohne Bezug zur Anwendung. Bitte dort melden.

## Ablauf

Geplant:

1. Eingang bestätigen.
2. Auswirkung prüfen.
3. Behebung vorbereiten und testen.
4. Hinweis veröffentlichen, wenn Nutzer betroffen sind.

Feste Fristen werden nicht zugesagt.

## Verantwortungsvolle Offenlegung

Bitte gib Zeit für eine Behebung, bevor du Einzelheiten veröffentlichst. Im
Gegenzug wird die Meldung ernst genommen und der Beitrag genannt, wenn der
Melder das möchte. Eine förmliche Safe-Harbour-Erklärung gibt es noch nicht.
