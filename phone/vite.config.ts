import { defineConfig } from "vite";

// The phone page: plain TypeScript + CSS, built into phone/dist and embedded
// into the Rust receiver (crates/sendme-core, `PhoneAssets`).
export default defineConfig({
  root: __dirname,
  publicDir: "public",
  base: "/",
  build: {
    outDir: "dist",
    emptyOutDir: true,
    target: ["es2020", "safari15"],
    assetsInlineLimit: 0,
  },
});
