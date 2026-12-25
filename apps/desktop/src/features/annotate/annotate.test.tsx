import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "@/app/App";
import { useAnnotateStore } from "@/stores/annotate";
import { useDocumentsStore } from "@/stores/documents";
import { installTauriMocks } from "@/test/tauri";

interface Marked {
  id: string;
  style: string;
  rects: { x: number; y: number; width: number; height: number }[];
  color: { r: number; g: number; b: number };
}

/** A one-page document with two lines of text, and a backend that keeps its marks. */
function mockDocument() {
  const calls: string[] = [];
  let marks: Marked[] = [];
  const undo: Marked[][] = [];
  const redo: Marked[][] = [];
  let revision = 0;
  let failSave = false;
  const status = (dirty = undo.length > 0) => ({
    revision,
    dirty,
    canUndo: undo.length > 0,
    canRedo: redo.length > 0,
  });
  const change = (next: Marked[], annotation: string) => {
    undo.push(marks);
    redo.length = 0;
    marks = next;
    revision += 1;
    return { annotation, status: status() };
  };
  installTauriMocks((cmd, raw) => {
    const args = raw as { id: string; markup: Marked; changes: { color: Marked["color"] } };
    if (/annotation$|markup$|_edit$|save_document/.test(cmd)) calls.push(cmd);
    switch (cmd) {
      case "open_document":
        return {
          document: {
            id: 1,
            path: "C:\\notes.pdf",
            fileName: "notes.pdf",
            info: {
              pageCount: 1,
              title: null,
              author: null,
              isEncrypted: false,
              hasForms: false,
              pdfVersion: "1.7",
            },
            pageSizes: [{ widthPt: 612, heightPt: 792 }],
            revision: 0,
          },
          view: { page: 0, zoom: null, zoomMode: null },
        };
      case "get_page_text":
        return {
          runs: [
            { text: "First line", rect: { x: 10, y: 50, width: 100, height: 10 } },
            { text: "of text", rect: { x: 10, y: 62, width: 70, height: 10 } },
          ],
        };
      case "get_page_links":
        return [];
      case "get_annotations":
        return marks.map(({ id, style, rects, color }) => ({
          id,
          page: 0,
          kind: { type: "markup", style, rects },
          rect: rects[0],
          color,
          opacity: 1,
          contents: "",
          author: null,
          modified: null,
          replyTo: null,
          state: null,
          editable: true,
        }));
      case "add_markup": {
        const id = `${revision + 10}.0`;
        return change([...marks, { ...args.markup, id }], id);
      }
      case "update_annotation":
        return change(
          marks.map((m) => (m.id === args.id ? { ...m, color: args.changes.color } : m)),
          args.id,
        );
      case "delete_annotation":
        return change(
          marks.filter((m) => m.id !== args.id),
          args.id,
        );
      case "undo_edit":
        redo.push(marks);
        marks = undo.pop() ?? [];
        revision += 1;
        return status();
      case "redo_edit":
        undo.push(marks);
        marks = redo.pop() ?? [];
        revision += 1;
        return status();
      case "save_document":
        if (failSave) {
          // eslint-disable-next-line @typescript-eslint/only-throw-error -- how Tauri rejects
          throw { kind: "save", detail: "read-only" };
        }
        return status(false);
      default:
        return undefined;
    }
  });
  return {
    calls,
    marks: () => marks,
    failSaves: () => {
      failSave = true;
    },
  };
}

const settle = () =>
  act(async () => {
    await new Promise((done) => setTimeout(done, 10));
  });

async function openDocument() {
  render(<App />);
  await act(() => useDocumentsStore.getState().open("C:\\notes.pdf"));
  await screen.findByText("First line");
}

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

