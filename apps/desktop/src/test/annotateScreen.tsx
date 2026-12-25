import { act, fireEvent, render, screen } from "@testing-library/react";
import { vi } from "vitest";
import { App } from "@/app/App";
import { DEFAULT_STYLES, useAnnotateStore } from "@/stores/annotate";
import { useDocumentsStore } from "@/stores/documents";
import { useUiStore } from "@/stores/ui";

/** Waits for replies of the mocked backend. */
export const settle = (ms = 10) =>
  act(async () => {
    await new Promise((done) => setTimeout(done, ms));
  });

/** Starts each test with no documents and the default tools; jsdom lacks what is stubbed here. */
export function resetAnnotating() {
  // Without a canvas, widths follow the number of characters.
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(null);
  Element.prototype.setPointerCapture = () => undefined;
  window.getSelection()?.removeAllRanges();
  useUiStore.setState({ sidebarOpen: true, sidebarTab: "thumbnails", propertiesOpen: true });
  useDocumentsStore.setState({
    docs: [],
    activeId: null,
    dirty: {},
    history: {},
    pendingClose: null,
    failure: null,
  });
  useAnnotateStore.setState({
    group: "view",
    tool: null,
    styles: DEFAULT_STYLES,
    stamp: { type: "builtIn", name: "Approved" },
    selected: null,
    pages: {},
    pending: [],
    nudged: null,
    editor: null,
    dragging: null,
  });
}

/** Opens the mocked document in the app, in the Annotate group. It is shown at 1 px per point. */
export async function openAnnotating(): Promise<void> {
  render(<App />);
  await act(() => useDocumentsStore.getState().open("C:\\notes.pdf"));
  await screen.findByText("First line");
  fireEvent.click(screen.getByRole("tab", { name: "Annotate" }));
  await settle();
}

type Spot = [number, number];

function pointer(target: Element, type: string, [clientX, clientY]: Spot, shiftKey = false) {
  const event = new MouseEvent(type, {
    bubbles: true,
    cancelable: true,
    clientX,
    clientY,
    shiftKey,
  });
  Object.assign(event, { pointerId: 1, getCoalescedEvents: () => [] });
  fireEvent(target, event);
}

/** Presses at the first point, moves through the others and lets go at the last. */
export async function dragThrough(target: Element, spots: Spot[], shift = false) {
  const [first, ...rest] = spots;
  const last = spots.at(-1);
  if (!first || !last) return;
  pointer(target, "pointerdown", first, shift);
  for (const spot of rest) pointer(target, "pointermove", spot, shift);
  pointer(target, "pointerup", last, shift);
  await settle();
}

/** The surface that takes the pointer while a drawing tool is in use. */
export function drawSurface(): Element {
  const surface = document.querySelector("[data-draw-surface]");
  if (!surface) throw new Error("no drawing tool is in use");
  return surface;
}
