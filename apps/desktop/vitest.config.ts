import { mergeConfig, defineConfig } from "vitest/config";
import viteConfig from "./vite.config";

export default mergeConfig(
  viteConfig,
  defineConfig({
    test: {
      environment: "jsdom",
      include: ["src/**/*.test.{ts,tsx}"],
      restoreMocks: true,
      setupFiles: ["src/test/setup.ts"],
      // Several tests render the whole app in jsdom; on a busy machine or CI runner they can
      // take longer than the 5 s default without anything being wrong.
      testTimeout: 20_000,
    },
  }),
);
