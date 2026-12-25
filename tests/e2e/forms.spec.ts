import { copyFileSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { Page } from "@playwright/test";
import { CORPUS, answerFileDialogs, expect, launchApp, resetAppData, waitForTiles } from "./app";
import { test } from "./copy";

const unsaved = (page: Page) => page.getByRole("img", { name: "Unsaved changes" });
const field = (page: Page, name: string) => page.getByRole("textbox", { name, exact: true });

/** Saves the document, and keeps the file for the checks by hand in docs/qa/forms.md. */
async function saveAs(page: Page, file: string, kept: string) {
  await page.keyboard.press("Control+s");
  await expect(unsaved(page)).toHaveCount(0);
  copyFileSync(file, join("test-results", kept));
}

/** Waits until the values just typed are part of the page itself. */
async function settled(page: Page) {
  await page.waitForTimeout(500);
  await waitForTiles(page);
}

test.describe("an application form", () => {
  test.use({ source: "application-form.pdf" });

  test("is filled in with the keyboard, saved and opened again", async ({ copy }) => {
    const { page } = copy.app;
    const original = readFileSync(copy.file);
    await waitForTiles(page);
    await expect(page.getByText("This file has form fields.")).toBeVisible();
    await page.getByRole("tab", { name: "Forms" }).click();
    await page.screenshot({ path: "test-results/forms.png" });

    await page.locator("[data-document-view]").focus();
    await page.keyboard.press("Tab");
    await expect(field(page, "First name")).toBeFocused();
    await page.keyboard.type("Jordan");
    await page.keyboard.press("Tab");
    await page.keyboard.type("Silva");
    await page.keyboard.press("Tab");
    await page.keyboard.type("not a date");
    await page.keyboard.press("Tab");
    await expect(page.getByRole("alert").getByText("Enter a date like dd/mm/yyyy.")).toBeVisible();
    await page.screenshot({ path: "test-results/forms-invalid.png" });
    await field(page, "Date of birth").fill("4.3.1998");
    await page.keyboard.press("Tab");
    await expect(field(page, "Date of birth")).toHaveValue("04/03/1998");
    await page.keyboard.type("1234567890");
    await page.screenshot({ path: "test-results/forms-typing.png" });
    await page.keyboard.press("Tab");
    await page.keyboard.type("0771234567");
    await page.keyboard.press("Tab");
    await page.keyboard.type("12 Lake Road\nApt 4");
    await page.getByRole("radio", { name: "Kind of permit: Business" }).click();
    await page.getByRole("checkbox", { name: "I have a disabled badge" }).click();
    const days = page.getByRole("listbox", { name: "Days needed" });
    await days.selectOption(["Monday", "Friday"]);
    await expect(page.getByRole("radio", { name: "Kind of permit: Business" })).toBeChecked();
    await expect(page.getByRole("checkbox", { name: "I have a disabled badge" })).toBeChecked();
    await settled(page);
    await page.screenshot({ path: "test-results/forms-filled.png" });
    await days.focus();
    await page.screenshot({ path: "test-results/forms-list.png" });

    // Undo takes back the last field, and redo fills it in again.
    await page.getByRole("button", { name: "Undo" }).click();
    await expect(days).toHaveValues([]);
    await page.getByRole("button", { name: "Redo" }).click();
    await expect(days).toHaveValues(["Monday", "Friday"]);

    await saveAs(page, copy.file, "filled-application.pdf");
    await copy.app.close();
    // Saving only added to the file.
    const saved = readFileSync(copy.file);
    expect(saved.subarray(0, original.length).equals(original)).toBe(true);
    const again = await launchApp([copy.file]);
    try {
      await expect(field(again.page, "First name")).toHaveValue("Jordan");
      await expect(field(again.page, "Address")).toHaveValue("12 Lake Road\nApt 4");
      await expect(
        again.page.getByRole("radio", { name: "Kind of permit: Business" }),
      ).toBeChecked();
    } finally {
      await again.close();
    }
  });

  test("is filled in from a table, once for each line", async ({ copy }) => {
    const { page } = copy.app;
    await page.getByRole("tab", { name: "Forms" }).click();
    const table = join(copy.folder, "people.csv");
    writeFileSync(table, "applicant.first,applicant.last,shoe size\nAda,Perera,38\nBen,Silva,44\n");
    await page.getByRole("button", { name: "Form data" }).click();
    await page.getByRole("menuitem", { name: "Fill copies from a table…" }).click();
    const dialog = page.getByRole("dialog");
    await answerFileDialogs(page, table);
    await dialog.getByRole("button", { name: "Choose a table…" }).click();
    await expect(dialog.getByText("2 copies")).toBeVisible();
    await dialog.getByLabel("Name of each file").selectOption("applicant.first");
    await page.screenshot({ path: "test-results/forms-copies.png" });
    await answerFileDialogs(page, copy.folder);
    await dialog.getByRole("button", { name: "Choose a folder…" }).click();
    await expect(page.getByText(/^2 filled copies saved in/)).toBeVisible();
    expect(readdirSync(copy.folder).sort()).toEqual([
      "Ada.pdf",
      "Ben.pdf",
      "people.csv",
      "report.pdf",
    ]);
    // The document itself is as it was.
    await expect(unsaved(page)).toHaveCount(0);
  });
});

test.describe("an invoice", () => {
  test.use({ source: "invoice-form.pdf" });

  test("works out its totals, and exports and imports its values", async ({ copy }) => {
    const { page } = copy.app;
    await waitForTiles(page);
    await page.getByRole("tab", { name: "Forms" }).click();
    await field(page, "item1").fill("Tea");
    await field(page, "quantity1").fill("3");
    await field(page, "price1").fill("1200.5");
    await field(page, "item2").fill("Delivery");
    await field(page, "quantity2").fill("1");
    await field(page, "price2").fill("350");
    await page.keyboard.press("Enter");
    await settled(page);
    await page.screenshot({ path: "test-results/invoice.png" });

    const data = join(copy.folder, "invoice.json");
    await answerFileDialogs(page, data);
    await page.getByRole("button", { name: "Form data" }).click();
    await page.getByRole("menuitem", { name: "Export as JSON…" }).click();
    await expect(page.getByText("Form data saved as invoice.json.")).toBeVisible();
    const values = JSON.parse(readFileSync(data, "utf8")) as Record<string, unknown>;
    expect(values.price1).toBe("1200.5");
    expect(Number(values.amount1)).toBe(3601.5);

    await page.getByRole("button", { name: "More", exact: true }).click();
    await page.getByRole("menuitem", { name: "Clear all fields" }).click();
    await expect(field(page, "item1")).toHaveValue("");
    await page.getByRole("button", { name: "Form data" }).click();
    await page.getByRole("menuitem", { name: "Import data…" }).click();
    await expect(field(page, "item1")).toHaveValue("Tea");
    await saveAs(page, copy.file, "filled-invoice.pdf");
    await page.getByRole("button", { name: "More", exact: true }).click();
    await page.getByRole("menuitem", { name: "Flatten form" }).click();
    await expect(field(page, "item1")).toHaveCount(0);
    await settled(page);
    await page.screenshot({ path: "test-results/invoice-flat.png" });
  });
});

test.describe("a form without fields", () => {
  test.use({ source: "flat-form.pdf" });

  test("gets fields where Lumora finds places for them, which can be changed", async ({ copy }) => {
    const { page } = copy.app;
    await waitForTiles(page);
    await page.getByRole("tab", { name: "Forms" }).click();
    await page.getByRole("button", { name: "Find fields" }).click();
    await expect(page.getByText(/^\d+ fields added\./)).toBeVisible();
    await settled(page);
    await page.screenshot({ path: "test-results/forms-found.png" });
    await page.getByRole("button", { name: "Dismiss" }).click();

    const fields = page.locator("[data-design-field]");
    const count = await fields.count();
    expect(count).toBeGreaterThan(3);
    await page.getByRole("button", { name: "Add a text field" }).click();
    const surface = await page.locator("[data-draw-surface]").first().boundingBox();
    if (!surface) throw new Error("the page isn't laid out");
    const x = surface.x + surface.width / 2 - 150;
    await page.mouse.move(x, 600);
    await page.mouse.down();
    await page.mouse.move(x + 200, 640, { steps: 5 });
    await page.mouse.up();
    await expect(fields).toHaveCount(count + 1);
    const added = page.getByRole("button", { name: /^Text field Text on page 1/, pressed: true });
    await expect(added).toBeVisible();
    await page.getByLabel("Name", { exact: true }).fill("Notes");
    await page.keyboard.press("Enter");
    const notes = page.getByRole("button", { name: "Text field Notes on page 1" });
    await expect(notes).toBeVisible();
    await page.getByLabel("Required").check();

    const before = await notes.boundingBox();
    if (!before) throw new Error("the field isn't on screen");
    await page.mouse.move(before.x + 20, before.y + 20);
    await page.mouse.down();
    await page.mouse.move(before.x + 60, before.y + 50, { steps: 5 });
    await page.mouse.up();
    await settled(page);
    const after = await notes.boundingBox();
    expect(Math.round((after?.x ?? 0) - before.x)).toBe(40);
    await page.screenshot({ path: "test-results/forms-design.png" });

    await page.getByRole("button", { name: "Edit fields" }).click();
    await field(page, "Notes").fill("Ring twice");
    await saveAs(page, copy.file, "designed-form.pdf");
    await settled(page);
    await page.screenshot({ path: "test-results/forms-designed.png" });
  });
});

test("fields stay on their pages when a form is turned", async () => {
  resetAppData();
  const app = await launchApp([join(CORPUS, "application-form.pdf")]);
  try {
    await waitForTiles(app.page);
    await app.page.getByRole("button", { name: "Rotate view clockwise" }).click();
    await field(app.page, "First name").fill("Jordan");
    await settled(app.page);
    await app.page.screenshot({ path: "test-results/forms-turned.png" });
    await app.page.getByRole("tab", { name: "Forms" }).click();
    await app.page.emulateMedia({ colorScheme: "dark" });
    await settled(app.page);
    await app.page.screenshot({ path: "test-results/forms-dark.png" });
  } finally {
    await app.close();
  }
});
