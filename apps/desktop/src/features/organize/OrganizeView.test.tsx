import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { dragThrough, settle } from "@/test/annotateScreen";
import { cell, openOrganizing, resetOrganizing, selectedPages } from "@/test/organizeScreen";
import { mockPagedDocument } from "@/test/pagesBackend";
import { useOrganizeStore } from "@/stores/organize";
import { cellBox, layoutGrid } from "./gridLayout";

/** Where a page is on screen: jsdom puts the grid at 0, 0 with a width of 1200. */
function spot(page: number, part = 0.5): [number, number] {
  const box = cellBox(layoutGrid(6, 1200, 146), page - 1);
  return [box.left + box.width * part, box.top + box.height / 2];
}
const click = (page: number, keys = {}) => {
  const at = { button: 0, pointerId: 1, ...keys };
  fireEvent.pointerDown(cell(page), at);
  fireEvent.pointerUp(cell(page), at);
};
const press = (key: string, keys = {}) =>
  fireEvent.keyDown(screen.getByRole("listbox", { name: "Pages" }), { key, ...keys });
const choose = (label: string, value: string) =>
  fireEvent.change(screen.getByRole("combobox", { name: label }), { target: { value } });
const button = (name: string) => screen.getByRole("button", { name });

beforeEach(resetOrganizing);

describe("selecting pages", () => {
  it("selects with clicks, Ctrl and Shift", async () => {
    mockPagedDocument();
    await openOrganizing();
    click(2);
    expect(selectedPages()).toEqual([2]);
    click(4, { shiftKey: true });
    expect(selectedPages()).toEqual([2, 3, 4]);
    click(3, { ctrlKey: true });
    expect(selectedPages()).toEqual([2, 4]);
    expect(screen.getByText("2 pages selected")).toBeTruthy();
    press("Escape");
    expect(selectedPages()).toEqual([]);
  });

  it("selects with the keyboard", async () => {
    mockPagedDocument();
    await openOrganizing();
    press("ArrowRight");
    expect(selectedPages()).toEqual([2]);
    press("ArrowRight", { shiftKey: true });
    expect(selectedPages()).toEqual([2, 3]);
    press("End", { ctrlKey: true });
    press(" ");
    expect(selectedPages()).toEqual([2, 3, 6]);
    press("a", { ctrlKey: true });
    expect(selectedPages()).toEqual([1, 2, 3, 4, 5, 6]);
  });

  it("selects with a rectangle drawn between pages", async () => {
    mockPagedDocument();
    await openOrganizing();
    const grid = screen.getByRole("listbox", { name: "Pages" });
    await dragThrough(grid, [[2, 2], [20, 20], spot(3)]);
    expect(selectedPages()).toEqual([1, 2, 3]);
  });
});

describe("changing pages", () => {
  it("moves the selected pages where they are dropped, and takes it back", async () => {
    const backend = mockPagedDocument();
    await openOrganizing();
    click(1);
    click(2, { ctrlKey: true });
    await dragThrough(cell(1), [spot(1), spot(3), spot(4, 0.9)]);
    expect(backend.lastArgs("edit_pages")).toEqual({
      docId: 1,
      edit: { type: "move", pages: [0, 1], before: 4 },
    });
    expect(backend.pages()).toEqual(["3", "4", "1", "2", "5", "6"]);
    expect(selectedPages()).toEqual([3, 4]);

    fireEvent.keyDown(window, { key: "z", ctrlKey: true });
    await settle();
    expect(backend.pages()).toEqual(["1", "2", "3", "4", "5", "6"]);
    // Other pages are at these places now.
    expect(selectedPages()).toEqual([]);
  });

  it("does nothing when pages are dropped where they were", async () => {
    const backend = mockPagedDocument();
    await openOrganizing();
    await dragThrough(cell(2), [spot(2), spot(2, 0.9)]);
    expect(backend.called("edit_pages")).toBe(0);
    expect(selectedPages()).toEqual([2]);
  });

  it("moves pages with Alt and the arrow keys", async () => {
    const backend = mockPagedDocument();
    await openOrganizing();
    click(2);
    press("ArrowRight", { altKey: true });
    await settle();
    expect(backend.pages().slice(0, 3)).toEqual(["1", "3", "2"]);
    press("ArrowLeft", { altKey: true });
    await settle();
    expect(backend.pages().slice(0, 3)).toEqual(["1", "2", "3"]);
  });

  it("rotates, duplicates and deletes the selected pages", async () => {
    const backend = mockPagedDocument();
    await openOrganizing();
    click(3);
    fireEvent.click(button("Rotate left"));
    await settle();
    expect(backend.lastArgs("edit_pages")?.edit).toEqual({
      type: "rotate",
      pages: [2],
      degrees: -90,
    });
    fireEvent.click(button("Duplicate"));
    await settle();
    expect(backend.pages()).toHaveLength(7);
    expect(selectedPages()).toEqual([4]);
    press("Delete");
    await settle();
    expect(backend.pages()).toEqual(["1", "2", "3", "4", "5", "6"]);
    expect(screen.getAllByRole("option")).toHaveLength(6);
  });

  it("keeps the last page and says why", async () => {
    const backend = mockPagedDocument(2);
    await openOrganizing();
    press("a", { ctrlKey: true });
    press("Delete");
    await settle();
    expect(backend.called("edit_pages")).toBe(0);
    expect(screen.getByText(/needs at least one page/)).toBeTruthy();
  });

  it("opens a page with a double-click", async () => {
    mockPagedDocument();
    await openOrganizing();
    fireEvent.doubleClick(cell(3));
    await waitFor(() => {
      expect(screen.queryByRole("listbox", { name: "Pages" })).toBeNull();
    });
  });
});

