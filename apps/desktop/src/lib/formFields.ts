// What the UI needs to know about form fields, without any state.
import type { FieldFormat, FieldKind, FieldWidget, Form, FormField, Separators } from "./ipc";

/** The kinds of fields that can be added to a form. */
export const FIELD_TOOLS = ["text", "checkBox", "radio", "dropdown", "list"] as const;
export type FieldTool = (typeof FIELD_TOOLS)[number];

/** A field at one of its places. */
export interface PlacedField {
  field: FormField;
  widget: FieldWidget;
}

/** Whether the reader can fill in a field. */
export function isFillable({ kind, readOnly, calculated }: FormField): boolean {
  return kind.type !== "button" && kind.type !== "signature" && !readOnly && !calculated;
}

/** What to call a field: the words the file has for people, or the last part of its name. */
export function fieldLabel({ label, name }: FormField): string {
  return label?.trim() || (name.split(".").at(-1) ?? name);
}

/** Every place of every field that can be filled in, by the order of the Tab key. */
export function fillablePlaces(form: Form): PlacedField[] {
  return form.fields
    .filter(isFillable)
    .flatMap((field) => field.widgets.map((widget) => ({ field, widget })))
    .sort((a, b) => a.widget.order - b.widget.order);
}

/** Whether a checkbox or radio button is on. */
export function isOn(value: readonly string[], widget: FieldWidget): boolean {
  return widget.state !== null && value[0] === widget.state;
}

/** The places the Tab key stops at. Radio buttons have one stop for the group: the one that is
 * on, or the first; arrow keys move between the others. */
export function tabStops(form: Form): PlacedField[] {
  const places = fillablePlaces(form);
  return places.filter(({ field, widget }) => {
    if (field.kind.type !== "radio") return true;
    const buttons = places.filter((p) => p.field === field).map((p) => p.widget);
    const stop = buttons.find((w) => isOn(field.value, w)) ?? buttons[0];
    return stop === widget;
  });
}

/** The stop after (`dir` 1) or before the place with an id; the first one of a page when there is
 * no such place. Null at the end. */
export function nextStop(
  form: Form,
  from: string | null,
  dir: 1 | -1,
  page = 0,
): PlacedField | null {
  const stops = tabStops(form);
  const current = fillablePlaces(form).find((p) => p.widget.id === from);
  if (!current) {
    return stops.find((s) => s.widget.page >= page) ?? stops[0] ?? null;
  }
  const others = stops.filter((s) => s.field !== current.field || s.field.kind.type !== "radio");
  const { order } = current.widget;
  return (
    (dir === 1
      ? others.find((s) => s.widget.order > order)
      : [...others].reverse().find((s) => s.widget.order < order)) ?? null
  );
}

/** Which field a place belongs to, counting the ones that can be filled in from 1. */
export function fieldPosition(
  form: Form,
  widget: string | null,
): { number: number; count: number } | null {
  const fields = [...new Set(fillablePlaces(form).map((p) => p.field))];
  const number = fields.findIndex((f) => f.widgets.some((w) => w.id === widget)) + 1;
  return number > 0 ? { number, count: fields.length } : null;
}

const COMMA_DECIMALS: readonly Separators[] = ["pointComma", "comma"];

/** A kept value as it is typed: percentages as percentages, and with the field's decimal
 * separator. */
export function typedText(format: FieldFormat, kept: string): string {
  if (format.type !== "number" && format.type !== "percent") return kept;
  if (kept.trim() === "" || !Number.isFinite(Number(kept))) return kept;
  const plain =
    format.type === "percent" ? String(Number((Number(kept) * 100).toFixed(8))) : kept.trim();
  return COMMA_DECIMALS.includes(format.separators) ? plain.replace(".", ",") : plain;
}

/** The text of an option, for a value that is one. */
export function optionLabel(kind: FieldKind, value: string): string {
  if (kind.type !== "dropdown" && kind.type !== "list") return value;
  return kind.options.find((o) => o.value === value)?.label ?? value;
}

/** Whether a field that must be filled in is still empty. */
export function isMissing({ required, value }: FormField): boolean {
  return required && (value[0] ?? "").trim() === "";
}

/** `base`, or `base 2` and so on when a field has that name. */
export function unusedName(form: Form | undefined, base: string): string {
  const taken = new Set(form?.fields.map((f) => f.name));
  let name = base;
  for (let i = 2; taken.has(name); i += 1) name = `${base} ${i}`;
  return name;
}

/** The fields that have some of these places. */
export function fieldsAt(form: Form | undefined, widgets: readonly string[]): FormField[] {
  return form?.fields.filter((f) => f.widgets.some((w) => widgets.includes(w.id))) ?? [];
}

/** Choices as text with one on each line. */
export function optionsText(kind: FieldKind): string {
  return kind.type === "dropdown" || kind.type === "list"
    ? kind.options.map((o) => o.label).join("\n")
    : "";
}

/** The kind with choices from text with one on each line. Choices that were there keep the value
 * that is saved for them; empty lines and repeated ones are left out. */
export function withOptions(kind: FieldKind, text: string): FieldKind {
  if (kind.type !== "dropdown" && kind.type !== "list") return kind;
  const labels = [...new Set(text.split("\n").map((line) => line.trim()))].filter(Boolean);
  const known = new Map(kind.options.map((o) => [o.label, o.value]));
  const used = new Set(labels.map((label) => known.get(label)).filter((v) => v !== undefined));
  const options = labels.map((label) => {
    const kept = known.get(label);
    if (kept !== undefined) return { value: kept, label };
    let value = label;
    for (let i = 2; used.has(value); i += 1) value = `${label} ${i}`;
    used.add(value);
    return { value, label };
  });
  return { ...kind, options };
}
