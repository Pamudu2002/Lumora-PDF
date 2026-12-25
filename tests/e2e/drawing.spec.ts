import { copyFileSync, existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { Page } from "@playwright/test";
import { answerFileDialogs, expect, launchApp, waitForTiles } from "./app";
import { ORIGINAL, test } from "./copy";

/** Smallest real picture that is easy to spot: 2 × 2 pixels, PNG. */
const PICTURE = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAE0lEQVR4nGO4qasg2mDLAMRAFgAcwAPx+I78IQAAAABJRU5ErkJggg==",
  "base64",
);

const unsaved = (page: Page) => page.getByRole("img", { name: "Unsaved changes" });
const made = (page: Page, name: string) =>
  page.getByRole("button", { name: new RegExp(`^${name} on page 1`) });

/** Points of page 1 given as parts of its width and height. */
async function onPage(page: Page, ...spots: [number, number][]) {
  const box = await page.locator('[data-page="0"]').boundingBox();
  if (!box) throw new Error("page 1 isn't laid out");
  return spots.map(([x, y]) => ({ x: box.x + box.width * x, y: box.y + box.width * y }));
}

async function drag(page: Page, ...spots: [number, number][]) {
  const points = await onPage(page, ...spots);
  for (const [i, { x, y }] of points.entries()) {
    await page.mouse.move(x, y, { steps: i === 0 ? 1 : 6 });
    if (i === 0) await page.mouse.down();
  }
  await page.mouse.up();
}

async function click(page: Page, ...spots: [number, number][]) {
  for (const { x, y } of await onPage(page, ...spots)) await page.mouse.click(x, y);
}

/** What the file holds after the original bytes. */
const added = (file: string) => {
  const bytes = readFileSync(file);
  expect(bytes.subarray(0, ORIGINAL.length).equals(ORIGINAL)).toBe(true);
  return bytes.subarray(ORIGINAL.length).toString("latin1");
};

test("draws every kind of annotation, saves them and opens them again", async ({ copy }) => {
  const { page } = copy.app;
  await waitForTiles(page);
  await page.getByRole("tab", { name: "Annotate" }).click();

  await page.keyboard.press("r");
  await drag(page, [0.1, 0.35], [0.3, 0.45]);
  await expect(made(page, "Rectangle")).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("o");
  await drag(page, [0.35, 0.35], [0.55, 0.45]);
  await expect(made(page, "Ellipse")).toHaveCount(1);
  await page.keyboard.press("l");
  await drag(page, [0.6, 0.35], [0.8, 0.45]);
  await expect(made(page, "Line")).toHaveCount(1);
  await page.keyboard.press("a");
  await drag(page, [0.6, 0.45], [0.8, 0.35]);
  await expect(made(page, "Arrow")).toHaveCount(1);
  await page.keyboard.press("y");
  await click(page, [0.1, 0.5], [0.25, 0.5], [0.2, 0.58], [0.1, 0.5]);
  await expect(made(page, "Polygon")).toHaveCount(1);
  await page.keyboard.press("m");
  await click(page, [0.35, 0.5], [0.45, 0.58], [0.55, 0.5]);
  await page.keyboard.press("Enter");
  await expect(made(page, "Connected lines")).toHaveCount(1);
  await page.keyboard.press("p");
  await drag(page, [0.6, 0.5], [0.65, 0.58], [0.7, 0.5], [0.75, 0.58]);
  await expect(made(page, "Drawing")).toHaveCount(1);
  await page.keyboard.press("n");
  await click(page, [0.85, 0.4]);
  await page.keyboard.type("Check this figure");
  await page.getByRole("button", { name: "Done" }).click();
  await expect(made(page, "Note")).toHaveCount(1);
  await page.keyboard.press("t");
  await drag(page, [0.1, 0.65], [0.4, 0.7]);
  await page.keyboard.type("Typed on the page");
  await page.keyboard.press("Escape");
  await expect(made(page, "Text")).toHaveCount(1);
  await page.keyboard.press("s");
  await click(page, [0.6, 0.68]);
  await expect(made(page, "Stamp")).toHaveCount(1);

  await page.getByRole("tab", { name: "Comments" }).click();
  await expect(page.locator("[data-comment]")).toHaveCount(10);
  await waitForTiles(page);
  await page.screenshot({ path: "test-results/draw-all.png" });

  await page.keyboard.press("Control+s");
  await expect(unsaved(page)).toHaveCount(0);
  const text = added(copy.file);
  for (const subtype of [
    "Square",
    "Circle",
    "Line",
    "Polygon",
    "PolyLine",
    "Ink",
    "Text",
    "FreeText",
    "Stamp",
  ]) {
    expect(text).toMatch(new RegExp(`/Subtype\\s*/${subtype}\\b`));
  }

  // For the checks in other programs (docs/qa/annotations.md).
  copyFileSync(copy.file, "test-results/every-annotation.pdf");

  await page.keyboard.press("Control+w");
  await page
    .getByRole("button", { name: /^report\.pdf/ })
    .first()
    .click();
  await expect(page.locator("[data-comment]")).toHaveCount(10);
});