describe("dialogs", () => {
  it("inserts a blank page after the selected one", async () => {
    const backend = mockPagedDocument();
    await openOrganizing();
    click(2);
    act(() => {
      useOrganizeStore.getState().setInsertion({ kind: "blank" });
    });
    fireEvent.click(button("Insert page"));
    await settle();
    expect(backend.lastArgs("edit_pages")?.edit).toEqual({
      type: "insertBlank",
      before: 2,
      widthPt: 612,
      heightPt: 792,
    });
    expect(selectedPages()).toEqual([3]);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("inserts some pages of another PDF", async () => {
    const backend = mockPagedDocument();
    await openOrganizing();
    act(() => {
      useOrganizeStore.getState().setInsertion({ kind: "pdf", path: "C:\\files\\other.pdf" });
    });
    await settle();
    choose("Pages to insert", "some");
    const range = screen.getByRole("textbox");
    fireEvent.change(range, { target: { value: "9" } });
    expect(button("Insert page").hasAttribute("disabled")).toBe(true);
    fireEvent.change(range, { target: { value: "3, 1" } });
    fireEvent.click(button("Insert pages"));
    await settle();
    expect(backend.lastArgs("edit_pages")?.edit).toMatchObject({
      type: "insertPdf",
      before: 6,
      path: "C:\\files\\other.pdf",
      pages: [2, 0],
    });
  });

  it("splits by ranges into a folder", async () => {
    const backend = mockPagedDocument();
    backend.answer("plugin:dialog|open", "C:\\out");
    backend.answer("plan_split", []);
    backend.answer("split_document", ["C:\\out\\a.pdf", "C:\\out\\b.pdf"]);
    await openOrganizing();
    fireEvent.click(button("Split"));
    choose("Split", "ranges");
    fireEvent.change(screen.getByRole("textbox"), { target: { value: "1-2, 5" } });
    expect(screen.getByText("report pages 1-2.pdf")).toBeTruthy();
    fireEvent.click(button("Choose a folder…"));
    await settle();
    expect(backend.lastArgs("split_document")).toMatchObject({
      docId: 1,
      folder: "C:\\out",
      files: [
        { name: "report pages 1-2", pages: [0, 1] },
        { name: "report page 5", pages: [4] },
      ],
    });
    expect(screen.getByText("2 files saved in out.")).toBeTruthy();
  });

  it("crops all pages by the margins typed", async () => {
    const backend = mockPagedDocument();
    await openOrganizing();
    fireEvent.click(button("Crop pages"));
    const dialog = screen.getByRole("dialog");
    const crop = () =>
      [...dialog.querySelectorAll("button")].find((b) => b.type === "submit") as HTMLButtonElement;
    expect(crop().disabled).toBe(true);
    fireEvent.change(screen.getByLabelText("Left (mm)"), { target: { value: "25.4" } });
    fireEvent.click(crop());
    await settle();
    const edit = backend.lastArgs("edit_pages")?.edit;
    expect(edit).toMatchObject({ type: "crop", pages: [0, 1, 2, 3, 4, 5] });
    expect((edit as { margins: { left: number } }).margins.left).toBeCloseTo(72, 1);
    expect(selectedPages()).toEqual([]);
  });

  it("compresses, shows what it saves and saves a copy", async () => {
    const backend = mockPagedDocument();
    backend.answer("compress_document", {
      before: 4_000_000,
      after: 1_000_000,
      pictures: 2,
      fonts: 1,
      signatures: 0,
    });
    backend.answer("plugin:dialog|save", "C:\\files\\small.pdf");
    await openOrganizing();
    fireEvent.click(button("Compress"));
    fireEvent.click(screen.getByRole("radio", { name: /Smallest/ }));
    fireEvent.click(button("Compress"));
    await settle();
    expect(backend.lastArgs("compress_document")).toMatchObject({ preset: "smallest" });
    expect(screen.getByText("75% smaller")).toBeTruthy();
    fireEvent.click(button("Save copy…"));
    await settle();
    expect(backend.lastArgs("save_compressed")).toEqual({
      docId: 1,
      target: "C:\\files\\small.pdf",
    });
    expect(screen.getByText("Compressed copy saved as small.pdf.")).toBeTruthy();
  });

  it("extracts the selected pages to a new file", async () => {
    const backend = mockPagedDocument();
    backend.answer("plugin:dialog|save", "C:\\files\\part.pdf");
    await openOrganizing();
    click(2);
    click(3, { shiftKey: true });
    fireEvent.click(screen.getAllByRole("button", { name: "Extract" })[0] as HTMLElement);
    await settle();
    expect(backend.lastArgs("extract_pages")).toMatchObject({
      docId: 1,
      pages: [1, 2],
      target: "C:\\files\\part.pdf",
    });
    expect(screen.getByText("2 pages extracted to part.pdf.")).toBeTruthy();
  });
});
