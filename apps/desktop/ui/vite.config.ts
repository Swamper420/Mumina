import { resolve } from "node:path";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: "127.0.0.1",
  },
  build: {
    rollupOptions: {
      // Main window + the separate Draw & Guess window.
      input: {
        main: resolve(__dirname, "index.html"),
        draw: resolve(__dirname, "draw.html"),
      },
    },
  },
});
