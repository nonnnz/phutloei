import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

const windows = ["overlay", "menu", "panel", "settings"];

export default defineConfig({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  build: {
    target: "safari16",
    rollupOptions: { input: Object.fromEntries(windows.map((w) => [w, `${w}.html`])) },
  },
  test: { environment: "jsdom", globals: true },
});