test("moves, resizes and restyles with the mouse, and undoes each step", async ({ copy }) => {
  const { page } = copy.app;
  await waitForTiles(page);
  await page.getByRole("tab", { name: "Annotate" }).click();
  await page.keyboard.press("r");
  await drag(page, [0.2, 0.4], [0.4, 0.5]);
  const shape = made(page, "Rectangle");
  await expect(shape).toHaveCount(1);
  const area = () => shape.locator("rect").first().boundingBox();
  const before = await area();
  // On the outline, away from the handles.
  await drag(page, [0.25, 0.4], [0.35, 0.55]);
  await expect.poll(async () => (await area())?.y).toBeGreaterThan((before?.y ?? 0) + 30);
  const moved = await area();
  expect(Math.abs((moved?.height ?? 0) - (before?.height ?? 0))).toBeLessThan(2);
  await waitForTiles(page);
  await page.screenshot({ path: "test-results/draw-moved.png" });

  const corner = page.locator("rect[data-annotation-ui]").nth(4);
  const at = await corner.boundingBox();
  if (!at) throw new Error("no handle");
  await page.mouse.move(at.x + 4, at.y + 4);
  await page.mouse.down();
  await page.mouse.move(at.x + 64, at.y + 44, { steps: 5 });
  await page.mouse.up();
  await expect.poll(async () => (await area())?.width).toBeGreaterThan((moved?.width ?? 0) + 40);

  await page.getByRole("radio", { name: "Orange" }).click();
  await expect(page.getByRole("radio", { name: "Orange", checked: true })).toBeVisible();
  await waitForTiles(page);
  await page.screenshot({ path: "test-results/draw-selected.png" });

  for (let i = 0; i < 4; i += 1) await page.keyboard.press("Control+z");
  await expect(shape).toHaveCount(0);
  await expect(unsaved(page)).toHaveCount(0);
});

test("draws where the pointer is when the view is rotated", async ({ copy }) => {
  const { page } = copy.app;
  await waitForTiles(page);
  await page.keyboard.press("Control+Shift+Equal");
  await page.getByRole("tab", { name: "Annotate" }).click();
  await page.keyboard.press("r");
  const [from, to] = await onPage(page, [0.3, 0.2], [0.5, 0.3]);
  if (!from || !to) throw new Error("no points");
  await drag(page, [0.3, 0.2], [0.5, 0.3]);
  const box = await made(page, "Rectangle").locator("rect").first().boundingBox();
  // The outline's clickable band is wider than the shape.
  expect(Math.abs((box?.x ?? 0) - from.x)).toBeLessThan(8);
  expect(Math.abs((box?.y ?? 0) - from.y)).toBeLessThan(8);
  expect(Math.abs((box?.width ?? 0) - (to.x - from.x))).toBeLessThan(14);
  await waitForTiles(page);
  await page.screenshot({ path: "test-results/draw-rotated.png" });
});

