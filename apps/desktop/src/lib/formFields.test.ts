import { describe, expect, it } from "vitest";
import { formField, widget } from "@/test/formBackend";
import {
  fieldLabel,
  fieldPosition,
  isMissing,
  nextStop,
  optionsText,
  tabStops,
  typedText,
  unusedName,
  withOptions,
} from "./formFields";
import type { FieldFormat, FieldKind, FormField } from "./ipc";

const form = (...fields: FormField[]) => ({ fields, needsScripts: false, xfaOnly: false });

const FORM = form(
  formField("last", { widgets: [widget("last", 1)] }),
  formField("first", { widgets: [widget("first", 0)] }),
  formField("size", {
    kind: { type: "radio" },
    widgets: [widget("s", 2, "S"), widget("m", 3, "M"), widget("l", 4, "L")],
  }),
  formField("office", { readOnly: true, widgets: [widget("office", 5)] }),
  formField("total", { calculated: true, widgets: [widget("total", 6)] }),
  formField("send", { kind: { type: "button" }, widgets: [widget("send", 7)] }),
  formField("notes", { widgets: [{ ...widget("notes", 8), page: 2 }] }),
);

describe("moving through a form", () => {
  it("stops once at each field that can be filled in, by the order of the pages", () => {
    expect(tabStops(FORM).map((s) => s.widget.id)).toEqual(["first", "last", "s", "notes"]);
  });

  it("stops at the radio button that is on", () => {
    const fields = FORM.fields.map((f) => (f.name === "size" ? { ...f, value: ["M"] } : f));
    expect(tabStops(form(...fields)).map((s) => s.widget.id)).toEqual([
      "first",
      "last",
      "m",
      "notes",
    ]);
  });

  it.each([
    [null, 1, 0, "first"],
    [null, 1, 1, "notes"],
    ["first", 1, 0, "last"],
    ["l", 1, 0, "notes"],
    ["l", -1, 0, "last"],
    ["first", -1, 0, undefined],
    ["notes", 1, 0, undefined],
  ] as const)("goes from %s in direction %i", (from, dir, page, to) => {
    expect(nextStop(FORM, from, dir, page)?.widget.id).toBe(to);
  });

  it("counts fields, not their places", () => {
    expect(fieldPosition(FORM, "l")).toEqual({ number: 3, count: 4 });
    expect(fieldPosition(FORM, "office")).toBeNull();
  });
});

describe("field texts", () => {
  it("prefers the label of the file to the name", () => {
    expect(fieldLabel(formField("applicant.first"))).toBe("first");
    expect(fieldLabel(formField("applicant.first", { label: "First name" }))).toBe("First name");
    expect(fieldLabel(formField("a.b", { label: " " }))).toBe("b");
  });

  it("shows kept numbers the way they are typed", () => {
    const number: FieldFormat = {
      type: "number",
      decimals: 2,
      separators: "pointComma",
      negative: "minus",
      currency: "",
      currencyFirst: false,
    };
    const percent: FieldFormat = { type: "percent", decimals: 0, separators: "commaPoint" };
    expect(typedText(number, "1200.5")).toBe("1200,5");
    expect(typedText(percent, "0.07")).toBe("7");
    expect(typedText(percent, "")).toBe("");
    expect(typedText({ type: "plain" }, "0.07")).toBe("0.07");
  });

  it("finds required fields that are empty", () => {
    expect(isMissing(formField("a", { required: true }))).toBe(true);
    expect(isMissing(formField("a", { required: true, value: [" "] }))).toBe(true);
    expect(isMissing(formField("a", { required: true, value: ["x"] }))).toBe(false);
    expect(isMissing(formField("a"))).toBe(false);
  });

  it("numbers names that are taken", () => {
    expect(unusedName(FORM, "Text")).toBe("Text");
    expect(unusedName(form(formField("Text"), formField("Text 2")), "Text")).toBe("Text 3");
  });
});

describe("choices", () => {
  const kind: FieldKind = {
    type: "dropdown",
    editable: false,
    options: [
      { value: "lk", label: "Sri Lanka" },
      { value: "in", label: "India" },
    ],
  };

  it("keeps the saved values of choices that stay", () => {
    expect(optionsText(kind)).toBe("Sri Lanka\nIndia");
    expect(withOptions(kind, "India\n\n Japan \nIndia\nlk\nin")).toEqual({
      ...kind,
      options: [
        { value: "in", label: "India" },
        { value: "Japan", label: "Japan" },
        { value: "lk", label: "lk" },
        { value: "in 2", label: "in" },
      ],
    });
  });
});
