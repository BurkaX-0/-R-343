import { defineConfig } from "vite";
import { readFileSync } from "node:fs";
import preact from "@preact/preset-vite";

export default defineConfig({
  plugins: [preact()],
  define: { __APP_VERSION__: JSON.stringify(JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf8")).version) },
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    // examples/ klasörü app/ dışında
    fs: { allow: [".."] },
    // Tarayıcıda geliştirme: hesap komutları gr-api devserver'a gider
    proxy: { "/api": "http://127.0.0.1:1421" },
  },
  build: { target: "es2021", outDir: "dist", assetsInlineLimit: 0 },
});
