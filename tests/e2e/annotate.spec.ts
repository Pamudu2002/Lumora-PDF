import { readFileSync, readdirSync } from "node:fs";
import type { Page } from "@playwright/test";
import { expect, waitForTiles } from "./app";
import { ORIGINAL, test } from "./copy";

const unsaved = (page: Page) => page.getByRole("img", { name: "Unsaved changes" });

/** Drags over a line of page 1. */
async function dragOver(page: Page, text: string) {
  const line = page.locator('[data-text-layer="0"] span', { hasText: text }).first();
  await expect(line).toBeVisible();
  const box = await line.boundingBox();
  if (!box) throw new Error("text layer not laid out");
  await page.mouse.move(box.x + 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width - 2, box.y + box.height / 2, { steps: 8 });
  await page.mouse.up();
}

test("highlights text, undoes and redoes it, and saves it into the file", async ({ copy }) => {
  const { page } = copy.app;
  await waitForTiles(page);
  await page.getByRole("tab", { name: "Annotate" }).click();
  await page.getByRole("button", { name: "Highlight", exact: true }).click();
  await dragOver(page, "Page 1 of 250");

  const mark = page.getByRole("button", { name: "Highlight on page 1" });
  await expect(mark).toHaveCount(1);
  await expect(unsaved(page)).toBeVisible();
  await waitForTiles(page);
  await page.screenshot({ path: "test-results/annotate-highlight.png" });

  await page.keyboard.press("Control+z");
  await expect(mark).toHaveCount(0);
  await expect(unsaved(page)).toHaveCount(0);
  await page.keyboard.press("Control+y");
  await expect(mark).toHaveCount(1);
  expect(readFileSync(copy.file).equals(ORIGINAL)).toBe(true);

  await page.keyboard.press("Control+s");
  await expect(unsaved(page)).toHaveCount(0);
  const saved = readFileSync(copy.file);
  // An incremental save: the original bytes stay, and the highlight comes after them.
  expect(saved.subarray(0, ORIGINAL.length).equals(ORIGINAL)).toBe(true);
  expect(saved.subarray(ORIGINAL.length).toString("latin1")).toContain("/Highlight");
  expect(readdirSync(copy.folder)).toEqual(["report.pdf"]);
});

test("picks a mark with the mouse, changes its color and deletes it", async ({ copy }) => {
  const { page } = copy.app;
  await waitForTiles(page);
  await page.keyboard.press("u");
  await dragOver(page, "Line 1:");
  const mark = page.getByRole("button", { name: "Underline on page 1" });
  await expect(mark).toHaveCount(1);

  await page.keyboard.press("v");
  const area = await mark.locator("[data-annotation-area]").boundingBox();
  if (!area) throw new Error("the mark has no area");
  await page.mouse.click(area.x + area.width / 2, area.y + area.height / 2);
  await expect(mark).toHaveAttribute("aria-pressed", "true");
  await page.getByRole("radio", { name: "Blue" }).click();
  await expect(page.getByRole("radio", { name: "Blue", checked: true })).toBeVisible();
  await waitForTiles(page);
  await page.screenshot({ path: "test-results/annotate-selected.png" });

  await page.keyboard.press("Delete");
  await expect(mark).toHaveCount(0);
});

test("asks before quitting with unsaved changes", async ({ copy }) => {
  test.skip(process.platform !== "win32", "closing the window from outside needs Windows");
  const { page } = copy.app;
  await waitForTiles(page);
  await page.keyboard.press("h");
  await dragOver(page, "Page 1 of 250");
  await expect(unsaved(page)).toBeVisible();

  copy.app.requestClose();
  const dialog = page.getByRole("alertdialog", { name: "Quit Lumora without saving?" });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toHaveCount(0);
  expect(copy.app.hasExited()).toBe(false);

  copy.app.requestClose();
  await dialog.getByRole("button", { name: "Save and quit" }).click();
  await expect.poll(() => copy.app.hasExited()).toBe(true);
  expect(readFileSync(copy.file).subarray(ORIGINAL.length).toString("latin1")).toContain(
    "/Highlight",
  );
});
