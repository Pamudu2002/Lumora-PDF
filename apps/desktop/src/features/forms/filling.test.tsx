import { act, fireEvent, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { settle } from "@/test/annotateScreen";
import { formField, mockForm, widget } from "@/test/formBackend";
import { openForm, pickFromMenu, resetForms } from "@/test/formScreen";

const text = (name: string) => screen.getByRole<HTMLInputElement>("textbox", { name });
const PREVIEW = 350;

async function type(name: string, value: string) {
  act(() => {
    text(name).focus();
  });
  fireEvent.change(text(name), { target: { value } });
  act(() => {
    text(name).blur();
  });
  await settle();
}

beforeEach(resetForms);

describe("filling in", () => {
  it("fills in text when the field is left, as one step that can be undone", async () => {
    const backend = mockForm([formField("name"), formField("city")]);
    await openForm();
    await type("name", "Jordan");
    expect(backend.edits()).toEqual([
      { type: "fill", values: [{ id: "name", value: ["Jordan"] }] },
    ]);
    expect(screen.getByRole("img", { name: "Unsaved changes" })).toBeTruthy();
    // Leaving it without a change does nothing.
    await type("name", "Jordan");
    expect(backend.edits()).toHaveLength(1);

    fireEvent.click(screen.getByRole("button", { name: "Undo" }));
    await settle(PREVIEW);
    expect(text("name").value).toBe("");
  });

  it("moves through the fields with Tab, from the document too", async () => {
    mockForm([formField("name"), formField("city")]);
    await openForm();
    expect(screen.getByText(/^2 fields/)).toBeTruthy();
    const view = document.querySelector("[data-document-view]");
    if (!view) throw new Error("no document");
    fireEvent.keyDown(view, { key: "Tab" });
    await settle();
    expect(document.activeElement).toBe(text("name"));
    fireEvent.keyDown(text("name"), { key: "Tab" });
    await settle();
    expect(document.activeElement).toBe(text("city"));
    expect(screen.getByText(/^Field 2 of 2/)).toBeTruthy();
    fireEvent.keyDown(text("city"), { key: "Tab", shiftKey: true });
    await settle();
    expect(document.activeElement).toBe(text("name"));
  });

  it("keeps text that doesn't fit, says why, and takes it back with Escape", async () => {
    const format = { type: "date", pattern: "dd/mm/yyyy" } as const;
    const backend = mockForm([formField("birth", { format, value: ["01/02/2003"] })]);
    await openForm();
    await type("birth", "bad");
    expect(screen.getByRole("alert").textContent).toContain("Enter a date like dd/mm/yyyy.");
    expect(text("birth").value).toBe("bad");
    expect(text("birth").getAttribute("aria-invalid")).toBe("true");
    expect(backend.value("birth")).toEqual(["01/02/2003"]);

    fireEvent.keyDown(text("birth"), { key: "Escape" });
    await settle();
    expect(screen.queryByRole("alert")).toBeNull();
    expect(text("birth").value).toBe("01/02/2003");
  });

  it("switches checkboxes, and radio buttons with the arrow keys", async () => {
    const backend = mockForm([
      formField("news", { kind: { type: "checkBox" }, widgets: [widget("news", 0, "Yes")] }),
      formField("size", {
        kind: { type: "radio" },
        widgets: [widget("s", 1, "S"), widget("m", 2, "M")],
      }),
    ]);
    await openForm();
    const news = screen.getByRole("checkbox", { name: "news" });
    fireEvent.click(news);
    await settle();
    expect(backend.value("news")).toEqual(["Yes"]);
    fireEvent.click(news);
    await settle();
    expect(backend.value("news")).toEqual([]);

    fireEvent.click(screen.getByRole("radio", { name: "size: S" }));
    await settle();
    fireEvent.keyDown(screen.getByRole("radio", { name: "size: S" }), { key: "ArrowDown" });
    await settle();
    expect(backend.value("size")).toEqual(["M"]);
    expect(document.activeElement).toBe(screen.getByRole("radio", { name: "size: M" }));
    // A button that is on stays on.
    const { length } = backend.edits();
    fireEvent.click(screen.getByRole("radio", { name: "size: M" }));
    await settle();
    expect(backend.edits()).toHaveLength(length);
  });

  it("offers the choices of a list, and leaves read-only fields alone", async () => {
    const options = [
      { value: "lk", label: "Sri Lanka" },
      { value: "in", label: "India" },
    ];
    const backend = mockForm([
      formField("country", { kind: { type: "dropdown", options, editable: false } }),
      formField("office", { readOnly: true }),
    ]);
    await openForm();
    fireEvent.change(screen.getByRole("combobox", { name: "country" }), {
      target: { value: "in" },
    });
    await settle();
    expect(backend.value("country")).toEqual(["in"]);
    expect(screen.queryByRole("textbox", { name: "office" })).toBeNull();
  });
});

describe("the whole form", () => {
  it("clears, resets and flattens", async () => {
    const backend = mockForm([formField("name", { value: ["Ada"], default: ["Ben"] })]);
    await openForm();
    await pickFromMenu("More", "Clear all fields");
    expect(backend.value("name")).toEqual([]);
    await pickFromMenu("More", "Reset form");
    expect(backend.value("name")).toEqual(["Ben"]);
    await pickFromMenu("More", "Flatten form");
    expect(backend.fields()).toEqual([]);
    expect(screen.queryByRole("textbox", { name: "name" })).toBeNull();
  });

  it("clears only the field the reader is in", async () => {
    const backend = mockForm([
      formField("name", { value: ["Ada"] }),
      formField("city", { value: ["Galle"] }),
    ]);
    await openForm();
    act(() => {
      text("city").focus();
    });
    await pickFromMenu("More", "Clear this field");
    expect(backend.edits().at(-1)).toEqual({ type: "clear", fields: ["city"] });
    expect(backend.value("name")).toEqual(["Ada"]);
  });

  it("says when a form needs scripts, until the notice is closed", async () => {
    mockForm([formField("name")], { needsScripts: true });
    await openForm();
    const notice = /depend on JavaScript, which Lumora doesn't run/;
    expect(screen.getByText(notice)).toBeTruthy();
    for (const button of screen.getAllByRole("button", { name: "Got it" })) fireEvent.click(button);
    expect(screen.queryByText(notice)).toBeNull();
    expect(screen.queryByText(/This file has form fields/)).toBeNull();
  });
});

describe("data", () => {
  it("exports and imports values", async () => {
    const backend = mockForm([formField("name")]);
    backend.answer("plugin:dialog|save", "C:\\out\\values.csv");
    await openForm();
    await pickFromMenu("Form data", "Export as CSV…");
    expect(backend.lastArgs("export_form_data")).toMatchObject({
      path: "C:\\out\\values.csv",
      format: "csv",
    });
    expect(screen.getByText("Form data saved as values.csv.")).toBeTruthy();

    backend.answer("plugin:dialog|open", "C:\\out\\other.json");
    backend.answer("import_form_data", {
      annotations: [],
      status: { revision: 0, dirty: false, canUndo: false, canRedo: false, pageSizes: null },
    });
    await pickFromMenu("Form data", "Import data…");
    expect(screen.getByText(/^Nothing in other.json changes this form/)).toBeTruthy();
  });

  it("fills in a copy for each line of a table", async () => {
    const backend = mockForm([formField("name"), formField("city")]);
    await openForm();
    await pickFromMenu("Form data", "Fill copies from a table…");
    const start = () => screen.getByRole<HTMLButtonElement>("button", { name: "Choose a folder…" });
    expect(start().disabled).toBe(true);

    const choose = async (columns: string[]) => {
      backend.answer("inspect_form_table", { columns, sample: [["Ada", "38"]], rowCount: 2 });
      backend.answer("plugin:dialog|open", "C:\\people.csv");
      fireEvent.click(screen.getByRole("button", { name: "Choose a table…" }));
      await settle();
    };
    await choose(["shoe", "hat"]);
    expect(start().disabled).toBe(true);
    await choose(["name", "shoe"]);
    expect(screen.getByText("2 copies")).toBeTruthy();
    expect(screen.getByText(/left out: shoe$/)).toBeTruthy();
    fireEvent.change(screen.getByLabelText(/^Name of each file/), { target: { value: "0" } });
    expect(screen.getByText("For example Ada.pdf")).toBeTruthy();

    backend.answer("plugin:dialog|open", "C:\\out");
    backend.answer("fill_from_table", ["C:\\out\\Ada.pdf", "C:\\out\\Ben.pdf"]);
    fireEvent.click(start());
    await settle();
    expect(backend.lastArgs("fill_from_table")).toMatchObject({
      docId: 1,
      copies: { table: "C:\\people.csv", folder: "C:\\out", name: "form", nameColumn: 0 },
    });
    expect(screen.getByText("2 filled copies saved in out.")).toBeTruthy();
  });
});
