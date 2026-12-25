import { copyFileSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import type { Page } from "@playwright/test";
import { CORPUS, answerFileDialogs, expect, launchApp } from "./app";
import { ORIGINAL, test } from "./copy";

const cell = (page: Page, number: number) =>
  page.getByRole("option", { name: `Page ${number}`, exact: true });

/** Waits until every thumbnail on screen has loaded. */
async function waitForThumbnails(page: Page) {
  await page.waitForFunction(() => {
    const pictures = [...document.querySelectorAll<HTMLImageElement>("[data-page-cell] img")];
    return pictures.length > 0 && pictures.every((img) => img.complete && img.naturalWidth > 0);
  });
}

async function openGrid(page: Page) {
  await page.getByRole("tab", { name: "Organize" }).click();
  await waitForThumbnails(page);
}

/** Drags a page to the left or right edge of another. */
async function dragPage(page: Page, from: number, to: number, side: "left" | "right") {
  const start = await cell(page, from).boundingBox();
  const end = await cell(page, to).boundingBox();
  if (!start || !end) throw new Error("the pages aren't on screen");
  await page.mouse.move(start.x + start.width / 2, start.y + start.height / 2);
  await page.mouse.down();
  const x = side === "left" ? end.x + 10 : end.x + end.width - 10;
  await page.mouse.move(x, end.y + end.height / 2, { steps: 8 });
  await expect(page.locator("[data-drop-line]")).toBeVisible();
  await page.screenshot({ path: "test-results/organize-dragging.png" });
  await page.mouse.up();
}

/** The number in the text of a page: every page of the test file says which one it was. */
async function pageText(page: Page, number: number) {
  await cell(page, number).dblclick();
  const layer = page.locator(`[data-page="${number - 1}"]`);
  await expect(layer).toContainText(/\d/);
  return (await layer.textContent()) ?? "";
}

test("moves, turns and deletes pages, saves them and opens them again", async ({ copy }) => {
  const { page } = copy.app;
  const second = await (async () => {
    await openGrid(page);
    return pageText(page, 2);
  })();
  await openGrid(page);

  await cell(page, 2).click();
  await dragPage(page, 2, 4, "right");
  await expect(cell(page, 4)).toHaveAttribute("aria-selected", "true");
  await waitForThumbnails(page);
  await page.getByRole("button", { name: "Rotate", exact: true }).click();
  await expect(cell(page, 4)).toHaveAttribute("aria-selected", "true");
  await cell(page, 1).click();
  await page.keyboard.press("Delete");
  await expect(page.getByRole("img", { name: "Unsaved changes" })).toHaveCount(1);
  await waitForThumbnails(page);
  await cell(page, 3).click();
  await cell(page, 5).click({ modifiers: ["Control"] });
  await page.screenshot({ path: "test-results/organize.png" });
  await page.keyboard.press("Control+s");
  await expect(page.getByRole("img", { name: "Unsaved changes" })).toHaveCount(0);
  await copy.app.close();

  // Saving only added to the file.
  const saved = readFileSync(copy.file);
  expect(saved.subarray(0, ORIGINAL.length).equals(ORIGINAL)).toBe(true);
  const again = await launchApp([copy.file]);
  try {
    await openGrid(again.page);
    await expect(cell(again.page, 1)).toHaveAttribute("aria-setsize", "249");
    // Page 2 went after page 4, and page 1 is gone.
    expect(await pageText(again.page, 3)).toBe(second);
  } finally {
    await again.close();
  }
});

test("merges files from the home screen and opens the result", async ({ copy }) => {
  const { page } = copy.app;
  await page.keyboard.press("Control+w");
  await expect(page.getByRole("button", { name: /^Merge files/ })).toBeVisible();
  await page.screenshot({ path: "test-results/home.png" });
  await page.getByRole("button", { name: /^Merge files/ }).click();
  const scan = join(copy.folder, "scan.pdf");
  copyFileSync(join(CORPUS, "scanned-image-only.pdf"), scan);
  await answerFileDialogs(page, [copy.file, scan]);
  await page.getByRole("button", { name: "Add files…" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByRole("listitem")).toHaveCount(2);
  await expect(dialog.getByText(/pages in total/)).toBeVisible();
  await dialog.getByRole("button", { name: "Move scan.pdf up" }).click();
  await page.screenshot({ path: "test-results/merge.png" });
  const merged = join(copy.folder, "Merged.pdf");
  await answerFileDialogs(page, merged);
  await dialog.getByRole("button", { name: "Merge files" }).click();
  await expect(page.getByRole("tab", { name: /Merged\.pdf/ })).toBeVisible();
  await expect(page.getByText("2 files merged into Merged.pdf.")).toBeVisible();
  await page.screenshot({ path: "test-results/merged.png" });
});

test("splits, crops and compresses", async ({ copy }) => {
  const { page } = copy.app;
  await openGrid(page);

  await page.getByRole("button", { name: "Split" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("textbox").fill("100");
  await expect(dialog.getByText("3 new files")).toBeVisible();
  await page.screenshot({ path: "test-results/split.png" });
  await answerFileDialogs(page, copy.folder);
  await dialog.getByRole("button", { name: "Choose a folder…" }).click();
  await expect(page.getByText(/^3 files saved in/)).toBeVisible();
  expect(readdirSync(copy.folder).filter((name) => name.startsWith("report pages"))).toEqual([
    "report pages 1-100.pdf",
    "report pages 101-200.pdf",
    "report pages 201-250.pdf",
  ]);

  await page.getByRole("button", { name: "Crop pages" }).click();
  const area = dialog.locator("[data-crop-handle=se]");
  await expect(area).toBeVisible();
  const box = await area.boundingBox();
  if (!box) throw new Error("the crop area isn't laid out");
  await page.mouse.move(box.x + 6, box.y + 6);
  await page.mouse.down();
  await page.mouse.move(box.x - 61, box.y - 83, { steps: 5 });
  await page.mouse.up();
  await expect(dialog.getByLabel("Right (mm)")).not.toHaveValue("0");
  await page.waitForFunction(() => {
    const picture = document.querySelector<HTMLImageElement>('[role="dialog"] img');
    return picture !== null && picture.complete && picture.naturalWidth > 0;
  });
  await page.screenshot({ path: "test-results/crop.png" });
  await dialog.getByRole("button", { name: "Crop pages" }).click();
  await expect(dialog).toHaveCount(0);
  await waitForThumbnails(page);
  await page.screenshot({ path: "test-results/cropped.png" });

  await page.getByRole("button", { name: "Compress" }).click();
  await page.screenshot({ path: "test-results/compress.png" });
  await dialog.getByRole("button", { name: "Compress" }).click();
  await expect(dialog.getByText(/% smaller$/)).toBeVisible({ timeout: 30_000 });
  await page.screenshot({ path: "test-results/compressed.png" });
  const small = join(copy.folder, "small.pdf");
  await answerFileDialogs(page, small);
  await dialog.getByRole("button", { name: "Save copy…" }).click();
  await expect(page.getByText("Compressed copy saved as small.pdf.")).toBeVisible();
  expect(statSync(small).size).toBeLessThan(ORIGINAL.length);
});

test("runs commands from the palette", async ({ copy }) => {
  const { page } = copy.app;
  await page.keyboard.press("Control+k");
  const field = page.getByRole("combobox", { name: "Search commands" });
  await expect(field).toBeFocused();
  await page.screenshot({ path: "test-results/palette.png" });
  await field.fill("insert blank");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog", { name: "Insert a blank page" })).toBeVisible();
  await page.screenshot({ path: "test-results/insert.png" });
  await page.getByRole("button", { name: "Insert page" }).click();
  await expect(cell(page, 1)).toHaveAttribute("aria-setsize", "251");

  await page.keyboard.press("Control+k");
  await field.fill("about");
  await page.keyboard.press("Enter");
  const about = page.getByRole("dialog", { name: "About Lumora PDF" });
  await expect(about.getByText(/^Version \d/)).toBeVisible();
  await page.screenshot({ path: "test-results/about.png" });
  await about.getByRole("button", { name: "Licenses" }).click();
  // The texts are part of the app, not fetched from anywhere.
  await expect(page.locator("pre")).toContainText("pdfium-render");
  await page.screenshot({ path: "test-results/licenses.png" });
});
