import { fireEvent, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import {
  dragThrough,
  drawSurface,
  openAnnotating,
  resetAnnotating,
  settle,
} from "@/test/annotateScreen";
import { mockAnnotatedDocument } from "@/test/annotationBackend";
import { useAnnotateStore } from "@/stores/annotate";
import { useSettingsStore } from "@/stores/settings";

const key = (k: string, more: object = {}) => fireEvent.keyDown(document.body, { key: k, ...more });

describe("drawing tools", () => {
  beforeEach(resetAnnotating);

  it("draws a rectangle with a drag, selects it and goes back to Select", async () => {
    const backend = mockAnnotatedDocument();
    await openAnnotating();
    key("r");
    await dragThrough(drawSurface(), [
      [100, 100],
      [150, 120],
      [180, 140],
    ]);
    const [shape] = backend.items();
    expect(shape?.kind).toEqual({ type: "square", width: 2, fill: null });
    expect(shape?.rect).toEqual({ x: 100, y: 100, width: 80, height: 40 });
    expect(useAnnotateStore.getState().tool).toBeNull();
    expect(
      screen.getByRole("button", { name: "Rectangle on page 1", pressed: true }),
    ).toBeDefined();
  });

  it("keeps a circle round and an arrow straight with Shift", async () => {
    const backend = mockAnnotatedDocument();
    await openAnnotating();
    key("o");
    await dragThrough(
      drawSurface(),
      [
        [100, 100],
        [160, 130],
      ],
      true,
    );
    expect(backend.items()[0]?.rect).toEqual({ x: 100, y: 100, width: 60, height: 60 });
    key("a");
    await dragThrough(
      drawSurface(),
      [
        [100, 100],
        [200, 104],
      ],
      true,
    );
    expect(backend.items()[1]?.kind).toMatchObject({
      type: "line",
      endEnding: "openArrow",
      end: { y: 100 },
    });
  });

  it("joins strokes drawn in quick succession and erases one of them", async () => {
    const backend = mockAnnotatedDocument();
    await openAnnotating();
    key("p");
    await dragThrough(drawSurface(), [
      [50, 50],
      [80, 50],
      [120, 50],
    ]);
    await dragThrough(drawSurface(), [
      [50, 90],
      [80, 90],
      [120, 90],
    ]);
    expect(backend.items()).toHaveLength(1);
    const strokes = () => {
      const kind = backend.items()[0]?.kind;
      return kind?.type === "ink" ? kind.strokes : [];
    };
    expect(strokes()).toHaveLength(2);
    // The pen stays in the hand.
    expect(useAnnotateStore.getState().tool).toBe("ink");

    key("e");
    await dragThrough(drawSurface(), [
      [90, 30],
      [90, 60],
    ]);
    expect(strokes().map((s) => s[0]?.y)).toEqual([90]);
    await dragThrough(drawSurface(), [
      [90, 80],
      [90, 100],
    ]);
    expect(backend.items()).toEqual([]);
  });

  it("adds a corner of a polygon with each click and finishes with Enter", async () => {
    const backend = mockAnnotatedDocument();
    await openAnnotating();
    key("y");
    for (const corner of [
      [100, 100],
      [200, 100],
      [200, 180],
      [90, 170],
    ] as [number, number][]) {
      await dragThrough(drawSurface(), [corner]);
    }
    key("Backspace");
    key("Enter");
    await settle();
    expect(backend.items()[0]?.kind).toMatchObject({
      type: "polygon",
      points: [
        { x: 100, y: 100 },
        { x: 200, y: 100 },
        { x: 200, y: 180 },
      ],
    });
  });

  it("places a stamp with a click, and with Enter in the middle of the page", async () => {
    const backend = mockAnnotatedDocument();
    await openAnnotating();
    key("s");
    await dragThrough(drawSurface(), [[300, 300]]);
    expect(backend.items()[0]).toMatchObject({
      kind: { type: "stamp", name: "Approved" },
      rect: { x: 232, y: 280, width: 136, height: 40 },
    });
    key("s");
    key("Enter");
    await settle();
    expect(backend.items()[1]?.rect).toMatchObject({ x: 238, y: 376 });
  });

  it("writes a note signed with the name from the settings, and drops an empty one", async () => {
    useSettingsStore.setState({ author: "Ana" });
    const backend = mockAnnotatedDocument();
    await openAnnotating();
    key("n");
    await dragThrough(drawSurface(), [[200, 200]]);
    // Going to another window and back leaves the editor open.
    fireEvent.blur(screen.getByRole("textbox", { name: "Note text" }));
    fireEvent.keyDown(screen.getByRole("textbox", { name: "Note text" }), { key: "Escape" });
    await settle();
    expect(backend.items()).toEqual([]);

    key("n");
    await dragThrough(drawSurface(), [[200, 200]]);
    const field = screen.getByRole("textbox", { name: "Note text" });
    fireEvent.change(field, { target: { value: "Check this" } });
    fireEvent.keyDown(field, { key: "Enter", ctrlKey: true });
    await settle();
    expect(backend.items()[0]).toMatchObject({
      kind: { type: "note" },
      contents: "Check this",
      author: "Ana",
      rect: { x: 200, y: 176, width: 24, height: 24 },
    });
    useSettingsStore.setState({ author: "" });
  });

  it("writes a text box, changes it, and removes it when it's emptied", async () => {
    const backend = mockAnnotatedDocument();
    await openAnnotating();
    key("t");
    await dragThrough(drawSurface(), [[100, 300]]);
    const field = () => screen.getByRole("textbox", { name: "Text box" });
    fireEvent.change(field(), { target: { value: "Price in €, or 漢?" } });
    expect(screen.getByRole("status")).toHaveProperty(
      "textContent",
      expect.stringContaining("漢") as unknown,
    );
    fireEvent.blur(field());
    await settle();
    expect(backend.items()[0]).toMatchObject({
      kind: { type: "freeText", font: "sans", fontSize: 12 },
      contents: "Price in €, or 漢?",
    });

    const box = screen.getByRole("button", { name: /^Text on page 1/ });
    fireEvent.doubleClick(box);
    fireEvent.change(field(), { target: { value: "" } });
    fireEvent.blur(field());
    await settle();
    expect(backend.items()).toEqual([]);
  });

  it("saves what is still being typed", async () => {
    const backend = mockAnnotatedDocument();
    await openAnnotating();
    key("t");
    await dragThrough(drawSurface(), [[100, 300]]);
    const field = screen.getByRole("textbox", { name: "Text box" });
    fireEvent.change(field, { target: { value: "Not lost" } });
    fireEvent.keyDown(field, { key: "s", ctrlKey: true });
    await settle();
    expect(backend.changes()).toEqual(["edit_annotations", "save_document"]);
    expect(backend.items()[0]?.contents).toBe("Not lost");
  });
});

describe("the selected annotation", () => {
  beforeEach(resetAnnotating);
  const square = {
    kind: { type: "square", width: 2, fill: null },
    rect: { x: 100, y: 100, width: 80, height: 40 },
    color: { r: 217, g: 45, b: 32 },
  } as const;
  const shape = () => screen.getByRole("button", { name: /^Rectangle on page 1/ });

  it("moves with a drag, but not off the page", async () => {
    const backend = mockAnnotatedDocument([square]);
    await openAnnotating();
    await dragThrough(shape(), [
      [120, 100],
      [130, 110],
      [140, 130],
    ]);
    expect(backend.items()[0]?.rect).toMatchObject({ x: 120, y: 130 });
    await dragThrough(shape(), [
      [140, 130],
      [-400, 130],
    ]);
    expect(backend.items()[0]?.rect).toMatchObject({ x: 0, y: 130 });
  });

  it("resizes with a handle", async () => {
    const backend = mockAnnotatedDocument([square]);
    await openAnnotating();
    fireEvent.click(shape());
    const handles = document.querySelectorAll("rect[data-annotation-ui]");
    expect(handles).toHaveLength(8);
    const southEast = handles[4];
    if (!southEast) throw new Error("no handle");
    await dragThrough(southEast, [
      [180, 140],
      [200, 170],
    ]);
    expect(backend.items()[0]?.rect).toEqual({ x: 100, y: 100, width: 100, height: 70 });
  });

  it("moves with the arrow keys as one step, and changes size with Ctrl", async () => {
    const backend = mockAnnotatedDocument([square]);
    await openAnnotating();
    fireEvent.click(shape());
    key("ArrowRight");
    key("ArrowRight");
    key("ArrowDown", { shiftKey: true });
    await settle(450);
    expect(backend.items()[0]?.rect).toMatchObject({ x: 102, y: 110 });
    expect(backend.changes()).toEqual(["edit_annotations"]);
    key("ArrowRight", { ctrlKey: true });
    await settle();
    expect(backend.items()[0]?.rect).toMatchObject({ x: 102, width: 85 });
  });

  it("takes its look, comment and author from the properties panel", async () => {
    const backend = mockAnnotatedDocument([square]);
    await openAnnotating();
    fireEvent.click(shape());
    fireEvent.click(screen.getByRole("radio", { name: "Orange" }));
    fireEvent.change(screen.getByRole("combobox", { name: "Line width" }), {
      target: { value: "4" },
    });
    const slider = screen.getByRole("slider", { name: "Opacity" });
    fireEvent.change(slider, { target: { value: "50" } });
    fireEvent.pointerUp(slider);
    const comment = screen.getByRole("textbox", { name: "Comment" });
    fireEvent.change(comment, { target: { value: "Too high" } });
    fireEvent.blur(comment);
    const author = screen.getByRole("textbox", { name: "Author" });
    fireEvent.change(author, { target: { value: "Bo" } });
    fireEvent.keyDown(author, { key: "Enter" });
    fireEvent.blur(author);
    await settle();
    expect(backend.items()[0]).toMatchObject({
      kind: { type: "square", width: 4, fill: { r: 255, g: 184, b: 107 } },
      opacity: 0.5,
      contents: "Too high",
      author: "Bo",
    });
  });

  it("goes back to how it was when a change fails", async () => {
    const backend = mockAnnotatedDocument([square]);
    backend.fail("edit_annotations", "notEditable");
    await openAnnotating();
    await dragThrough(shape(), [
      [120, 100],
      [160, 140],
    ]);
    expect(useAnnotateStore.getState().pages["1:0"]?.[0]?.rect).toEqual(square.rect);
    expect(screen.getByText(/can't change it/)).toBeDefined();
  });

  it("can't be changed when the file locks it", async () => {
    mockAnnotatedDocument([{ ...square, editable: false, contents: "Signed" }]);
    await openAnnotating();
    fireEvent.click(shape());
    key("Delete");
    await settle();
    expect(shape()).toBeDefined();
    expect(screen.getAllByText("This annotation is locked").length).toBeGreaterThan(0);
    expect(screen.queryByRole("button", { name: /Delete/ })).toBeNull();
    expect(document.querySelectorAll("rect[data-annotation-ui]")).toHaveLength(0);
  });

  it("shows only notes in the View group, and picks one with a click", async () => {
    mockAnnotatedDocument([square, { contents: "Read me" }]);
    await openAnnotating();
    fireEvent.click(screen.getByRole("tab", { name: "View" }));
    expect(screen.queryByRole("button", { name: /^Rectangle on page 1/ })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Note on page 1: Read me" }));
    expect(useAnnotateStore.getState().group).toBe("annotate");
    expect(screen.getByRole("textbox", { name: "Comment" })).toHaveProperty("value", "Read me");
  });
});
