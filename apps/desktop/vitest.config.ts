import { mergeConfig, defineConfig } from "vitest/config";
import viteConfig from "./vite.config";

export default mergeConfig(
  viteConfig,
  defineConfig({
    test: {
      environment: "jsdom",
      // Starts jsdom once per worker instead of once per file; files are still isolated.
      pool: "vmThreads",
      include: ["src/**/*.test.{ts,tsx}"],
      restoreMocks: true,
      // CSS files are blank in tests, except the tokens that markColors.test.ts compares with.
      css: { include: [/styles\/tokens\.css/] },
      setupFiles: ["src/test/setup.ts"],
      // Several tests render the whole app in jsdom; on a busy machine or CI runner they can
      // take longer than the 5 s default without anything being wrong.
      testTimeout: 20_000,
    },
  }),
);
