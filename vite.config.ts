import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Der Dev-Server läuft fest auf Port 1420, damit tauri.conf.json ihn erwartet.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
  },
  envPrefix: ["VITE_", "TAURI_"],
  build: {
    target: "es2022",
    sourcemap: false,
  },
});
