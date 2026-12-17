import { defineConfig } from "vite";
import preact from "@preact/preset-vite";

export default defineConfig({
  plugins: [preact()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    // Tarayıcıda geliştirme: hesap komutları gr-api devserver'a gider
    proxy: { "/api": "http://127.0.0.1:1421" },
  },
  build: { target: "es2021", outDir: "dist", assetsInlineLimit: 0 },
});
