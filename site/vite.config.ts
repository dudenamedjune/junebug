import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";
import { junebugSsg } from "./vite-plugin-junebug-ssg.ts";

export default defineConfig({
  plugins: [react(), junebugSsg()],
  build: {
    assetsInlineLimit: 0,
    modulePreload: false,
    reportCompressedSize: true,
  },
});