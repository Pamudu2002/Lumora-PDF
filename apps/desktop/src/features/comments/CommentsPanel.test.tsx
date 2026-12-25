import { fireEvent, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { openAnnotating, resetAnnotating, settle } from "@/test/annotateScreen";
import { mockAnnotatedDocument } from "@/test/annotationBackend";
import type { Annotation } from "@/lib/ipc";
import { useAnnotateStore } from "@/stores/annotate";

const dialog = vi.hoisted(() => ({ open: vi.fn(), save: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => dialog);

const HIGHLIGHT: Partial<Annotation> = {
  id: "1.0",
  kind: {
    type: "markup",
    style: "highlight",
    rects: [{ x: 10, y: 50, width: 100, height: 10 }],
  },
  rect: { x: 10, y: 50, width: 100, height: 10 },
  author: "Ana",
};
const NOTE: Partial<Annotation> = { id: "2.0", contents: "Check the total", author: "Bo" };

async function openComments() {
  await openAnnotating();
  fireEvent.click(screen.getByRole("tab", { name: "Comments" }));
  await settle();
}
const card = (id: string) => {
  const element = document.querySelector<HTMLElement>(`[data-comment="${id}"]`);
  if (!element) throw new Error(`no card for ${id}`);
  return within(element);
};

/** Opens a Radix menu, which listens for the pointer, and picks an entry. */
async function pick(trigger: HTMLElement, entry: string) {
  fireEvent.keyDown(trigger, { key: "Enter" });
  fireEvent.click(await screen.findByRole("menuitem", { name: entry }));
  await settle();
}

describe("the comments panel", () => {
  beforeEach(() => {
    resetAnnotating();
    vi.resetAllMocks();
  });

  it("lists comments with quote, author and text, and shows one on its page", async () => {
    mockAnnotatedDocument([HIGHLIGHT, NOTE]);
    await openComments();
    expect(screen.getByRole("heading", { name: "Page 1" })).toBeDefined();
    expect(card("1.0").getByText("“First line”")).toBeDefined();
    fireEvent.click(card("2.0").getByRole("button", { name: /Check the total/ }));
    expect(useAnnotateStore.getState().selected?.id).toBe("2.0");
  });

  it("searches and filters", async () => {
    mockAnnotatedDocument([HIGHLIGHT, NOTE]);
    await openComments();
    fireEvent.change(screen.getByRole("searchbox", { name: "Search comments" }), {
      target: { value: "total" },
    });
    expect(document.querySelectorAll("[data-comment]")).toHaveLength(1);
    fireEvent.click(screen.getByRole("button", { name: "Filter and group" }));
    fireEvent.change(screen.getByRole("combobox", { name: "Type" }), {
      target: { value: "highlight" },
    });
    expect(screen.getByText("No comments match.")).toBeDefined();
  });

  it("replies, resolves, reopens and accepts", async () => {
    const backend = mockAnnotatedDocument([NOTE]);
    await openComments();
    fireEvent.click(card("2.0").getByRole("button", { name: "Reply" }));
    fireEvent.change(screen.getByRole("textbox", { name: "Reply text" }), {
      target: { value: "Done" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Add reply" }));
    await settle();
    expect(card("2.0").getByText("Done")).toBeDefined();

    fireEvent.click(card("2.0").getByRole("button", { name: "Resolve" }));
    await settle();
    expect(card("2.0").getByText("Resolved")).toBeDefined();
    fireEvent.click(card("2.0").getByRole("button", { name: "Reopen" }));
    await settle();
    expect(card("2.0").queryByText("Resolved")).toBeNull();
    await pick(card("2.0").getByRole("button", { name: "More actions for Note" }), "Accept");
    expect(card("2.0").getByText("Accepted")).toBeDefined();
    expect(backend.items().map((a) => [a.replyTo, a.contents, a.state])).toEqual([
      [null, "Check the total", null],
      ["2.0", "Done", null],
      ["2.0", "", "Completed"],
      ["2.0", "", "None"],
      ["2.0", "", "Accepted"],
    ]);
  });

  it("exports to a chosen file and imports XFDF", async () => {
    const backend = mockAnnotatedDocument([NOTE]);
    backend.answer("import_comments", {
      annotations: ["7.0", "8.0"],
      status: { revision: 1, dirty: true, canUndo: true, canRedo: false },
    });
    await openComments();
    const menu = () => screen.getByRole("button", { name: "Export and import" });
    dialog.save.mockResolvedValue("C:\\out.csv");
    await pick(menu(), "Export as CSV");
    expect(dialog.save.mock.calls[0]?.[0]).toMatchObject({
      defaultPath: "C:\\notes-comments.csv",
    });
    expect(backend.lastArgs("export_comments")).toMatchObject({
      path: "C:\\out.csv",
      format: "csv",
    });
    expect(screen.getByText("Comments exported.")).toBeDefined();

    dialog.open.mockResolvedValue("C:\\in.xfdf");
    await pick(menu(), "Import XFDF");
    expect(backend.lastArgs("import_comments")).toMatchObject({ path: "C:\\in.xfdf" });
    expect(screen.getByText("Added 2 annotations.")).toBeDefined();
    expect(screen.getByRole("img", { name: "Unsaved changes" })).toBeDefined();
  });

  it("says why an import didn't work", async () => {
    const backend = mockAnnotatedDocument([NOTE]);
    backend.fail("import_comments", "invalidRequest");
    await openComments();
    dialog.open.mockResolvedValue("C:\\in.xfdf");
    await pick(screen.getByRole("button", { name: "Export and import" }), "Import XFDF");
    expect(screen.getByText(/couldn't read comments from that file/)).toBeDefined();
  });
});
