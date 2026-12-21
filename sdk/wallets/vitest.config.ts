import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";

export default defineConfig({
  resolve: {
    alias: {
      "@stellar/freighter-api": fileURLToPath(
        new URL("./__tests__/stubs/freighter-api.ts", import.meta.url)
      ),
    },
  },
  test: {
    environment: "jsdom",
    include: ["__tests__/**/*.spec.ts"],
  },
});
