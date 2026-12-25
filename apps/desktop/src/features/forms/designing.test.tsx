import { fireEvent, screen } from "@testing-library/react";
import { beforeEach, expect, it } from "vitest";
import { dragThrough, drawSurface, settle } from "@/test/annotateScreen";
import { formField, mockForm, widget } from "@/test/formBackend";
import { openForm, resetForms } from "@/test/formScreen";

const place = (name: string) => screen.getByRole("button", { name });
const press = async (key: string, init: KeyboardEventInit = {}, ms = 10) => {
  fireEvent.keyDown(document.body, { key, ...init });
  await settle(ms);
};

beforeEach(resetForms);

async function openDesigner() {
  await openForm();
  fireEvent.click(place("Edit fields"));
}

it("draws a field, names it and sets its rules", async () => {
  const backend = mockForm([formField("Text")]);
  await openDesigner();
  fireEvent.click(place("Add a text field"));
  await dragThrough(drawSurface(), [
    [100, 300],
    [200, 320],
    [300, 330],
  ]);
  const added = backend.fields().at(-1);
  expect(added?.name).toBe("Text 2");
  expect(added?.widgets[0]?.rect).toMatchObject({ x: 100, y: 300, width: 200, height: 30 });
  expect(place("Text field Text 2 on page 1").getAttribute("aria-pressed")).toBe("true");

  const name = screen.getByLabelText("Name");
  fireEvent.change(name, { target: { value: "Text" } });
  fireEvent.blur(name);
  await settle();
  expect(screen.getByText(/Another field is called Text\./)).toBeTruthy();
  fireEvent.change(name, { target: { value: "Notes" } });
  fireEvent.blur(name);
  await settle();
  expect(backend.fields().at(-1)?.name).toBe("Notes");

  // Shown at once, before the document has it.
  const required = screen.getByRole<HTMLInputElement>("checkbox", { name: "Required" });
  fireEvent.click(required);
  expect(required.checked).toBe(true);
  await settle();
  expect(backend.fields().at(-1)?.required).toBe(true);
});

it("moves, resizes and deletes picked fields with the keyboard", async () => {
  const backend = mockForm([formField("name"), formField("city")]);
  const rect = (at: number) => backend.fields()[at]?.widgets[0]?.rect;
  await openDesigner();
  await dragThrough(place("Text field name on page 1"), [[60, 50]]);
  await press("ArrowRight");
  await press("ArrowDown", { shiftKey: true }, 450);
  expect(rect(0)).toMatchObject({ x: 41, y: 50 });
  // Two keys in a row are one step.
  expect(backend.edits()).toHaveLength(1);
  await press("ArrowRight", { ctrlKey: true });
  expect(rect(0)).toMatchObject({ x: 41, width: 201 });
  await press("Delete");
  expect(backend.fields().map((f) => f.name)).toEqual(["city"]);
});

it("drags a field, which stays on its page", async () => {
  const backend = mockForm([formField("name")]);
  await openDesigner();
  const field = place("Text field name on page 1");
  await dragThrough(field, [
    [60, 50],
    [80, 60],
    [100, 75],
  ]);
  expect(backend.fields()[0]?.widgets[0]?.rect).toMatchObject({ x: 80, y: 65 });
});

it("puts back what it showed when a change fails", async () => {
  const backend = mockForm([formField("name")]);
  await openDesigner();
  await dragThrough(place("Text field name on page 1"), [[60, 50]]);
  backend.answer("edit_form", () => {
    // eslint-disable-next-line @typescript-eslint/only-throw-error -- how Tauri rejects
    throw { kind: "internal", detail: "test" };
  });
  const readOnly = screen.getByRole<HTMLInputElement>("checkbox", { name: "Read only" });
  fireEvent.click(readOnly);
  expect(readOnly.checked).toBe(true);
  await settle();
  expect(readOnly.checked).toBe(false);
  expect(screen.getByRole("alert")).toBeTruthy();
});

it("goes on adding radio buttons to one group until the tool is put down", async () => {
  const backend = mockForm([
    formField("size", { kind: { type: "radio" }, widgets: [widget("s", 0, "Choice 1")] }),
  ]);
  await openDesigner();
  fireEvent.click(place("Add radio buttons"));
  await dragThrough(drawSurface(), [[100, 300]]);
  const [first] = backend.edits();
  expect(first).toMatchObject({
    type: "add",
    fields: [{ name: "Choice", kind: { type: "radio" } }],
  });
  await dragThrough(drawSurface(), [[100, 340]]);
  expect(backend.edits()[1]).toMatchObject({
    type: "add",
    fields: [{ name: "Choice", kind: { type: "radio" } }],
  });
  await press("Escape");
  expect(document.querySelector("[data-draw-surface]")).toBeNull();
});

it("adds a field at each place that looks like one", async () => {
  const backend = mockForm([]);
  const found = [formField("City"), formField("Street")].map(({ name, kind, style }, i) => ({
    page: 0,
    rect: { x: 40, y: 100 + i * 40, width: 100, height: 20 },
    name,
    label: null,
    kind,
    state: null,
    style,
  }));
  backend.answer("detect_form_fields", found);
  await openForm();
  fireEvent.click(place("Find fields"));
  await settle(30);
  expect(backend.edits()).toEqual([{ type: "add", fields: found }]);
  expect(screen.getByText(/^2 fields added\./)).toBeTruthy();
  expect(place("Text field City on page 1").getAttribute("aria-pressed")).toBe("false");

  backend.answer("detect_form_fields", []);
  fireEvent.click(place("Find fields"));
  await settle(30);
  expect(screen.getByText(/^Lumora found nothing/)).toBeTruthy();
});
