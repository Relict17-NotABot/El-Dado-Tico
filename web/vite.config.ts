import { defineConfig } from "vitest/config";

// `base: "./"` deja rutas relativas: funciona en GitHub Pages bajo /<repo>/.
export default defineConfig({
  base: "./",
  define: { global: "globalThis" },
  build: { target: "es2022" },
  test: { environment: "node" },
});