describe("text markup", () => {
  beforeEach(() => {
    // jsdom has no canvas: widths then follow the number of characters.
    vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(null);
    useAnnotateStore.setState({ group: "view", tool: null, selected: null, pages: {} });
  });
  afterEach(() => {
    window.getSelection()?.removeAllRanges();
    useDocumentsStore.setState({
      docs: [],
      activeId: null,
      dirty: {},
      history: {},
      pendingClose: null,
      failure: null,
    });
  });

  it("marks the text dragged over, one area per line, then undoes, redoes and saves", async () => {
    const backend = mockDocument();
    await openDocument();
    fireEvent.click(screen.getByRole("tab", { name: "Annotate" }));
    fireEvent.click(screen.getByRole("button", { name: "Highlight" }));
    await dragOver(["First line", 6], ["of text", 2]);

    const [mark] = backend.marks();
    expect(mark?.style).toBe("highlight");
    expect(mark?.color).toEqual({ r: 255, g: 228, b: 92 });
    expect(mark?.rects.map((r) => [r.x, r.y, Math.round(r.width), r.height])).toEqual([
      [70, 50, 40, 10],
      [10, 62, 20, 10],
    ]);
    expect(window.getSelection()?.isCollapsed ?? true).toBe(true);
    expect(await screen.findByRole("button", { name: "Highlight on page 1" })).toBeDefined();
    expect(screen.getByRole("img", { name: "Unsaved changes" })).toBeDefined();

    fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
    await settle();
    expect(backend.marks()).toEqual([]);
    expect(screen.queryByRole("button", { name: "Highlight on page 1" })).toBeNull();
    expect(screen.queryByRole("img", { name: "Unsaved changes" })).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Redo" }));
    await settle();
    expect(backend.marks()).toHaveLength(1);

    fireEvent.keyDown(document.body, { key: "s", ctrlKey: true });
    await settle();
    expect(screen.queryByRole("img", { name: "Unsaved changes" })).toBeNull();
    expect(screen.getByRole("button", { name: "Save" })).toHaveProperty("disabled", true);
    expect(backend.calls).toEqual(["add_markup", "undo_edit", "redo_edit", "save_document"]);
  });

  it("marks text that is already selected with a tool's key", async () => {
    const backend = mockDocument();
    await openDocument();
    selectText(["of text", 0], ["of text", 7]);
    fireEvent.keyDown(document.body, { key: "u" });
    await settle();
    expect(backend.marks().map((m) => m.style)).toEqual(["underline"]);
    // The tool wasn't picked up: it was used once.
    expect(useAnnotateStore.getState().tool).toBeNull();
    fireEvent.keyDown(document.body, { key: "u" });
    expect(useAnnotateStore.getState().tool).toBe("underline");
  });

  it("recolors and deletes the selected mark", async () => {
    const backend = mockDocument();
    await openDocument();
    fireEvent.click(screen.getByRole("tab", { name: "Annotate" }));
    selectText(["First line", 0], ["First line", 5]);
    fireEvent.keyDown(document.body, { key: "h" });
    await settle();
    fireEvent.click(await screen.findByRole("button", { name: "Highlight on page 1" }));

    const colors = within(screen.getByRole("radiogroup", { name: "Highlight color" }));
    expect(colors.getByRole("radio", { name: "Yellow", checked: true })).toBeDefined();
    fireEvent.click(colors.getByRole("radio", { name: "Green" }));
    await settle();
    expect(backend.marks()[0]?.color).toEqual({ r: 142, g: 229, b: 155 });

    // The swatch still has focus after it was clicked.
    fireEvent.keyDown(colors.getByRole("radio", { name: "Green" }), { key: "Delete" });
    await settle();
    expect(backend.marks()).toEqual([]);
    expect(screen.queryByRole("button", { name: /Delete/ })).toBeNull();
  });

  it("keeps a document open when saving it fails", async () => {
    const backend = mockDocument();
    backend.failSaves();
    await openDocument();
    selectText(["of text", 0], ["of text", 7]);
    fireEvent.keyDown(document.body, { key: "h" });
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Close notes.pdf" }));
    fireEvent.click(screen.getByRole("button", { name: "Save and close" }));
    await settle();
    expect(screen.getByRole("tab", { name: "notes.pdf" })).toBeDefined();
    expect(screen.getByText(/couldn't save this file/)).toBeDefined();
    expect(screen.getByRole("img", { name: "Unsaved changes" })).toBeDefined();
  });
});
