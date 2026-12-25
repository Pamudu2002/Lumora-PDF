import { copyFileSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { CORPUS, launchApp, resetAppData, test as base, type RunningApp } from "./app";

const SOURCE = join(CORPUS, "long-250-pages.pdf");
/** The bytes of the file each test starts with. */
export const ORIGINAL = readFileSync(SOURCE);

/** A running app with a copy of a corpus file, so saving never changes the corpus. */
export const test = base.extend<{ copy: { app: RunningApp; folder: string; file: string } }>({
  // eslint-disable-next-line no-empty-pattern -- Playwright needs the destructuring
  copy: async ({}, use) => {
    resetAppData();
    const folder = mkdtempSync(join(tmpdir(), "lumora-e2e-file-"));
    const file = join(folder, "report.pdf");
    copyFileSync(SOURCE, file);
    const app = await launchApp([file], { LUMORA_RECOVERY_SECONDS: "1" });
    await use({ app, folder, file });
    await app.close();
    rmSync(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 });
  },
});
