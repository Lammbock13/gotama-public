# src

Frontend der Anwendung: React 19, TypeScript, Vite.

- `main.tsx` startet die Oberfläche.
- `App.tsx` schaltet zwischen den Bereichen um (Hash-Navigation).
- `components/` enthält App-Gerüst, Navigationsleiste, Panels und Zustände.
- `pages/` enthält die Ansichten: Suche, Gmail, Kalender, Tasks, Drive,
  Docs und Einstellungen, dazu den Assistenten für den ersten Start.
- `assets/google/` enthält die offiziellen Markenzeichen der Google-Dienste als
  SVG-Dateien. Sie kennzeichnen nur den jeweiligen Dienst.
- `styles/` enthält die eigenen Design-Tokens und das Layout.
- `lib/` enthält Navigation, Skalierung, Profile und den abgesicherten Zugriff
  auf die native Schicht.

Aufrufe an Google laufen ausschließlich über die native Schicht in
`src-tauri/`; die Oberfläche spricht nur mit den eigenen Befehlen.
