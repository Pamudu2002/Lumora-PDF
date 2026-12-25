import { fireEvent, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { openAnnotating, resetAnnotating, settle } from "@/test/annotateScreen";
import { mockAnnotatedDocument } from "@/test/annotationBackend";
import type { Annotation } from "@/lib/ipc";
import { useAnnotateStore } from "@/stores/annotate";

function selectText(from: [string, number], to: [string, number]) {
  const node = (text: string) => screen.getByText(text).firstChild as Text;
  const range = document.createRange();
  range.setStart(node(from[0]), from[1]);
  range.setEnd(node(to[0]), to[1]);
  const selection = window.getSelection();
  selection?.removeAllRanges();
  selection?.addRange(range);
}

/** Drags over text as the browser reports it: the selection exists by the time of mouseup. */
async function dragOver(from: [string, number], to: [string, number]) {
  const text = screen.getByText(from[0]);
  fireEvent.mouseDown(text, { button: 0, detail: 1 });
  selectText(from, to);
  fireEvent.mouseUp(text, { button: 0, detail: 1 });
  await settle();
}

const markup = (a: Annotation | undefined) => (a?.kind.type === "markup" ? a.kind : null);

describe("text markup", () => {
  beforeEach(resetAnnotating);

  it("marks the text dragged over, one area per line, then undoes, redoes and saves", async () => {
    const backend = mockAnnotatedDocument();
    await openAnnotating();
    fireEvent.click(screen.getByRole("button", { name: "Highlight" }));
    await dragOver(["First line", 6], ["of text", 2]);

    const [mark] = backend.items();
    expect(markup(mark)?.style).toBe("highlight");
    expect(mark?.color).toEqual({ r: 255, g: 228, b: 92 });
    expect(markup(mark)?.rects.map((r) => [r.x, r.y, Math.round(r.width), r.height])).toEqual([
      [70, 50, 40, 10],
      [10, 62, 20, 10],
    ]);
    expect(window.getSelection()?.isCollapsed ?? true).toBe(true);
    expect(await screen.findByRole("button", { name: "Highlight on page 1" })).toBeDefined();
    expect(screen.getByRole("img", { name: "Unsaved changes" })).toBeDefined();

    fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
    await settle();
    expect(backend.items()).toEqual([]);
    expect(screen.queryByRole("button", { name: "Highlight on page 1" })).toBeNull();
    expect(screen.queryByRole("img", { name: "Unsaved changes" })).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Redo" }));
    await settle();
    expect(backend.items()).toHaveLength(1);

    fireEvent.keyDown(document.body, { key: "s", ctrlKey: true });
    await settle();
    expect(screen.queryByRole("img", { name: "Unsaved changes" })).toBeNull();
    expect(screen.getByRole("button", { name: "Save" })).toHaveProperty("disabled", true);
    expect(backend.changes()).toEqual([
      "edit_annotations",
      "undo_edit",
      "redo_edit",
      "save_document",
    ]);
  });

  it("marks text that is already selected with a tool's key", async () => {
    const backend = mockAnnotatedDocument();
    await openAnnotating();
    selectText(["of text", 0], ["of text", 7]);
    fireEvent.keyDown(document.body, { key: "u" });
    await settle();
    expect(backend.items().map((a) => markup(a)?.style)).toEqual(["underline"]);
    // The tool wasn't picked up: it was used once.
    expect(useAnnotateStore.getState().tool).toBeNull();
    fireEvent.keyDown(document.body, { key: "u" });
    expect(useAnnotateStore.getState().tool).toBe("underline");
  });

  it("recolors and deletes the selected mark", async () => {
    const backend = mockAnnotatedDocument();
    await openAnnotating();
    selectText(["First line", 0], ["First line", 5]);
    fireEvent.keyDown(document.body, { key: "h" });
    await settle();
    fireEvent.click(await screen.findByRole("button", { name: "Highlight on page 1" }));

    const colors = within(screen.getByRole("radiogroup", { name: "Highlight color" }));
    expect(colors.getByRole("radio", { name: "Yellow", checked: true })).toBeDefined();
    fireEvent.click(colors.getByRole("radio", { name: "Green" }));
    await settle();
    expect(backend.items()[0]?.color).toEqual({ r: 142, g: 229, b: 155 });

    // The swatch still has focus after it was clicked.
    fireEvent.keyDown(colors.getByRole("radio", { name: "Green" }), { key: "Delete" });
    await settle();
    expect(backend.items()).toEqual([]);
    expect(screen.queryByRole("button", { name: /Delete/ })).toBeNull();
  });

  it("keeps a document open when saving it fails", async () => {
    const backend = mockAnnotatedDocument();
    backend.fail("save_document", "save");
    await openAnnotating();
    selectText(["of text", 0], ["of text", 7]);
    fireEvent.keyDown(document.body, { key: "h" });
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Close notes.pdf" }));
    fireEvent.click(await screen.findByRole("button", { name: "Save and close" }));
    await settle();
    expect(screen.getByRole("tab", { name: "notes.pdf" })).toBeDefined();
    expect(screen.getByText(/couldn't save this file/)).toBeDefined();
    expect(screen.getByRole("img", { name: "Unsaved changes" })).toBeDefined();
  });
});
