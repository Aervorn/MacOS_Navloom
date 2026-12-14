import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Le front compilé va dans "web-dist/" ("dist/" est réservé aux DMG).
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  build: { outDir: "web-dist", emptyOutDir: true },
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/src-tauri/**", "**/crates/**", "**/swift/**"] } },
});