test("answers a comment, exports comments and saves as a new file", async ({ copy }) => {
  const { page } = copy.app;
  await waitForTiles(page);
  await page.getByRole("tab", { name: "Annotate" }).click();
  await page.keyboard.press("n");
  await click(page, [0.5, 0.4]);
  await page.keyboard.type("Is this right?");
  await page.keyboard.press("Escape");
  await page.getByRole("tab", { name: "Comments" }).click();
  const card = page.locator("[data-comment]");
  await card.getByRole("button", { name: "Reply" }).click();
  await page.keyboard.type("Yes, it is");
  await page.keyboard.press("Control+Enter");
  await expect(card.getByText("Yes, it is")).toBeVisible();
  await card.getByRole("button", { name: "Resolve" }).click();
  await expect(card.getByText("Resolved")).toBeVisible();
  await page.screenshot({ path: "test-results/comments.png" });

  const list = join(copy.folder, "comments.md");
  await answerFileDialogs(page, list);
  await page.getByRole("button", { name: "Export and import" }).click();
  await page.getByRole("menuitem", { name: "Export as Markdown" }).click();
  await expect.poll(() => existsSync(list)).toBe(true);
  await expect(page.getByText("Comments exported.")).toBeVisible();
  expect(readFileSync(list, "utf8")).toContain("Is this right?");

  const picture = join(copy.folder, "logo.png");
  writeFileSync(picture, PICTURE);
  await answerFileDialogs(page, picture);
  await page.getByRole("button", { name: "Stamp", exact: true }).click();
  await page.getByRole("menuitem", { name: "Choose a picture…" }).click();
  await expect(page.getByText("Click where the stamp goes")).toBeVisible();
  await click(page, [0.5, 0.7]);
  await expect(made(page, "Stamp")).toHaveCount(1);
  await waitForTiles(page);
  await page.screenshot({ path: "test-results/picture-stamp.png" });

  const target = join(copy.folder, "second.pdf");
  await answerFileDialogs(page, target);
  await page.keyboard.press("Control+Shift+S");
  await expect(page.getByRole("tab", { name: "second.pdf" })).toBeVisible();
  await expect(unsaved(page)).toHaveCount(0);
  expect(readFileSync(copy.file).equals(ORIGINAL)).toBe(true);
  expect(added(target)).toContain("/Stamp");
});

test("brings back unsaved changes after a crash", async ({ copy }) => {
  const { page } = copy.app;
  await waitForTiles(page);
  await page.getByRole("tab", { name: "Annotate" }).click();
  await page.keyboard.press("n");
  await click(page, [0.5, 0.4]);
  await page.keyboard.type("Written before the crash");
  await page.keyboard.press("Escape");
  await expect(made(page, "Note")).toHaveCount(1);
  // The journal is written every second in this test.
  await page.waitForTimeout(2500);
  // Ends the process without letting it clean up.
  await copy.app.close();
  expect(readFileSync(copy.file).equals(ORIGINAL)).toBe(true);

  const again = await launchApp();
  try {
    const dialog = again.page.getByRole("dialog", { name: "Recover unsaved changes?" });
    await expect(dialog).toBeVisible();
    await again.page.screenshot({ path: "test-results/recovery.png" });
    await dialog.getByRole("button", { name: "Recover report.pdf" }).click();
    await expect(unsaved(again.page)).toBeVisible();
    await expect(
      again.page.getByRole("button", { name: "Note on page 1: Written before the crash" }),
    ).toHaveCount(1);
    await again.page.keyboard.press("Control+s");
    await expect(unsaved(again.page)).toHaveCount(0);
    expect(added(copy.file)).toContain("/Text");
  } finally {
    await again.close();
  }

  const third = await launchApp();
  try {
    await third.page.waitForTimeout(1000);
    await expect(third.page.getByRole("dialog")).toHaveCount(0);
  } finally {
    await third.close();
  }
});
